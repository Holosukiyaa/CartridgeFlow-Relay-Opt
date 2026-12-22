//! R2c 按步执行器 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责按拓扑计划串行执行步骤：组装参数 -> 校验输入 Schema -> 发送原始单次可取消 MCP 请求（绝不触发 MRTR 轮询）
//! -> 适配返回结果 -> 控制总接收数据 <= 1 MiB -> 触发产物导入 -> 拼装最终输出。

use jsonschema::Validator;
use rmcp::{
    RoleClient, ServiceError,
    model::{CallToolRequest, CallToolRequestParams, CallToolResult, ClientRequest, ServerResult},
    service::{Peer, PeerRequestOptions, RequestHandle},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

pub const TOTAL_VALUES_LIMIT: usize = 1_048_576;

pub type StepValues = BTreeMap<String, Value>;
pub type StepIoOutcome = (Value, Result<(), &'static str>);

pub struct StepFailure {
    pub code: &'static str,
    pub path: &'static str,
    pub detail: String,
}

impl StepFailure {
    pub fn new(code: &'static str, path: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            path,
            detail: detail.into(),
        }
    }
}

pub struct ExecCapability<'a> {
    pub peer: Peer<RoleClient>,
    pub name: &'a str,
    pub role: &'a str,
    pub input: &'a Validator,
    pub output: Option<&'a Validator>,
}

pub fn adapt_tool_result(
    result: &CallToolResult,
    output_schema: Option<&Validator>,
    check_value: &dyn Fn(&Value) -> Result<usize, &'static str>,
    validate_schema: &dyn Fn(&Validator, &Value) -> Result<(), &'static str>,
) -> Result<Value, &'static str> {
    if result.is_error == Some(true) {
        return Err("run.tool");
    }
    let value = if let Some(value) = &result.structured_content {
        if !value.is_object() {
            return Err("run.result");
        }
        value.clone()
    } else {
        if output_schema.is_some() {
            return Err("run.result");
        }
        let [content] = result.content.as_slice() else {
            return Err("run.result");
        };
        Value::String(content.as_text().ok_or("run.result")?.text.clone())
    };
    check_value(&value)?;
    if let Some(schema) = output_schema {
        validate_schema(schema, &value)?;
    }
    Ok(value)
}

pub struct StepCallbacks<'a> {
    pub build_args: &'a (dyn Fn(&Value, &Value, &StepValues) -> Result<Value, &'static str> + Sync),
    pub validate_schema: &'a (dyn Fn(&Validator, &Value) -> Result<(), &'static str> + Sync),
    pub check_value: &'a (dyn Fn(&Value) -> Result<usize, &'static str> + Sync),
    pub build_outputs: &'a (dyn Fn(&Value, &Value, &StepValues) -> Result<Value, &'static str> + Sync),
    pub map_service_error: &'a (dyn Fn(ServiceError) -> (&'static str, &'static str, String) + Sync),
    pub on_publish_report: &'a mut (dyn FnMut(&Value, &str, &str) + Send),
    pub on_step_usage: Option<&'a mut (dyn FnMut(&str, Value) + Send)>,
    pub spawn_artifact_import: Option<&'a mut (dyn FnMut(&str, &str, Value, Value) -> tokio::task::JoinHandle<StepIoOutcome> + Send)>,
}

fn read_u64_field(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> u64 {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(n) = v.as_u64() {
                return n;
            }
            if let Some(f) = v.as_f64().filter(|x| x.is_finite() && *x >= 0.0) {
                return f.round() as u64;
            }
            if let Some(s) = v.as_str().and_then(|s| s.trim().parse::<u64>().ok()) {
                return s;
            }
        }
    }
    0
}

fn read_f64_field(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> f64 {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            if let Some(f) = v.as_f64().filter(|x| x.is_finite() && *x >= 0.0) {
                return f;
            }
            if let Some(s) = v.as_str().and_then(|s| s.trim().parse::<f64>().ok()).filter(|x| x.is_finite() && *x >= 0.0) {
                return s;
            }
        }
    }
    0.0
}

