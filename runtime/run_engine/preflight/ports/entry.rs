//! R2b 预检与进程监管 · 连接入口：桥接本机授权绑定、准入静态参数工具与轨迹记录。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    run_admission::{self, Failure},
    telemetry::TraceCollector,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

pub use actual::{
    Capability, Connection, client_config, compile_schema, map_service_error, validate_schema,
};

const CODE_PATH: &str = "runtime/run_engine/preflight/code/impl.rs";

pub async fn run_preflight(
    card: &Value,
    inputs: &Value,
    bindings: &Bindings,
    cancel: &AtomicBool,
    connections: &mut Vec<Connection>,
    trace: Option<&TraceCollector>,
) -> Result<BTreeMap<String, Capability>, Failure> {
    if let Some(t) = trace {
        let tool_count = card["tools"].as_object().map(|m| m.len()).unwrap_or(0);
        t.enter("R2b", CODE_PATH, json!({"declared_tools": tool_count}));
    }
    let roles_map: BTreeMap<String, actual::RoleLaunchSpec> = bindings
        .roles
        .iter()
        .map(|(k, r)| {
            (
                k.clone(),
                actual::RoleLaunchSpec {
                    command: r.command.clone(),
                    args: r.args.clone(),
                    env: r.env.clone(),
                    tools: r.tools.clone(),
                },
            )
        })
        .collect();
    let res = actual::preflight_core(
        card,
        inputs,
        &roles_map,
        &bindings.cwd,
        cancel,
        connections,
        &run_admission::static_arguments,
        &run_admission::check_static_outputs,
    )
    .await
    .map_err(|e| Failure::new(e.code, e.path, e.detail));

    if let Some(t) = trace {
        match &res {
            Ok(caps) => t.exit(
                "R2b",
                CODE_PATH,
                json!({"connected_roles": connections.len(), "capabilities": caps.len()}),
            ),
            Err(err) => t.fail("R2b", CODE_PATH, "R2b", err.code, &err.detail),
        }
    }
    res
}
