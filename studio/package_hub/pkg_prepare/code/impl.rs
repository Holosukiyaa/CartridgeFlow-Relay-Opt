//! C2b 本机准备：核对仓外本机授权（local.json）、在暂存目录展开卡带与自检绑定，最后无覆盖原子发布。

use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone)]
pub struct PrepareError {
    pub code: &'static str,
    pub internal_reason: String,
}

impl PrepareError {
    pub fn new(code: &'static str, reason: impl Into<String>) -> Self {
        Self { code, internal_reason: reason.into() }
    }
}

pub struct PrepareInput<'a> {
    pub source_root: &'a Path,
    pub manifest: &'a Value,
    pub card: &'a Value,
    pub card_digest: &'a str,
    pub package_digest: &'a str,
    pub files: &'a BTreeMap<String, Vec<u8>>,
}

pub struct PrepareDeps<'a> {
    pub is_ident: &'a dyn Fn(&str, bool) -> bool,
    pub path_is_within: &'a dyn Fn(&Path, &Path) -> bool,
    pub write_new_synced: &'a dyn Fn(&Path, &[u8]) -> Result<(), String>,
    pub atomic_publish_dir: &'a dyn Fn(&Path, &Path) -> Result<(), String>,
    pub verify_bindings: &'a dyn Fn(&Path, &Path, &Path) -> Result<(), String>,
    pub relay_exe: &'a Path,
    pub max_json_bytes: usize,
}

fn exact<'a>(v: &'a Value, fields: &[&str]) -> Result<&'a Map<String, Value>, PrepareError> {
    exact_opt(v, fields, &[])
}

fn exact_opt<'a>(v: &'a Value, required: &[&str], optional: &[&str]) -> Result<&'a Map<String, Value>, PrepareError> {
    let Some(map) = v.as_object() else {
        return Err(PrepareError::new("package.shape", "期望是 JSON 对象"));
    };
    if required.iter().any(|k| !map.contains_key(*k))
        || map.keys().any(|k| !required.contains(&k.as_str()) && !optional.contains(&k.as_str()))
    {
        return Err(PrepareError::new(
            "package.shape",
            format!("字段必须匹配必选 {required:?} 与可选 {optional:?}"),
        ));
    }
    Ok(map)
}

fn strings(v: &Value, min: usize, max: usize) -> Result<Vec<String>, PrepareError> {
    let Some(arr) = v.as_array() else {
        return Err(PrepareError::new("package.shape", "期望是字符串数组"));
    };
    if !(min..=max).contains(&arr.len()) {
        return Err(PrepareError::new("package.limit", format!("数组长度超出 {min}..={max}")));
    }
    arr.iter()
        .map(|item| {
            item.as_str()
                .filter(|s| s.len() <= 32768 && !s.contains('\0'))
                .map(str::to_owned)
                .ok_or_else(|| PrepareError::new("package.shape", "数组元素必须为合法字符串"))
        })
        .collect()
}

fn named<'a>(v: &'a Value, is_ident: &dyn Fn(&str, bool) -> bool) -> Result<&'a Map<String, Value>, PrepareError> {
    let map = v.as_object().ok_or_else(|| PrepareError::new("package.shape", "期望是对象"))?;
    if map.len() > 16 || map.keys().any(|k| !is_ident(k, false)) {
        return Err(PrepareError::new("package.shape", "映射数量超过 16 或包含非法键名"));
    }
    Ok(map)
}

fn check_permissions(v: &Value, is_env: bool, is_ident: &dyn Fn(&str, bool) -> bool) -> Result<Vec<String>, PrepareError> {
    let list = strings(v, 0, 64)?;
    for (idx, item) in list.iter().enumerate() {
        let valid = if is_env { !item.is_empty() && !item.contains('=') } else { is_ident(item, true) };
        if !valid || list[..idx].contains(item) {
            return Err(PrepareError::new("package.shape", format!("授权项 `{item}` 非法或重复")));
        }
    }
    Ok(list)
}

