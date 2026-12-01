//! R2a 准入与幂等 · 连接入口：组合卡带规则引用解码、严格摘要、请求号校验与轨迹采集。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    card_rules::{self, Reference},
    safe_fs, strict_json,
    telemetry::TraceCollector,
};
use serde_json::{Value, json};

pub use actual::{
    AdmissionBook, Failure, IoOutcome, MAX_ACCEPTED_SLOTS, SlotCheck, Values, check_existing_slot,
    check_value, error_json, stop_report, tool_response, try_admit_slot,
};

const CODE_PATH: &str = "runtime/run_engine/admission/code/impl.rs";

pub fn valid_id(id: &str) -> bool {
    safe_fs::is_valid_request_id(id)
}

fn decode_owned(value: &Value) -> Result<actual::OwnedRef, ()> {
    match card_rules::decode_reference(value, "$").map_err(|_| ())? {
        Reference::Literal(v) => Ok(actual::OwnedRef::Literal(v.clone())),
        Reference::Input(s) => Ok(actual::OwnedRef::Input(s.to_owned())),
        Reference::Step(s) => Ok(actual::OwnedRef::Step(s.to_owned())),
    }
}

fn helpers() -> actual::ValueHelpers<'static> {
    actual::ValueHelpers {
        value_matches: &card_rules::value_matches,
        decode_ref: &decode_owned,
    }
}

pub fn check_inputs(card: &Value, inputs: &Value) -> Result<(), &'static str> {
    actual::check_inputs_core(card, inputs, &helpers())
}

pub fn resolve(reference: &Value, inputs: &Value, steps: &Values) -> Result<Option<Value>, &'static str> {
    actual::resolve_core(reference, inputs, steps, &helpers())
}

pub fn arguments(step: &Value, inputs: &Value, steps: &Values) -> Result<Value, &'static str> {
    actual::arguments_core(step, inputs, steps, &helpers())
}

pub fn static_arguments(step: &Value, inputs: &Value) -> Result<Option<Value>, &'static str> {
    actual::static_arguments_core(step, inputs, &helpers())
}

pub fn check_static_outputs(card: &Value, inputs: &Value) -> Result<(), &'static str> {
    actual::check_static_outputs_core(card, inputs, &helpers())
}

pub fn outputs(card: &Value, inputs: &Value, steps: &Values) -> Result<Value, &'static str> {
    actual::outputs_core(card, inputs, steps, &helpers())
}

pub fn compute_input_digest(inputs: &Value) -> Option<String> {
    strict_json::canonical_digest(inputs).ok()
}

/// 执行准入前静态体检（卡带加载核验、固定摘要核对、输入类型校验、静态参数上限核验）。
pub fn screen_request(
    request_id: &str,
    snapshot: &Value,
    inputs: &Value,
    expected_digest: Option<&str>,
    trace: Option<&TraceCollector>,
) -> Result<(Value, Value), Value> {
    if let Some(t) = trace {
        t.enter("R2a", CODE_PATH, json!({"request_id": request_id, "pinned": expected_digest.is_some()}));
    }
    let mut report = json!({"request_id": request_id, "status": "running", "steps": []});
    if let Some(digest) = compute_input_digest(inputs) {
        report["input_digest"] = digest.into();
    }
    let Some(card) = snapshot.get("card") else {
        stop_report(&mut report, "rejected", "run.card", "$.path");
        if let Some(t) = trace {
            t.fail("R2a", CODE_PATH, "R2a", "run.card", "无法加载合法卡带");
        }
        return Err(report);
    };
    if expected_digest.is_some_and(|d| snapshot["validation"]["digest"].as_str() != Some(d)) {
        stop_report(&mut report, "rejected", "run.card_changed", "$.path");
        if let Some(t) = trace {
            t.fail("R2a", CODE_PATH, "R2a", "run.card_changed", "卡带内容已偏离预期摘要");
        }
        return Err(report);
    }
    report["card_digest"] = snapshot["validation"]["digest"].clone();
    report["steps"] = snapshot["validation"]["plan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| json!({"id": id, "status": "not_started"}))
        .collect();
    if let Err(code) = check_inputs(card, inputs) {
        stop_report(&mut report, "rejected", code, "$.inputs");
        if let Some(t) = trace {
            t.fail("R2a", CODE_PATH, "R2a", code, "输入值不符合卡带契约或超出安全上限");
        }
        return Err(report);
    }
    for step in card["steps"].as_array().unwrap() {
        if let Err(code) = static_arguments(step, inputs) {
            stop_report(&mut report, "rejected", code, "$.steps");
            if let Some(t) = trace {
                t.fail("R2a", CODE_PATH, "R2a", code, "仅依赖输入的步骤参数已超出大小或深度上限");
            }
            return Err(report);
        }
    }
    if let Some(t) = trace {
        t.exit(
            "R2a",
            CODE_PATH,
            json!({
                "request_id": request_id,
                "card_digest": report["card_digest"],
                "steps": report["steps"].as_array().map(|a| a.len()).unwrap_or(0)
            }),
        );
    }
    Ok((card.clone(), report))
}

pub fn record_slot_reject(trace: Option<&TraceCollector>, code: &str, detail: &str) {
    if let Some(t) = trace {
        t.fail("R2a", CODE_PATH, "R2a", code, detail);
    }
}
