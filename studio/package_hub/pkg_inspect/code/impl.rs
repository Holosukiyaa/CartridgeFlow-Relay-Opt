//! C2a 整包检查：校验目录卡带 manifest、同份字节内存快照、共享公开视图规则与整包 SHA-256 摘要。

use cap_std::fs::Dir;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
};

pub const MAX_MEMBER_FILE: usize = 16 * 1024 * 1024;
pub const MAX_PACKAGE_TOTAL: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct PackageError {
    pub code: &'static str,
    pub internal_reason: String,
}

impl PackageError {
    pub fn new(code: &'static str, reason: impl Into<String>) -> Self {
        Self { code, internal_reason: reason.into() }
    }

    pub fn public_response(&self) -> Value {
        let message = match self.code {
            "package.changed" => "Package differs from the approved snapshot.",
            "package.dependency" => "A required local program is unavailable.",
            "package.authority" => "Local authorization does not cover the request.",
            "package.path" => "Invalid or linked package member path.",
            "package.limit" => "Package limit exceeded.",
            "package.output" => "A fresh independent destination is required.",
            "package.json" => "Invalid JSON document.",
            "package.shape" => "Invalid package declaration.",
            _ => "Unable to read or prepare the package.",
        };
        json!({"ok": false, "error": {"code": self.code, "path": "$", "message": message}})
    }
}

pub struct PackageSnapshot {
    pub root: PathBuf,
    pub manifest: Value,
    pub card: Value,
    pub card_digest: String,
    pub digest: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

pub fn parse_string_list(value: &Value, min: usize, max: usize) -> Result<Vec<String>, PackageError> {
    let Some(array) = value.as_array() else {
        return Err(PackageError::new("package.shape", "字段必须是字符串数组"));
    };
    if !(min..=max).contains(&array.len()) {
        return Err(PackageError::new("package.limit", format!("数组长度必须在 {min}..={max}")));
    }
    array
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|s| s.len() <= 32768 && !s.contains('\0'))
                .map(str::to_owned)
                .ok_or_else(|| PackageError::new("package.shape", "数组元素必须是不含空字符的合法字符串"))
        })
        .collect()
}

pub fn check_bounded_text<'a>(value: &'a Value, max: usize, allow_empty: bool) -> Result<&'a str, PackageError> {
    value
        .as_str()
        .filter(|s| (allow_empty || !s.is_empty()) && s.chars().count() <= max && !s.contains('\0'))
        .ok_or_else(|| PackageError::new("package.shape", format!("文本长度不满足上限 {max}")))
}

pub fn check_exact<'a>(value: &'a Value, fields: &[&str]) -> Result<&'a Map<String, Value>, PackageError> {
    let Some(map) = value.as_object() else {
        return Err(PackageError::new("package.shape", "期望是 JSON 对象"));
    };
    if map.len() != fields.len() || fields.iter().any(|k| !map.contains_key(*k)) {
        return Err(PackageError::new("package.shape", format!("字段必须精确匹配 {fields:?}")));
    }
    Ok(map)
}

fn check_desktop_numbers(value: &Value) -> bool {
    match value {
        Value::Number(n) => n.as_f64().is_some_and(|n| n.is_finite() && n.abs() <= 9_007_199_254_740_991.0),
        Value::Array(items) => items.iter().all(check_desktop_numbers),
        Value::Object(map) => map.values().all(check_desktop_numbers),
        _ => true,
    }
}