fn verify_authority(input: &PrepareInput<'_>, local: &Value, is_ident: &dyn Fn(&str, bool) -> bool) -> Result<(), PrepareError> {
    exact_opt(local, &["schema", "programs", "grants", "bundled_programs"], &["timeout_ms"])?;
    if local["schema"] != "relay.package-local/1" {
        return Err(PrepareError::new("package.shape", "local.schema 必须为 relay.package-local/1"));
    }
    if let Some(t) = local.get("timeout_ms") {
        t.as_u64()
            .filter(|n| (100..=1_800_000).contains(n))
            .ok_or_else(|| PrepareError::new("package.limit", "local.timeout_ms 必须在 100..=1800000 毫秒之间"))?;
    }
    let programs = named(&local["programs"], is_ident)?;
    for (dep_name, prog) in programs {
        exact(prog, &["command", "args"])?;
        strings(&prog["args"], 0, 64)?;
        let cmd = prog["command"].as_str().ok_or_else(|| PrepareError::new("package.shape", "command 必须是字符串"))?;
        if !Path::new(cmd).is_absolute() || !Path::new(cmd).is_file() {
            return Err(PrepareError::new("package.dependency", format!("依赖 `{dep_name}` 指向的程序 `{cmd}` 不存在或不是绝对路径")));
        }
    }
    for dep in input.manifest["dependencies"].as_object().ok_or_else(|| PrepareError::new("package.shape", "dependencies 缺失"))?.keys() {
        if !programs.contains_key(dep) {
            return Err(PrepareError::new("package.dependency", format!("本机授权未提供必需的依赖 `{dep}`")));
        }
    }

    let grants = named(&local["grants"], is_ident)?;
    for (grant_role, grant) in grants {
        exact_opt(grant, &["tools", "pass_env"], &["artifacts_root"])?;
        check_permissions(&grant["tools"], false, is_ident)?;
        check_permissions(&grant["pass_env"], true, is_ident)?;
        if let Some(art) = grant.get("artifacts_root") {
            let s = art
                .as_str()
                .filter(|v| !v.is_empty() && v.len() <= 32768 && !v.contains('\0'))
                .ok_or_else(|| PrepareError::new("package.shape", format!("角色 `{grant_role}` 的 artifacts_root 必须是非空字符串")))?;
            if s != "auto" {
                let p = Path::new(s);
                if !p.is_absolute() || !p.is_dir() {
                    return Err(PrepareError::new(
                        "package.authority",
                        format!("角色 `{grant_role}` 的 artifacts_root 必须为 \"auto\" 或已存在的绝对目录路径"),
                    ));
                }
            }
        }
    }

    let bundled = strings(&local["bundled_programs"], 0, 64)?;
    for (idx, name) in bundled.iter().enumerate() {
        if !input.files.contains_key(name) || bundled[..idx].contains(name) {
            return Err(PrepareError::new("package.shape", format!("bundled_programs 项 `{name}` 不存在或重复")));
        }
    }

    for (role_name, role) in input.manifest["roles"].as_object().ok_or_else(|| PrepareError::new("package.shape", "roles 缺失"))? {
        let grant = grants.get(role_name).ok_or_else(|| {
            PrepareError::new("package.authority", format!("本机授权缺少角色 `{role_name}` 的权限授予"))
        })?;
        for field in ["tools", "pass_env"] {
            let approved = grant[field].as_array().ok_or_else(|| PrepareError::new("package.shape", "grant 字段不是数组"))?;
            for req in role[field].as_array().ok_or_else(|| PrepareError::new("package.shape", "role 字段不是数组"))? {
                if !approved.contains(req) {
                    return Err(PrepareError::new(
                        "package.authority",
                        format!("角色 `{role_name}` 申请的 {field} 项 {req} 未获得本机授权"),
                    ));
                }
                if field == "pass_env" && env::var_os(req.as_str().unwrap_or("")).is_none() {
                    return Err(PrepareError::new(
                        "package.authority",
                        format!("角色 `{role_name}` 申请透传的环境变量 {req} 在当前宿主未设置"),
                    ));
                }
            }
        }
        if let Some(file) = role["source"]["file"].as_str() {
            if !bundled.iter().any(|b| b == file) {
                return Err(PrepareError::new(
                    "package.authority",
                    format!("随包程序 `{file}` 未在 bundled_programs 中显式批准执行"),
                ));
            }
        }
    }
    Ok(())
}

