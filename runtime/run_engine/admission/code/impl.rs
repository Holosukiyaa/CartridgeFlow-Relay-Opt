//! R2a 准入与幂等 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责请求 ID 合法性、输入/静态参数/静态输出边界检查、32 条永久槽位管理、单并发闸门与同 ID 幂等/冲突判定。

use rmcp::model::CallToolResult;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, VecDeque};

pub const MAX_ACCEPTED_SLOTS: usize = 32;
pub const MAX_SAFE_NUMBER: f64 = 9_007_199_254_740_991.0;
pub const MAX_VALUE_BYTES: usize = 256 * 1024;

pub type Values = BTreeMap<String, Value>;
pub type IoOutcome = (Value, Result<(), &'static str>);

#[derive(Debug, Clone)]
pub struct Failure {
    pub code: &'static str,
    pub path: &'static str,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, path: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            path,
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum OwnedRef {
    Literal(Value),
    Input(String),
    Step(String),
}

pub struct ValueHelpers<'a> {
    pub value_matches: &'a dyn Fn(&Value, &Value) -> bool,
    pub decode_ref: &'a dyn Fn(&Value) -> Result<OwnedRef, ()>,
}

pub fn error_json(code: &str, path: &str) -> Value {
    let message = match code {
        "run.storage" => "Unable to store the run durably.",
        "run.integrity" => "Unable to verify the saved run.",
        "run.artifacts" => "Unable to import declared artifacts.",
        "run.card" => "Unable to load a valid card.",
        "run.card_changed" => "Card no longer matches the approved version.",
        "run.inputs" => "Inputs do not satisfy the card contract.",
        "run.conflict" => "Request identifier belongs to different content.",
        "run.busy" => "Another run is active.",
        "run.capacity" => "The accepted request cache is full.",
        "run.cancelled" => "Run was cancelled; dispatched effects may have occurred.",
        "run.timeout" => "Run deadline expired; dispatched effects may have occurred.",
        "run.transport" => "External communication failed; dispatched effects may have occurred.",
        "run.cleanup" => "Direct child exit could not be confirmed.",
        "run.limit" => "Runtime value or schema limit exceeded.",
        "run.binding" => "A declared capability is not authorized.",
        "run.discovery" => "External tool discovery is unsupported or ambiguous.",
        "run.protocol" => "External protocol version is unsupported.",
        "run.start" => "Unable to start an external service.",
        "run.schema" => "Tool schema or arguments could not be validated.",
        "run.tool" => "External tool reported failure.",
        _ => "Runtime value does not satisfy the card contract.",
    };
    json!({"code": code, "path": path, "message": message})
}

pub fn stop_report(report: &mut Value, status: &str, code: &str, path: &str) {
    report["status"] = status.into();
    report["error"] = error_json(code, path);
    if let Some(obj) = report.as_object_mut() {
        obj.remove("outputs");
    }
}

pub fn tool_response(body: Value) -> CallToolResult {
    if matches!(body["status"].as_str(), Some("succeeded" | "running")) {
        CallToolResult::structured(body)
    } else {
        CallToolResult::structured_error(body)
    }
}

fn check_bounded_depth(value: &Value, depth: usize) -> Result<(), &'static str> {
    match value {
        Value::Number(number) => {
            let n = number.as_f64().ok_or("run.limit")?;
            if !n.is_finite() || n.abs() > MAX_SAFE_NUMBER {
                return Err("run.limit");
            }
        }
        Value::Array(values) => {
            if depth >= 32 {
                return Err("run.limit");
            }
            for item in values {
                check_bounded_depth(item, depth + 1)?;
            }
        }
        Value::Object(map) => {
            if depth >= 32 {
                return Err("run.limit");
            }
            for item in map.values() {
                check_bounded_depth(item, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn check_value(value: &Value) -> Result<usize, &'static str> {
    check_bounded_depth(value, 0)?;
    let size = serde_json::to_vec(value).map_err(|_| "run.limit")?.len();
    if size > MAX_VALUE_BYTES {
        return Err("run.limit");
    }
    Ok(size)
}

pub fn resolve_core(
    reference: &Value,
    inputs: &Value,
    steps: &Values,
    helpers: &ValueHelpers<'_>,
) -> Result<Option<Value>, &'static str> {
    match (helpers.decode_ref)(reference).map_err(|_| "run.reference")? {
        OwnedRef::Literal(value) => Ok(Some(value)),
        OwnedRef::Input(name) => Ok(inputs.get(&name).cloned()),
        OwnedRef::Step(name) => steps.get(&name).cloned().map(Some).ok_or("run.reference"),
    }
}

pub fn arguments_core(
    step: &Value,
    inputs: &Value,
    steps: &Values,
    helpers: &ValueHelpers<'_>,
) -> Result<Value, &'static str> {
    let mut args = Map::new();
    for (name, reference) in step["args"].as_object().ok_or("run.arguments")? {
        if let Some(value) = resolve_core(reference, inputs, steps, helpers)? {
            args.insert(name.clone(), value);
        }
    }
    let args = Value::Object(args);
    check_value(&args)?;
    Ok(args)
}

pub fn static_arguments_core(
    step: &Value,
    inputs: &Value,
    helpers: &ValueHelpers<'_>,
) -> Result<Option<Value>, &'static str> {
    let args = step["args"].as_object().ok_or("run.arguments")?;
    let mut dynamic = false;
    for reference in args.values() {
        if matches!(
            (helpers.decode_ref)(reference).map_err(|_| "run.reference")?,
            OwnedRef::Step(_)
        ) {
            dynamic = true;
        }
    }
    if dynamic {
        return Ok(None);
    }
    arguments_core(step, inputs, &Values::new(), helpers).map(Some)
}

pub fn check_static_outputs_core(
    card: &Value,
    inputs: &Value,
    helpers: &ValueHelpers<'_>,
) -> Result<(), &'static str> {
    for spec in card["outputs"].as_object().ok_or("run.outputs")?.values() {
        if matches!(
            (helpers.decode_ref)(&spec["from"]).map_err(|_| "run.reference")?,
            OwnedRef::Step(_)
        ) {
            continue;
        }
        let value = resolve_core(&spec["from"], inputs, &Values::new(), helpers)?
            .ok_or("run.outputs")?;
        check_value(&value)?;
        if !(helpers.value_matches)(&value, &spec["type"]) {
            return Err("run.outputs");
        }
    }
    Ok(())
}

