//! R1 本机授权与绑定：加载 relay.bindings/1，隔离干净环境变量，核验工具白名单与产物目录不重叠。

use cap_std::{ambient_authority, fs::Dir};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::OsString,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[derive(Clone)]
pub struct Role {
    pub command: PathBuf,
    pub args: Vec<String>,
    pub tools: BTreeSet<String>,
    pub env: Vec<(OsString, OsString)>,
    pub artifacts_root: Option<Arc<Dir>>,
}

#[derive(Clone)]
pub struct Bindings {
    pub roles: BTreeMap<String, Role>,
    pub timeout: Duration,
    pub cwd: PathBuf,
}

pub struct BindingDeps<'a> {
    pub max_bytes: usize,
    pub parse_json: &'a dyn Fn(&[u8]) -> Result<Value, String>,
    pub check_exact: &'a dyn Fn(&Value, &[&str], &[&str]) -> Result<(), String>,
    pub is_ident: &'a dyn Fn(&str, bool) -> bool,
    pub canonical_dir: &'a dyn Fn(&Path) -> Result<PathBuf, String>,
    pub paths_overlap: &'a dyn Fn(&Path, &Path) -> bool,
}

fn read_strings(value: &Value, minimum: usize) -> Result<Vec<String>, String> {
    let array = value.as_array().ok_or("字段必须是字符串数组")?;
    if !(minimum..=64).contains(&array.len()) {
        return Err(format!("数组长度必须在 {minimum}..=64"));
    }
    array
        .iter()
        .map(|v| v.as_str().map(String::from).ok_or_else(|| "数组项必须是字符串".to_owned()))
        .collect()
}

pub fn load_bindings_core(
    path: &Path,
    roots: Option<(&Path, &Path)>,
    deps: &BindingDeps<'_>,
) -> Result<Bindings, String> {
    let abs = std::path::absolute(path).map_err(|e| format!("无法解析绑定文件路径：{e}"))?;
    let cwd = abs.parent().ok_or("绑定文件缺少父目录")?.to_path_buf();
    let file = File::open(&abs).map_err(|e| format!("无法打开绑定文件：{e}"))?;
    if !file.metadata().map_err(|e| format!("读取绑定文件属性失败：{e}"))?.is_file() {
        return Err("绑定路径不是普通文件".into());
    }
    let mut raw = Vec::new();
    file.take((deps.max_bytes + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|e| format!("读取绑定文件失败：{e}"))?;
    let root = (deps.parse_json)(&raw)?;
    (deps.check_exact)(&root, &["schema", "roles"], &["timeout_ms"])?;
    if root["schema"] != "relay.bindings/1" {
        return Err("bindings.schema 必须为 relay.bindings/1".into());
    }
    let timeout_ms = match root.get("timeout_ms") {
        Some(v) => v
            .as_u64()
            .filter(|n| (100..=1_800_000).contains(n))
            .ok_or("timeout_ms 必须在 100..=1800000 毫秒之间")?,
        None => 10_000,
    };
    let entries = root["roles"].as_object().ok_or("roles 必须是对象")?;
    if !(1..=16).contains(&entries.len()) {
        return Err("roles 数量必须在 1..=16 之间".into());
    }

    // 干净子进程环境：仅保留 Windows 基础系统目录变量，不透传 PATH、用户目录或凭据。
    let base_env: Vec<_> = if cfg!(windows) {
        ["SystemRoot", "WINDIR"]
            .iter()
            .filter_map(|key| env::var_os(key).map(|v| (OsString::from(key), v)))
            .collect()
    } else {
        Vec::new()
    };

    let mut roles = BTreeMap::new();
    for (role_name, spec) in entries {
        if !(deps.is_ident)(role_name, false) {
            return Err(format!("角色名 `{role_name}` 不合法"));
        }
        let optional: &[&str] = if roots.is_some() {
            &["pass_env", "artifacts_root"]
        } else {
            &["pass_env"]
        };
        (deps.check_exact)(spec, &["command", "args", "tools"], optional)?;

        let artifacts_root = match spec.get("artifacts_root") {
            None => None,
            Some(val) => {
                let configured = Path::new(val.as_str().ok_or("artifacts_root 必须是路径字符串")?);
                let resolved = (deps.canonical_dir)(configured)?;
                let (cards, runs) = roots.ok_or("仅持久化模式允许配置 artifacts_root")?;
                if (deps.paths_overlap)(&resolved, cards) || (deps.paths_overlap)(&resolved, runs) {
                    return Err(format!("角色 `{role_name}` 的 artifacts_root 不能与卡带或运行记录目录重叠"));
                }
                let dir = Dir::open_ambient_dir(&resolved, ambient_authority())
                    .map_err(|e| format!("打开 artifacts_root 失败：{e}"))?;
                Some(Arc::new(dir))
            }
        };

        let command = PathBuf::from(spec["command"].as_str().ok_or("command 必须是字符串")?);
        if !command.is_absolute()
            || !command.metadata().map_err(|_| format!("角色 `{role_name}` 指向的程序不存在"))?.is_file()
        {
            return Err(format!("角色 `{role_name}` 的 command 必须是已存在的绝对文件路径"));
        }
        let args = read_strings(&spec["args"], 0)?;
        let tool_list = read_strings(&spec["tools"], 1)?;
        if tool_list.iter().any(|t| !(deps.is_ident)(t, true)) {
            return Err(format!("角色 `{role_name}` 的工具白名单包含非法名称"));
        }
        let tools = tool_list.into_iter().collect();

        let pass_env = match spec.get("pass_env") {
            Some(v) => read_strings(v, 0)?,
            None => Vec::new(),
        };
        let mut child_env = base_env.clone();
        for env_key in pass_env {
            if env_key.is_empty() || env_key.contains(['=', '\0']) {
                return Err(format!("环境变量名 `{env_key}` 不合法"));
            }
            let value = env::var_os(&env_key)
                .ok_or_else(|| format!("角色 `{role_name}` 请求透传的环境变量 `{env_key}` 未设置"))?;
            child_env.retain(|(k, _)| {
                if cfg!(windows) {
                    !k.to_string_lossy().eq_ignore_ascii_case(&env_key)
                } else {
                    k != env_key.as_str()
                }
            });
            child_env.push((env_key.into(), value));
        }

        roles.insert(role_name.clone(), Role { command, args, tools, env: child_env, artifacts_root });
    }

    Ok(Bindings { roles, timeout: Duration::from_millis(timeout_ms), cwd })
}
