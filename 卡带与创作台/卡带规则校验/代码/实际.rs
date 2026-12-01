//! C1 卡带规则校验：强类型解析 relay.card/1、隐私扫描、引用与无环拓扑排程，以及只读卡带目录能力。

use cap_std::fs::Dir;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
};

#[derive(Debug, Clone)]
pub struct CardError {
    pub code: &'static str,
    pub path: String,
    pub internal_reason: String,
}

impl CardError {
    pub fn new(code: &'static str, path: impl Into<String>, reason: impl Into<String>) -> Self {
        Self { code, path: path.into(), internal_reason: reason.into() }
    }

    pub fn public_response(&self) -> Value {
        let message = match self.code {
            "card.json" => "Invalid JSON document.",
            "card.shape" => "Invalid card structure.",
            "card.limit" => "Card limit exceeded.",
            "card.reference" => "Unknown or invalid reference.",
            "card.cycle" => "Cyclic step dependencies.",
            "card.private" => "Private content is not allowed.",
            _ => "Unable to read card file.",
        };
        json!({
            "valid": false,
            "error": { "code": self.code, "path": self.path, "message": message }
        })
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedCard {
    pub raw_value: Value,
    pub digest: String,
    pub plan: Vec<String>,
}

impl ValidatedCard {
    pub fn validation_json(&self) -> Value {
        json!({
            "valid": true,
            "schema": "relay.card/1",
            "digest": self.digest,
            "plan": self.plan,
            "execution_checked": false
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    String,
    Number,
    Integer,
    Boolean,
    Object,
    Array,
    Any,
}

impl ValueType {
    pub fn from_value(value: &Value) -> Option<Self> {
        Some(match value.as_str()? {
            "string" => Self::String,
            "number" => Self::Number,
            "integer" => Self::Integer,
            "boolean" => Self::Boolean,
            "object" => Self::Object,
            "array" => Self::Array,
            "any" => Self::Any,
            _ => return None,
        })
    }
}

pub fn value_matches(value: &Value, declaration: &Value) -> bool {
    match ValueType::from_value(declaration) {
        Some(ValueType::String) => value.is_string(),
        Some(ValueType::Number) => value.is_number(),
        Some(ValueType::Integer) => value.as_f64().is_some_and(|n| n.is_finite() && n.fract() == 0.0),
        Some(ValueType::Boolean) => value.is_boolean(),
        Some(ValueType::Object) => value.is_object(),
        Some(ValueType::Array) => value.is_array(),
        Some(ValueType::Any) => true,
        None => false,
    }
}

pub enum Reference<'a> {
    Input(&'a str),
    Step(&'a str),
    Literal(&'a Value),
}

pub fn decode_reference<'a>(value: &'a Value, path: &str) -> Result<Reference<'a>, CardError> {
    let Some(map) = value.as_object() else {
        return Err(CardError::new("card.shape", path, "引用必须是单键 JSON 对象"));
    };
    if map.len() != 1 {
        return Err(CardError::new("card.shape", path, "引用对象必须恰好只含一个键（input / step / literal）"));
    }
    if let Some(v) = map.get("literal") {
        return Ok(Reference::Literal(v));
    }
    if let Some(v) = map.get("input") {
        return v
            .as_str()
            .map(Reference::Input)
            .ok_or_else(|| CardError::new("card.shape", path, "input 引用名必须是字符串"));
    }
    if let Some(v) = map.get("step") {
        return v
            .as_str()
            .map(Reference::Step)
            .ok_or_else(|| CardError::new("card.shape", path, "step 引用名必须是字符串"));
    }
    Err(CardError::new("card.shape", path, "未知的引用键名"))
}

fn check_exact<'a>(value: &'a Value, path: &str, names: &[&str]) -> Result<&'a Map<String, Value>, CardError> {
    let Some(map) = value.as_object() else {
        return Err(CardError::new("card.shape", path, "期望是 JSON 对象"));
    };
    if map.len() != names.len() || names.iter().any(|k| !map.contains_key(*k)) {
        return Err(CardError::new("card.shape", path, format!("字段集合必须精确匹配 {names:?}")));
    }
    Ok(map)
}

fn contains_private_text(text: &str) -> bool {
    let bytes = text.as_bytes();
    let lower = text.to_ascii_lowercase();
    let unc = text.match_indices("\\\\").any(|(i, _)| {
        text[i + 2..].split_once('\\').is_some_and(|(host, share)| {
            !host.is_empty()
                && !host.chars().any(char::is_whitespace)
                && !share.is_empty()
                && !share.starts_with(char::is_whitespace)
        })
    });
    if text.starts_with('/')
        || unc
        || bytes.windows(3).enumerate().any(|(i, s)| {
            s[0].is_ascii_alphabetic()
                && s[1] == b':'
                && matches!(s[2], b'/' | b'\\')
                && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || b"+.-".contains(&bytes[i - 1])))
        })
    {
        return true;
    }
    if lower.match_indices("sk-").any(|(i, _)| {
        bytes[i + 3..]
            .iter()
            .take(12)
            .filter(|b| b.is_ascii_alphanumeric() || b"_-".contains(b))
            .count()
            == 12
    }) {
        return true;
    }
    if lower.match_indices("bearer").any(|(i, _)| {
        let rest = &text[i + 6..];
        rest.starts_with(char::is_whitespace) && !rest.trim_start().is_empty()
    }) {
        return true;
    }
    lower.match_indices("-----begin ").any(|(i, _)| {
        lower[i + 11..].split_once("-----").is_some_and(|(label, _)| {
            label.ends_with("private key") && !label.contains(['\r', '\n'])
        })
    })
}

fn check_privacy(value: &Value) -> Result<(), CardError> {
    match value {
        Value::String(text) if contains_private_text(text) => {
            Err(CardError::new("card.private", "$", "卡带内检测到疑似绝对路径、密钥或 Bearer 凭据"))
        }
        Value::Array(items) => {
            for item in items {
                check_privacy(item)?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (k, v) in map {
                let norm: String = k
                    .chars()
                    .filter(|c| !matches!(c, '_' | '-'))
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                if matches!(
                    norm.as_str(),
                    "apikey" | "accesstoken" | "token" | "password" | "secret" | "authorization" | "privatekey"
                ) || contains_private_text(k)
                {
                    return Err(CardError::new("card.private", "$", "卡带包含疑似敏感凭据键名"));
                }
                check_privacy(v)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn check_group<'a>(
    root: &'a Value,
    key: &str,
    minimum: usize,
    is_ident: &dyn Fn(&str, bool) -> bool,
) -> Result<&'a Map<String, Value>, CardError> {
    let path = format!("$.{key}");
    let Some(map) = root[key].as_object() else {
        return Err(CardError::new("card.shape", &path, "必须是对象映射"));
    };
    if map.len() < minimum {
        return Err(CardError::new("card.shape", &path, format!("至少需要 {minimum} 项")));
    }
    if map.len() > 64 {
        return Err(CardError::new("card.limit", &path, "数量超过上限 64"));
    }
    if map.keys().any(|k| !is_ident(k, false)) {
        return Err(CardError::new("card.shape", &path, "包含不合法的标识符键名"));
    }
    Ok(map)
}

fn check_ref(
    value: &Value,
    path: &str,
    inputs: &Map<String, Value>,
    step_ids: &BTreeMap<&str, usize>,
) -> Result<Option<usize>, CardError> {
    match decode_reference(value, path)? {
        Reference::Literal(_) => Ok(None),
        Reference::Input(name) if inputs.contains_key(name) => Ok(None),
        Reference::Step(step) if step_ids.contains_key(step) => Ok(Some(step_ids[step])),
        Reference::Input(name) => Err(CardError::new("card.reference", path, format!("引用了未声明的输入 `{name}`"))),
        Reference::Step(step) => Err(CardError::new("card.reference", path, format!("引用了不存在的步骤 `{step}`"))),
    }
}

/// 核心纯校验逻辑：输入已严格解析的 JSON 与规范摘要，产出强类型 ValidatedCard（含确定性拓扑计划）。
pub fn validate_card_value(
    root: Value,
    digest: String,
    is_ident: &dyn Fn(&str, bool) -> bool,
) -> Result<ValidatedCard, CardError> {
    check_privacy(&root)?;
    check_exact(&root, "$", &["schema", "id", "title", "inputs", "tools", "steps", "outputs"])?;
    if root["schema"] != "relay.card/1" {
        return Err(CardError::new("card.shape", "$.schema", "schema 必须为 relay.card/1"));
    }
    let id_ok = root["id"].as_str().is_some_and(|s| is_ident(s, false));
    if !id_ok {
        return Err(CardError::new("card.shape", "$.id", "卡带 id 不符合标识符规范"));
    }
    let Some(title) = root["title"].as_str() else {
        return Err(CardError::new("card.shape", "$.title", "标题必须是字符串"));
    };
    if !(1..=256).contains(&title.chars().count()) {
        return Err(CardError::new("card.limit", "$.title", "标题长度必须在 1..=256 字符之间"));
    }

    let inputs = check_group(&root, "inputs", 0, is_ident)?;
    let tools = check_group(&root, "tools", 1, is_ident)?;
    let outputs = check_group(&root, "outputs", 1, is_ident)?;

    for input in inputs.values() {
        check_exact(input, "$.inputs.*", &["type", "required"])?;
        if ValueType::from_value(&input["type"]).is_none() {
            return Err(CardError::new("card.shape", "$.inputs.*.type", "不支持的输入类型声明"));
        }
        if !input["required"].is_boolean() {
            return Err(CardError::new("card.shape", "$.inputs.*.required", "required 必须是布尔值"));
        }
    }

    for tool in tools.values() {
        check_exact(tool, "$.tools.*", &["role", "name"])?;
        if !tool["role"].as_str().is_some_and(|s| is_ident(s, false)) {
            return Err(CardError::new("card.shape", "$.tools.*.role", "工具角色名不合法"));
        }
        if !tool["name"].as_str().is_some_and(|s| is_ident(s, true)) {
            return Err(CardError::new("card.shape", "$.tools.*.name", "工具名不合法"));
        }
    }

    let Some(steps) = root["steps"].as_array() else {
        return Err(CardError::new("card.shape", "$.steps", "steps 必须是数组"));
    };
    if steps.is_empty() {
        return Err(CardError::new("card.shape", "$.steps", "steps 不能为空"));
    }
    if steps.len() > 128 {
        return Err(CardError::new("card.limit", "$.steps", "步骤数量超过上限 128"));
    }

    let mut ids = BTreeMap::new();
    for (index, step) in steps.iter().enumerate() {
        let path = format!("$.steps[{index}]");
        check_exact(step, &path, &["id", "tool", "args"])?;
        let Some(id) = step["id"].as_str().filter(|s| is_ident(s, false)) else {
            return Err(CardError::new("card.shape", format!("{path}.id"), "步骤 id 不合法"));
        };
        if ids.insert(id, index).is_some() {
            return Err(CardError::new("card.reference", format!("{path}.id"), format!("步骤 id `{id}` 重复")));
        }
    }

    let mut deps = Vec::with_capacity(steps.len());
    for (index, step) in steps.iter().enumerate() {
        let path = format!("$.steps[{index}]");
        let Some(tool) = step["tool"].as_str().filter(|s| is_ident(s, false)) else {
            return Err(CardError::new("card.shape", format!("{path}.tool"), "步骤 tool 引用格式不合法"));
        };
        if !tools.contains_key(tool) {
            return Err(CardError::new("card.reference", format!("{path}.tool"), format!("步骤引用了未声明的工具 `{tool}`")));
        }
        let Some(args) = step["args"].as_object() else {
            return Err(CardError::new("card.shape", format!("{path}.args"), "步骤 args 必须是对象"));
        };
        if args.len() > 64 {
            return Err(CardError::new("card.limit", format!("{path}.args"), "步骤参数超过上限 64"));
        }
        let mut needed = BTreeSet::new();
        for arg in args.values() {
            if let Some(dep_idx) = check_ref(arg, &format!("{path}.args.*"), inputs, &ids)? {
                needed.insert(dep_idx);
            }
        }
        deps.push(needed);
    }

    for output in outputs.values() {
        check_exact(output, "$.outputs.*", &["type", "from"])?;
        if ValueType::from_value(&output["type"]).is_none() {
            return Err(CardError::new("card.shape", "$.outputs.*.type", "不支持的输出类型声明"));
        }
        check_ref(&output["from"], "$.outputs.*.from", inputs, &ids)?;
    }

    // 确定性拓扑排序：每轮挑选原数组下标最早且依赖全部满足的步骤。
    let mut done = vec![false; steps.len()];
    let mut plan = Vec::with_capacity(steps.len());
    while plan.len() < steps.len() {
        let Some(next) = (0..steps.len()).find(|&i| !done[i] && deps[i].iter().all(|&j| done[j])) else {
            return Err(CardError::new("card.cycle", "$.steps", "步骤之间存在循环依赖，无法排出执行顺序"));
        };
        done[next] = true;
        plan.push(steps[next]["id"].as_str().unwrap().to_owned());
    }

    Ok(ValidatedCard { raw_value: root, digest, plan })
}

pub fn read_card_bytes_in_dir(dir: &Dir, path: &str, max_bytes: usize) -> io::Result<Vec<u8>> {
    let file = dir.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let mut raw = Vec::new();
    file.take((max_bytes + 1) as u64).read_to_end(&mut raw)?;
    Ok(raw)
}