pub fn check_inputs_core(
    card: &Value,
    inputs: &Value,
    helpers: &ValueHelpers<'_>,
) -> Result<(), &'static str> {
    check_value(inputs)?;
    let supplied = inputs.as_object().ok_or("run.inputs")?;
    let declared = card["inputs"].as_object().ok_or("run.inputs")?;
    if supplied.keys().any(|key| !declared.contains_key(key)) {
        return Err("run.inputs");
    }
    for (name, spec) in declared {
        match supplied.get(name) {
            Some(value) if !(helpers.value_matches)(value, &spec["type"]) => {
                return Err("run.inputs");
            }
            None if spec["required"] == true => return Err("run.inputs"),
            _ => {}
        }
    }
    check_static_outputs_core(card, inputs, helpers)
}

pub fn outputs_core(
    card: &Value,
    inputs: &Value,
    steps: &Values,
    helpers: &ValueHelpers<'_>,
) -> Result<Value, &'static str> {
    let mut result = Map::new();
    for (name, spec) in card["outputs"].as_object().ok_or("run.outputs")? {
        let value = resolve_core(&spec["from"], inputs, steps, helpers)?.ok_or("run.outputs")?;
        check_value(&value)?;
        if !(helpers.value_matches)(&value, &spec["type"]) {
            return Err("run.outputs");
        }
        result.insert(name.clone(), value);
    }
    Ok(Value::Object(result))
}

#[derive(Default)]
pub struct AdmissionBook {
    pub accepted: BTreeMap<String, Value>,
    pub order: VecDeque<String>,
    pub rolling_limit: Option<usize>,
    pub active: Option<String>,
    pub owner: Option<tokio::task::JoinHandle<()>>,
    pub owner_joining: bool,
    pub owner_failed: bool,
    pub unfinished_io: Vec<tokio::task::JoinHandle<IoOutcome>>,
}

pub enum SlotCheck {
    Replay(Value),
    Conflict,
    Rejected(&'static str),
    Admit,
}

pub fn check_existing_slot(
    book: &AdmissionBook,
    request_id: &str,
    card_digest: &Value,
    input_digest: &Value,
) -> Option<Result<Value, &'static str>> {
    let previous = book.accepted.get(request_id)?;
    if previous["card_digest"] != *card_digest || previous["input_digest"] != *input_digest {
        Some(Err("run.conflict"))
    } else {
        Some(Ok(previous.clone()))
    }
}

pub fn try_admit_slot(
    book: &mut AdmissionBook,
    request_id: &str,
    report: &Value,
    eof_reached: bool,
) -> SlotCheck {
    if let Some(previous) = book.accepted.get(request_id) {
        if previous["card_digest"] == report["card_digest"]
            && previous["input_digest"] == report["input_digest"]
        {
            return SlotCheck::Replay(previous.clone());
        }
        return SlotCheck::Conflict;
    }
    if eof_reached {
        return SlotCheck::Rejected("run.cancelled");
    }
    if book.active.is_some() {
        return SlotCheck::Rejected("run.busy");
    }
    if let Some(limit) = book.rolling_limit {
        let cap = limit.max(1);
        while book.accepted.len() >= cap {
            let Some(oldest) = book.order.pop_front() else {
                break;
            };
            if book.active.as_deref() != Some(oldest.as_str()) {
                book.accepted.remove(&oldest);
            }
        }
    } else if book.accepted.len() >= MAX_ACCEPTED_SLOTS {
        return SlotCheck::Rejected("run.capacity");
    }
    book.active = Some(request_id.to_owned());
    book.accepted.insert(request_id.to_owned(), report.clone());
    book.order.push_back(request_id.to_owned());
    SlotCheck::Admit
}