/// 从步骤返回对象中无侵入提取可选 `_usage` / `usage` / `_telemetry` 资源消耗快照（零破坏现有卡带协议）。
pub fn extract_step_usage(value: &Value) -> Option<Value> {
    let root_obj = value.as_object()?;
    let usage_obj = root_obj
        .get("_usage")
        .and_then(Value::as_object)
        .or_else(|| root_obj.get("usage").and_then(Value::as_object))
        .or_else(|| root_obj.get("_telemetry").and_then(Value::as_object))?;
    let input_tokens = read_u64_field(usage_obj, &["input_tokens", "prompt_tokens", "prompt_token_count"]);
    let output_tokens = read_u64_field(usage_obj, &["output_tokens", "completion_tokens", "candidates_token_count"]);
    let raw_total = read_u64_field(usage_obj, &["total_tokens", "total_token_count"]);
    let total_tokens = if raw_total > 0 { raw_total } else { input_tokens.saturating_add(output_tokens) };
    let image_count = read_u64_field(usage_obj, &["image_count", "images"]);
    let audio_chars = read_u64_field(usage_obj, &["audio_chars", "tts_chars"]);
    let est_cost_usd = read_f64_field(usage_obj, &["est_cost_usd", "cost_usd", "estimated_cost_usd"]);
    let calls = read_u64_field(usage_obj, &["calls", "api_calls"]).max(1) as u32;
    if total_tokens == 0 && image_count == 0 && audio_chars == 0 && est_cost_usd <= 0.0 {
        return None;
    }
    let provider = usage_obj
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let model = usage_obj
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    Some(serde_json::json!({
        "input_tokens": input_tokens,
        "output_tokens": output_tokens,
        "total_tokens": total_tokens,
        "image_count": image_count,
        "audio_chars": audio_chars,
        "est_cost_usd": est_cost_usd,
        "calls": calls,
        "provider": provider,
        "model": model,
    }))
}