fn build_bindings(input: &PrepareInput<'_>, local: &Value, root: &Path) -> Result<Value, PrepareError> {
    let payload = root.join("payload");
    let mut roles = Map::new();
    for (name, role) in input.manifest["roles"].as_object().ok_or_else(|| PrepareError::new("package.shape", "roles 缺失"))? {
        let (command, mut args) = if let Some(dep) = role["source"]["dependency"].as_str() {
            let prog = &local["programs"][dep];
            (prog["command"].clone(), strings(&prog["args"], 0, 64)?)
        } else {
            let file = role["source"]["file"].as_str().ok_or_else(|| PrepareError::new("package.shape", "source 无效"))?;
            (json!(payload.join(file.split('/').collect::<PathBuf>())), Vec::new())
        };
        for arg in role["args"].as_array().ok_or_else(|| PrepareError::new("package.shape", "args 无效"))? {
            let resolved = if let Some(file) = arg["file"].as_str() {
                payload
                    .join(file.split('/').collect::<PathBuf>())
                    .to_str()
                    .ok_or_else(|| PrepareError::new("package.output", "输出路径不是合法 UTF-8"))?
                    .to_owned()
            } else {
                arg["literal"].as_str().ok_or_else(|| PrepareError::new("package.shape", "literal 无效"))?.to_owned()
            };
            args.push(resolved);
        }
        if args.len() > 64 {
            return Err(PrepareError::new("package.limit", "展开后的参数数量超过 64"));
        }
        let mut role_spec = json!({
            "command": command,
            "args": args,
            "tools": role["tools"],
            "pass_env": role["pass_env"]
        });
        if let Some(art) = local["grants"][name].get("artifacts_root").and_then(Value::as_str) {
            let resolved_art = if art == "auto" {
                root.join("stage-artifacts")
            } else {
                PathBuf::from(art)
            };
            let art_str = resolved_art
                .to_str()
                .ok_or_else(|| PrepareError::new("package.output", "artifacts_root 不是合法 UTF-8"))?;
            role_spec["artifacts_root"] = json!(art_str);
        }
        roles.insert(name.clone(), role_spec);
    }
    let has_external_env = roles
        .values()
        .any(|r| r["pass_env"].as_array().is_some_and(|a| !a.is_empty()));
    if let Some(timeout_ms) = local.get("timeout_ms").and_then(Value::as_u64) {
        Ok(json!({"schema": "relay.bindings/1", "timeout_ms": timeout_ms, "roles": roles}))
    } else if has_external_env {
        Ok(json!({"schema": "relay.bindings/1", "timeout_ms": 180_000, "roles": roles}))
    } else {
        Ok(json!({"schema": "relay.bindings/1", "roles": roles}))
    }
}

fn needs_auto_artifacts_dir(input: &PrepareInput<'_>, local: &Value) -> bool {
    input.manifest["roles"]
        .as_object()
        .is_some_and(|roles| {
            roles.keys().any(|name| local["grants"][name].get("artifacts_root").and_then(Value::as_str) == Some("auto"))
        })
}

fn check_destination(source_root: &Path, out: &Path, path_is_within: &dyn Fn(&Path, &Path) -> bool) -> Result<PathBuf, PrepareError> {
    if !out.is_absolute()
        || out.to_str().is_none()
        || !matches!(out.components().next_back(), Some(Component::Normal(_)))
    {
        return Err(PrepareError::new("package.output", "输出目录必须是全新的绝对路径"));
    }
    match fs::symlink_metadata(out) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(PrepareError::new("package.output", "目标输出目录已存在，拒绝覆盖")),
    }
    let parent = out
        .parent()
        .ok_or_else(|| PrepareError::new("package.output", "目标路径缺少父目录"))?
        .canonicalize()
        .map_err(|_| PrepareError::new("package.output", "目标父目录不存在"))?;
    if !parent.is_dir() || path_is_within(&parent, source_root) {
        return Err(PrepareError::new("package.output", "目标目录不能位于源目录包内部"));
    }
    Ok(parent.join(out.file_name().ok_or_else(|| PrepareError::new("package.output", "缺少目录名"))?))
}

fn encode_bounded(v: &Value, max: usize) -> Result<Vec<u8>, PrepareError> {
    let bytes = serde_json::to_vec(v).map_err(|_| PrepareError::new("package.shape", "JSON 序列化失败"))?;
    if bytes.len() > max {
        return Err(PrepareError::new("package.limit", "生成的配置文件超过体积上限"));
    }
    Ok(bytes)
}