/// 共享的 relay.desktop/1 公开视图校验器（消除原 package.rs 与 desktop/src/config.rs 双份复制）。
pub fn validate_desktop_view(view: &Value, card: &Value) -> Result<(), PackageError> {
    check_bounded_text(&card["title"], 120, false)?;
    if !check_desktop_numbers(view) {
        return Err(PackageError::new("package.shape", "公开视图中存在超出安全范围的数字"));
    }
    check_exact(view, &["inputs", "fixed_inputs", "outputs"])?;
    let inputs = view["inputs"]
        .as_array()
        .filter(|a| a.len() <= 64)
        .ok_or_else(|| PackageError::new("package.shape", "view.inputs 格式或数量无效"))?;
    let outputs = view["outputs"]
        .as_array()
        .filter(|a| a.len() <= 64)
        .ok_or_else(|| PackageError::new("package.shape", "view.outputs 格式或数量无效"))?;
    let mut materialized = view["fixed_inputs"]
        .as_object()
        .ok_or_else(|| PackageError::new("package.shape", "view.fixed_inputs 必须是对象"))?
        .clone();

    let mut seen = BTreeSet::new();
    for input in inputs {
        check_exact(input, &["key", "label", "default", "choices", "max_chars"])?;
        let key = check_bounded_text(&input["key"], 64, false)?;
        check_bounded_text(&input["label"], 120, false)?;
        let max = input["max_chars"]
            .as_u64()
            .filter(|n| (1..=4096).contains(n))
            .ok_or_else(|| PackageError::new("package.shape", "max_chars 必须在 1..=4096"))? as usize;
        let default = check_bounded_text(&input["default"], max, true)?;
        let choices = parse_string_list(&input["choices"], 0, 64)?;
        if choices.iter().any(|s| s.chars().count() > max)
            || (!choices.is_empty() && !choices.iter().any(|s| s == default))
            || !seen.insert(key)
            || materialized.contains_key(key)
            || card["inputs"][key]["type"] != "string"
        {
            return Err(PackageError::new("package.shape", format!("公开输入项 `{key}` 声明与卡带或默认值冲突")));
        }
        materialized.insert(key.to_owned(), input["default"].clone());
    }

    for (key, value) in &materialized {
        let spec = card["inputs"]
            .get(key)
            .ok_or_else(|| PackageError::new("package.shape", format!("视图输入 `{key}` 未在卡带中声明")))?;
        let ok = match spec["type"].as_str() {
            Some("string") => value.is_string(),
            Some("boolean") => value.is_boolean(),
            Some("integer") => value.as_f64().is_some_and(|n| n.fract() == 0.0),
            Some("number") => value.is_number(),
            Some("object") => value.is_object(),
            Some("array") => value.is_array(),
            Some("any") => true,
            _ => false,
        };
        if !ok {
            return Err(PackageError::new("package.shape", format!("输入 `{key}` 的值与卡带声明类型不匹配")));
        }
    }

    if card["inputs"]
        .as_object()
        .ok_or_else(|| PackageError::new("package.shape", "卡带 inputs 不是对象"))?
        .iter()
        .any(|(name, spec)| spec["required"] == true && !materialized.contains_key(name))
    {
        return Err(PackageError::new("package.shape", "卡带存在必填输入未被公开视图或 fixed_inputs 覆盖"));
    }

    for output in outputs {
        check_exact(output, &["label", "pointer"])?;
        check_bounded_text(&output["label"], 120, false)?;
        let tail = check_bounded_text(&output["pointer"], 4096, false)?
            .strip_prefix("/outputs/")
            .ok_or_else(|| PackageError::new("package.shape", "输出 pointer 必须以 /outputs/ 开头"))?;
        for part in tail.split('/') {
            let mut chars = part.chars();
            while let Some(ch) = chars.next() {
                if ch == '~' && !matches!(chars.next(), Some('0' | '1')) {
                    return Err(PackageError::new("package.shape", "JSON Pointer 转义非法"));
                }
            }
        }
        let top_name = tail.split('/').next().unwrap_or("").replace("~1", "/").replace("~0", "~");
        let declared = card["outputs"]
            .get(&top_name)
            .ok_or_else(|| PackageError::new("package.shape", format!("输出指针指向未声明的卡带输出 `{top_name}`")))?;
        if !tail.contains('/') && matches!(declared["type"].as_str(), Some("object" | "array")) {
            return Err(PackageError::new("package.shape", "客户公开输出不能直接暴露整颗对象或数组"));
        }
    }
    Ok(())
}

