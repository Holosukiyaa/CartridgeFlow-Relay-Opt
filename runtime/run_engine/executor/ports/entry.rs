//! R2c 按步执行器 · 连接入口：组合准入求值、预检连接、产物导入库与实时事件流。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    artifacts_vault,
    bindings_room::Bindings,
    records_vault::RecordStore,
    run_admission::{self, Failure, IoOutcome},
    run_preflight::{self, Capability, Connection},
    telemetry::{RunEvent, TraceCollector},
};
use jsonschema::Validator;
use rmcp::{RoleClient, model::CallToolResult, service::RequestHandle};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::AtomicBool},
};

const CODE_PATH: &str = "runtime/run_engine/executor/code/impl.rs";

pub fn adapt(result: &CallToolResult, output_schema: Option<&Validator>) -> Result<Value, &'static str> {
    actual::adapt_tool_result(
        result,
        output_schema,
        &run_admission::check_value,
        &run_preflight::validate_schema,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_steps(
    card: &Value,
    inputs: &Value,
    bindings: &Bindings,
    records: Option<Arc<RecordStore>>,
    capabilities: &BTreeMap<String, Capability>,
    connections: &[Connection],
    report: &mut Value,
    pending: &mut Option<RequestHandle<RoleClient>>,
    inflight: &mut Option<usize>,
    local_step: &mut Option<usize>,
    io: &mut Option<tokio::task::JoinHandle<IoOutcome>>,
    cancel: &Arc<AtomicBool>,
    on_progress: &mut (dyn FnMut(&Value) + Send),
    trace: Option<&TraceCollector>,
) -> Result<Value, Failure> {
    let request_id = report["request_id"].as_str().unwrap_or("").to_owned();
    let total_steps = report["steps"].as_array().map(|a| a.len()).unwrap_or(0);
    if let Some(t) = trace {
        t.enter("R2c", CODE_PATH, json!({"request_id": request_id, "steps": total_steps}));
    }

    let mut exec_caps = BTreeMap::new();
    for (alias, cap) in capabilities {
        let role = card["tools"][alias]["role"].as_str().unwrap_or("");
        let peer = connections[cap.connection]
            .service
            .as_ref()
            .unwrap()
            .peer()
            .clone();
        exec_caps.insert(
            alias.clone(),
            actual::ExecCapability {
                peer,
                name: &cap.name,
                role,
                input: &cap.input,
                output: cap.output.as_ref(),
            },
        );
    }

    let mut publish_cb = |rep: &Value, step_id: &str, status: &str| {
        on_progress(rep);
        if let Some(t) = trace {
            t.emit_event(RunEvent::StepStatusChanged {
                request_id: request_id.clone(),
                step_id: step_id.to_owned(),
                status: status.to_owned(),
            });
        }
    };

    let mut import_spawner = |role: &str, step_id: &str, value: Value, mut rep: Value| {
        let records = records.clone().unwrap();
        let source = bindings.roles[role].artifacts_root.clone();
        let cancel_flag = cancel.clone();
        let step_name = step_id.to_owned();
        let trace_clone = trace.cloned();
        tokio::task::spawn_blocking(move || {
            let result = (|| {
                let dir = records
                    .run_dir(rep["request_id"].as_str().unwrap())
                    .map_err(|_| "run.storage")?;
                let mut files: Vec<Value> = rep["artifacts"].as_array().cloned().unwrap_or_default();
                let imported = artifacts_vault::import(
                    source.as_deref(),
                    &dir,
                    &step_name,
                    &value,
                    &mut files,
                    &cancel_flag,
                    trace_clone.as_ref(),
                )
                .map_err(|(code, _)| code);
                rep["artifacts"] = files.into();
                imported
            })();
            (rep, result)
        })
    };

    let mut usage_cb = |step_id: &str, usage: Value| {
        if let Some(t) = trace {
            t.emit_event(RunEvent::StepUsage {
                request_id: request_id.clone(),
                step_id: step_id.to_owned(),
                usage,
            });
        }
    };

    let mut callbacks = actual::StepCallbacks {
        build_args: &run_admission::arguments,
        validate_schema: &run_preflight::validate_schema,
        check_value: &run_admission::check_value,
        build_outputs: &run_admission::outputs,
        map_service_error: &run_preflight::map_service_error,
        on_publish_report: &mut publish_cb,
        on_step_usage: Some(&mut usage_cb),
        spawn_artifact_import: if records.is_some() {
            Some(&mut import_spawner)
        } else {
            None
        },
    };

    let outcome = actual::execute_steps_core(
        card,
        inputs,
        &exec_caps,
        report,
        pending,
        inflight,
        local_step,
        io,
        cancel,
        &mut callbacks,
    )
    .await
    .map_err(|e| Failure::new(e.code, e.path, e.detail));

    match &outcome {
        Ok(outputs) => {
            if let Some(t) = trace {
                t.exit(
                    "R2c",
                    CODE_PATH,
                    json!({"steps_completed": total_steps, "output_keys": outputs.as_object().map(|m| m.len()).unwrap_or(0)}),
                );
            }
        }
        Err(err) => crate::telemetry::record_failure(trace, "R2c", CODE_PATH, "R2c", err.code, &err.detail),
    }
    outcome
}