pub fn prepare_core(
    input: &PrepareInput<'_>,
    expected_digest: &str,
    local: &Value,
    out: &Path,
    deps: &PrepareDeps<'_>,
) -> Result<Value, PrepareError> {
    if input.package_digest != expected_digest {
        return Err(PrepareError::new("package.changed", "目录包当前摘要与操作者审阅批准的摘要不一致"));
    }
    verify_authority(input, local, deps.is_ident)?;
    let target = check_destination(input.source_root, out, deps.path_is_within)?;

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| PrepareError::new("package.io", "系统时钟异常"))?
        .as_nanos();
    let stage = target.parent().ok_or_else(|| PrepareError::new("package.output", "缺少父目录"))?.join(format!(
        ".relay-prepare-{}-{nonce}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    stage.to_str().ok_or_else(|| PrepareError::new("package.output", "暂存路径非法"))?;

    let final_bindings = encode_bounded(&build_bindings(input, local, out)?, deps.max_json_bytes)?;
    let check_bindings = encode_bounded(&build_bindings(input, local, &stage)?, deps.max_json_bytes)?;
    let manifest_bytes = encode_bounded(input.manifest, deps.max_json_bytes)?;

    let mut entry = input.manifest["view"].clone();
    entry["id"] = input.card["id"].clone();
    entry["title"] = input.card["title"].clone();
    entry["path"] = input.manifest["card"].clone();
    entry["digest"] = json!(input.card_digest);

    let mut desktop_configs = Vec::new();
    for name in ["author", "runtime"] {
        let cfg = json!({
            "schema": "relay.desktop/1",
            "cards_root": out.join("payload"),
            "runs_root": out.join(format!("{name}-runs")),
            "bindings": out.join("bindings.json"),
            "cards": [entry]
        });
        desktop_configs.push((format!("{name}.json"), encode_bounded(&cfg, deps.max_json_bytes)?));
    }

    let mcp_cfg = json!({
        "mcpServers": {
            "cf-author": {
                "command": deps.relay_exe,
                "args": ["author-mcp", "--config", out.join("author.json")]
            },
            "cf-relay": {
                "command": deps.relay_exe,
                "args": [
                    "serve",
                    "--cards-root", out.join("payload"),
                    "--bindings", out.join("bindings.json"),
                    "--runs-root", out.join("author-runs")
                ]
            }
        }
    });
    let mcp_bytes = serde_json::to_vec_pretty(&mcp_cfg)
        .map_err(|_| PrepareError::new("package.shape", "MCP 配置序列化失败"))?;
    if mcp_bytes.len() > deps.max_json_bytes {
        return Err(PrepareError::new("package.limit", "生成的 MCP 配置超过体积上限"));
    }

    fs::create_dir(&stage).map_err(|e| PrepareError::new("package.output", format!("创建暂存目录失败：{e}")))?;
    for sub in ["payload", "author-runs", "runtime-runs"] {
        fs::create_dir(stage.join(sub)).map_err(|e| PrepareError::new("package.io", format!("创建子目录失败：{e}")))?;
    }
    if needs_auto_artifacts_dir(input, local) {
        fs::create_dir(stage.join("stage-artifacts"))
            .map_err(|e| PrepareError::new("package.io", format!("创建产物暂存目录失败：{e}")))?;
    }
    for (rel, bytes) in input.files {
        let dest_file = stage.join("payload").join(rel);
        fs::create_dir_all(dest_file.parent().ok_or_else(|| PrepareError::new("package.path", "非法路径"))?)
            .map_err(|e| PrepareError::new("package.io", e.to_string()))?;
        (deps.write_new_synced)(&dest_file, bytes).map_err(|e| PrepareError::new("package.io", e))?;
    }
    (deps.write_new_synced)(&stage.join("payload/manifest.json"), &manifest_bytes)
        .map_err(|e| PrepareError::new("package.io", e))?;

    let check_file = stage.join("bindings.check.json");
    (deps.write_new_synced)(&check_file, &check_bindings).map_err(|e| PrepareError::new("package.io", e))?;
    for runs in ["author-runs", "runtime-runs"] {
        (deps.verify_bindings)(&check_file, &stage.join("payload"), &stage.join(runs))
            .map_err(|e| PrepareError::new("package.authority", format!("部署前绑定自检未通过：{e}")))?;
    }
    fs::remove_file(&check_file).map_err(|e| PrepareError::new("package.io", e.to_string()))?;
    (deps.write_new_synced)(&stage.join("bindings.json"), &final_bindings)
        .map_err(|e| PrepareError::new("package.io", e))?;
    for (name, bytes) in desktop_configs {
        (deps.write_new_synced)(&stage.join(name), &bytes).map_err(|e| PrepareError::new("package.io", e))?;
    }
    (deps.write_new_synced)(&stage.join(".mcp.json"), &mcp_bytes)
        .map_err(|e| PrepareError::new("package.io", e))?;
    (deps.atomic_publish_dir)(&stage, &target).map_err(|e| PrepareError::new("package.output", e))?;

    Ok(json!({
        "ok": true,
        "schema": "relay.package-prepared/1",
        "digest": input.package_digest,
        "author_config": out.join("author.json"),
        "runtime_config": out.join("runtime.json"),
        "mcp_config": out.join(".mcp.json")
    }))
}