pub struct InspectDeps<'a> {
    pub parse_json: &'a dyn Fn(&[u8]) -> Result<Value, String>,
    pub canonical_digest: &'a dyn Fn(&Value) -> Result<String, String>,
    pub bytes_digest: &'a dyn Fn(&[u8]) -> String,
    pub validate_card: &'a dyn Fn(&[u8]) -> Result<(Value, String), String>,
    pub is_safe_member_path: &'a dyn Fn(&str) -> bool,
    pub is_symlink: &'a dyn Fn(&Dir, &Path) -> Result<bool, String>,
    pub is_ident: &'a dyn Fn(&str, bool) -> bool,
}

fn read_member(
    dir: &Dir,
    name: &str,
    max: usize,
    is_symlink: &dyn Fn(&Dir, &Path) -> Result<bool, String>,
) -> Result<Vec<u8>, PackageError> {
    let mut path = PathBuf::new();
    for part in name.split('/') {
        path.push(part);
        let linked = is_symlink(dir, &path).map_err(|e| PackageError::new("package.io", e))?;
        if linked {
            return Err(PackageError::new("package.path", format!("成员路径 `{name}` 包含符号链接或重解析点")));
        }
    }
    let file = dir.open(name).map_err(|e| PackageError::new("package.io", format!("打开成员 `{name}` 失败：{e}")))?;
    if !file.metadata().map_err(|e| PackageError::new("package.io", e.to_string()))?.is_file() {
        return Err(PackageError::new("package.path", format!("成员 `{name}` 不是普通文件")));
    }
    let mut bytes = Vec::new();
    file.take((max + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| PackageError::new("package.io", format!("读取成员 `{name}` 失败：{e}")))?;
    if bytes.len() > max {
        return Err(PackageError::new("package.limit", format!("成员 `{name}` 超过单文件体积上限")));
    }
    Ok(bytes)
}

fn check_ref(value: &Value, kind: &str, files: &BTreeMap<String, Vec<u8>>, deps: &Value) -> Result<(), PackageError> {
    let Some(map) = value.as_object().filter(|m| m.len() == 1) else {
        return Err(PackageError::new("package.shape", "角色引用必须是单键对象"));
    };
    if let Some(name) = map.get("file").and_then(Value::as_str) {
        if files.contains_key(name) {
            return Ok(());
        }
    } else if kind == "source" {
        if let Some(name) = map.get("dependency").and_then(Value::as_str) {
            if deps.get(name).is_some() {
                return Ok(());
            }
        }
    } else if let Some(text) = map.get("literal") {
        check_bounded_text(text, 32768, true)?;
        return Ok(());
    }
    Err(PackageError::new("package.shape", "角色引用的文件或依赖未在包内声明"))
}

pub fn load_snapshot_core(root: PathBuf, dir: Dir, max_json_bytes: usize, deps: &InspectDeps<'_>) -> Result<PackageSnapshot, PackageError> {
    let manifest_raw = read_member(&dir, "manifest.json", max_json_bytes, deps.is_symlink)?;
    let manifest = (deps.parse_json)(&manifest_raw)
        .map_err(|e| PackageError::new("package.json", format!("manifest.json 解析失败：{e}")))?;
    check_exact(&manifest, &["schema", "card", "files", "dependencies", "roles", "view"])?;
    if manifest["schema"] != "relay.package/1" {
        return Err(PackageError::new("package.shape", "manifest.schema 必须为 relay.package/1"));
    }

    let names = parse_string_list(&manifest["files"], 1, 64)?;
    let mut folded = BTreeSet::new();
    for name in &names {
        if !(deps.is_safe_member_path)(name)
            || name.eq_ignore_ascii_case("manifest.json")
            || !folded.insert(name.to_ascii_lowercase())
        {
            return Err(PackageError::new("package.path", format!("包成员路径 `{name}` 非法或发生大小写冲突")));
        }
    }
    for name in &folded {
        let mut cursor = name.as_str();
        while let Some((parent, _)) = cursor.rsplit_once('/') {
            if folded.contains(parent) {
                return Err(PackageError::new("package.path", format!("包成员 `{name}` 与父路径 `{parent}` 冲突")));
            }
            cursor = parent;
        }
    }

    let mut files = BTreeMap::new();
    let mut total = 0usize;
    for name in names {
        let raw = read_member(&dir, &name, MAX_MEMBER_FILE, deps.is_symlink)?;
        total += raw.len();
        if total > MAX_PACKAGE_TOTAL {
            return Err(PackageError::new("package.limit", "目录包总大小超过 64 MiB 上限"));
        }
        files.insert(name, raw);
    }

    let card_name = manifest["card"]
        .as_str()
        .filter(|s| s.ends_with(".json"))
        .ok_or_else(|| PackageError::new("package.shape", "manifest.card 必须指向 .json 卡带文件"))?;
    let card_raw = files
        .get(card_name)
        .ok_or_else(|| PackageError::new("package.shape", "manifest.card 不在 files 成员列表中"))?;
    let (card, card_digest) = (deps.validate_card)(card_raw)
        .map_err(|e| PackageError::new("package.shape", format!("包内卡带校验失败：{e}")))?;

    let dependencies = manifest["dependencies"]
        .as_object()
        .filter(|m| m.len() <= 16 && m.keys().all(|k| (deps.is_ident)(k, false)))
        .ok_or_else(|| PackageError::new("package.shape", "dependencies 声明无效"))?;
    for v in dependencies.values() {
        check_bounded_text(v, 4096, false)?;
    }

    let roles = manifest["roles"]
        .as_object()
        .filter(|m| (1..=16).contains(&m.len()) && m.keys().all(|k| (deps.is_ident)(k, false)))
        .ok_or_else(|| PackageError::new("package.shape", "roles 声明无效"))?;
    for role in roles.values() {
        check_exact(role, &["source", "args", "tools", "pass_env"])?;
        check_ref(&role["source"], "source", &files, &manifest["dependencies"])?;
        let args = role["args"]
            .as_array()
            .filter(|a| a.len() <= 64)
            .ok_or_else(|| PackageError::new("package.shape", "role.args 无效"))?;
        for arg in args {
            check_ref(arg, "arg", &files, &manifest["dependencies"])?;
        }
        let tools = parse_string_list(&role["tools"], 1, 64)?;
        if tools.iter().any(|t| !(deps.is_ident)(t, true)) {
            return Err(PackageError::new("package.shape", "role.tools 含非法工具名"));
        }
        let envs = parse_string_list(&role["pass_env"], 0, 64)?;
        if envs.iter().any(|e| e.is_empty() || e.contains('=')) {
            return Err(PackageError::new("package.shape", "role.pass_env 含非法环境变量名"));
        }
    }

    for tool in card["tools"].as_object().ok_or_else(|| PackageError::new("package.shape", "card.tools 缺失"))?.values() {
        let role_name = tool["role"].as_str().ok_or_else(|| PackageError::new("package.shape", "tool.role 缺失"))?;
        let role = roles.get(role_name).ok_or_else(|| PackageError::new("package.shape", format!("卡带引用的角色 `{role_name}` 未在包中声明")))?;
        if !role["tools"].as_array().is_some_and(|arr| arr.contains(&tool["name"])) {
            return Err(PackageError::new("package.shape", format!("卡带工具未列入角色 `{role_name}` 的申请列表")));
        }
    }

    validate_desktop_view(&manifest["view"], &card)?;

    let descriptors: Vec<Value> = files
        .iter()
        .map(|(name, raw)| json!({"path": name, "bytes": raw.len(), "digest": (deps.bytes_digest)(raw)}))
        .collect();
    let digest = (deps.canonical_digest)(&json!({"manifest": manifest, "files": descriptors}))
        .map_err(|e| PackageError::new("package.json", e))?;

    Ok(PackageSnapshot { root, manifest, card, card_digest, digest, files })
}

pub fn build_inspect_response(pkg: &PackageSnapshot, bytes_digest: &dyn Fn(&[u8]) -> String) -> Value {
    let descriptors: Vec<Value> = pkg
        .files
        .iter()
        .map(|(name, raw)| json!({"path": name, "bytes": raw.len(), "digest": bytes_digest(raw)}))
        .collect();
    json!({
        "ok": true,
        "schema": "relay.package-inspection/1",
        "digest": pkg.digest,
        "card_digest": pkg.card_digest,
        "files": descriptors,
        "dependencies": pkg.manifest["dependencies"],
        "roles": pkg.manifest["roles"]
    })
}
