//! R4a 轻量策略层 · 连接入口：合成三层策略并向 B5 上报策略裁决轨迹。

#[path = "../code/impl.rs"]
mod actual;

use crate::telemetry::TraceCollector;
use serde_json::json;

pub use actual::{
    BasePolicyBounds, EffectivePolicy, PolicyOverrides, validate_interval_secs,
};

const CODE_PATH: &str = "runtime/desktop_host/policy/code/impl.rs";

pub fn resolve_policy(
    base: &BasePolicyBounds,
    overrides: &PolicyOverrides,
    user_execution_authorized: bool,
    open_input_keys: &[String],
    trace: Option<&TraceCollector>,
) -> Result<EffectivePolicy, String> {
    if let Some(t) = trace {
        t.enter(
            "R4a",
            CODE_PATH,
            json!({
                "authorized": user_execution_authorized,
                "open_inputs": open_input_keys.len()
            }),
        );
    }
    let res = actual::resolve_policy_core(base, overrides, user_execution_authorized, open_input_keys);
    if let Some(t) = trace {
        match &res {
            Ok(eff) => t.exit(
                "R4a",
                CODE_PATH,
                json!({
                    "missed_ask_threshold": eff.missed_ask_threshold,
                    "max_auto_retries": eff.max_auto_retries,
                    "authorized": eff.resource_execution_authorized
                }),
            ),
            Err(err) => t.fail("R4a", CODE_PATH, "R4a", "policy.invalid", err),
        }
    }
    res
}