pub async fn execute_steps_core(
    card: &Value,
    inputs: &Value,
    capabilities: &BTreeMap<String, ExecCapability<'_>>,
    report: &mut Value,
    pending: &mut Option<RequestHandle<RoleClient>>,
    inflight: &mut Option<usize>,
    local_step: &mut Option<usize>,
    io: &mut Option<tokio::task::JoinHandle<StepIoOutcome>>,
    cancel: &AtomicBool,
    callbacks: &mut StepCallbacks<'_>,
) -> Result<Value, StepFailure> {
    let mut received = StepValues::new();
    let mut received_bytes = 0usize;
    let plan = report["steps"].as_array().cloned().unwrap_or_default();

    for (index, entry) in plan.iter().enumerate() {
        let step_id = entry["id"]
            .as_str()
            .ok_or_else(|| StepFailure::new("run.card", "$.steps", "执行计划缺少步骤 id"))?;
        let step = card["steps"]
            .as_array()
            .and_then(|arr| arr.iter().find(|s| s["id"] == step_id))
            .ok_or_else(|| StepFailure::new("run.card", "$.steps", format!("卡带缺少步骤 `{step_id}`")))?;
        let alias = step["tool"]
            .as_str()
            .ok_or_else(|| StepFailure::new("run.card", "$.steps", format!("步骤 `{step_id}` 缺少 tool 字段")))?;
        let cap = capabilities
            .get(alias)
            .ok_or_else(|| StepFailure::new("run.tool", "$.tools", format!("步骤 `{step_id}` 引用的工具 `{alias}` 未完成预检")))?;

        let arguments = (callbacks.build_args)(step, inputs, &received)
            .map_err(|code| StepFailure::new(code, "$.steps", format!("步骤 `{step_id}` 参数解析失败")))?;
        (callbacks.validate_schema)(cap.input, &arguments).map_err(|code| {
            StepFailure::new(
                code,
                "$.steps",
                format!("步骤 `{step_id}` 动态参数不符合工具 `{}` 的输入 Schema", cap.name),
            )
        })?;

        let arg_map = arguments
            .as_object()
            .ok_or_else(|| StepFailure::new("run.arguments", "$.steps", format!("步骤 `{step_id}` 参数必须是 JSON 对象")))?
            .clone();
        let params = CallToolRequestParams::new(cap.name.to_owned()).with_arguments(arg_map);
        if cancel.load(Ordering::Acquire) {
            return Err(StepFailure::new("run.cancelled", "$", "发往外部工具前检测到取消信号"));
        }

        // 在第一次异步发送前标记 inflight，任何中途取消/超时都诚实进入 unknown。
        *inflight = Some(index);
        report["steps"][index]["status"] = "running".into();
        (callbacks.on_publish_report)(report, step_id, "running");

        let handle = cap
            .peer
            .send_cancellable_request(
                ClientRequest::CallToolRequest(CallToolRequest::new(params)),
                PeerRequestOptions::no_options(),
            )
            .await
            .map_err(|e| {
                let (code, path, detail) = (callbacks.map_service_error)(e);
                StepFailure::new(code, path, detail)
            })?;
        *pending = Some(handle);

        let raw_result = {
            let pending_handle = pending
                .as_mut()
                .ok_or_else(|| StepFailure::new("run.transport", "$.steps", format!("步骤 `{step_id}` 请求句柄丢失")))?;
            (&mut pending_handle.rx)
                .await
                .map_err(|_| StepFailure::new("run.transport", "$.steps", format!("步骤 `{step_id}` 等待响应通道中断")))?
        };
        *pending = None;
        let server_result = raw_result.map_err(|e| {
            let (code, path, detail) = (callbacks.map_service_error)(e);
            StepFailure::new(code, path, detail)
        })?;

        // 收到确定响应后，外部副作用已落定，解除 inflight 进入本地检验/导入阶段。
        *inflight = None;
        *local_step = Some(index);

        let (adapted, raw_tool_err) = match server_result {
            ServerResult::CallToolResult(res) => {
                let err_snippet = if res.is_error == Some(true) {
                    res.content
                        .iter()
                        .find_map(|c| c.as_text().map(|t| t.text.chars().take(400).collect::<String>()))
                } else {
                    None
                };
                (
                    adapt_tool_result(&res, cap.output, callbacks.check_value, callbacks.validate_schema),
                    err_snippet,
                )
            }
            _ => (Err("run.result"), None),
        };
        let value = match adapted {
            Ok(v) => v,
            Err(code) => {
                report["steps"][index]["status"] = "failed".into();
                let detail = match raw_tool_err {
                    Some(msg) if !msg.trim().is_empty() => {
                        format!("步骤 `{step_id}` 调用外部工具 `{}` 返回错误：{}", cap.name, msg.trim())
                    }
                    _ => format!("步骤 `{step_id}` 返回结果不符合工具输出约定（{code}）"),
                };
                return Err(StepFailure::new(code, "$.steps", detail));
            }
        };

        received_bytes += (callbacks.check_value)(&value)
            .map_err(|code| StepFailure::new(code, "$.steps", format!("步骤 `{step_id}` 返回值超出安全边界")))?;
        if received_bytes > TOTAL_VALUES_LIMIT {
            report["steps"][index]["status"] = "failed".into();
            return Err(StepFailure::new("run.limit", "$.steps", "累计接收数据超过 1 MiB 上限"));
        }

        if let Some(spawner) = callbacks.spawn_artifact_import.as_mut() {
            let job = spawner(cap.role, step_id, value.clone(), report.clone());
            *io = Some(job);
            let awaited = match io.as_mut() {
                Some(h) => h.await,
                None => {
                    return Err(StepFailure::new(
                        "run.storage",
                        "$",
                        "导入产物后台任务句柄丢失",
                    ));
                }
            };
            *io = None;
            let (updated_report, import_res) = awaited
                .map_err(|_| StepFailure::new("run.storage", "$", "导入产物后台任务异常中止"))?;
            *report = updated_report;
            import_res.map_err(|code| {
                StepFailure::new(code, "$", format!("步骤 `{step_id}` 声明的产物导入失败（{code}）"))
            })?;
        }

        *local_step = None;
        if let Some(usage_val) = extract_step_usage(&value)
            && let Some(cb) = callbacks.on_step_usage.as_mut()
        {
            cb(step_id, usage_val);
        }
        received.insert(step_id.to_owned(), value);
        report["steps"][index]["status"] = "succeeded".into();
        (callbacks.on_publish_report)(report, step_id, "succeeded");
    }

    (callbacks.build_outputs)(card, inputs, &received)
        .map_err(|code| StepFailure::new(code, "$.outputs", "最终输出拼装或类型校验失败"))
}
