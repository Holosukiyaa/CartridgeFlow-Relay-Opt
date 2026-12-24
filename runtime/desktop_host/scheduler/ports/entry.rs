//! R4c 触发与恢复调度 · 连接入口：组合策略阈值(R4a)、实例状态(R4b)与轨迹录制(B5)，执行重开恢复与漏跑裁决。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    instance_policy::EffectivePolicy,
    instance_store::{InstanceRecord, InstanceStatus, TriggerKind},
    telemetry::TraceCollector,
};
use serde_json::json;

pub use actual::{
    RecoveryDecision, compute_next_daily_due, compute_next_due_after, is_interval_due,
    parse_daily_hhmm,
};

const CODE_PATH: &str = "runtime/desktop_host/scheduler/code/impl.rs";

pub fn evaluate_recovery(
    instance: &InstanceRecord,
    policy: &EffectivePolicy,
    now_epoch: u64,
    trace: Option<&TraceCollector>,
) -> RecoveryDecision {
    if let Some(t) = trace {
        t.enter(
            "R4c",
            CODE_PATH,
            json!({
                "instance_id": instance.id,
                "status": instance.status,
                "trigger": instance.trigger.kind
            }),
        );
    }
    let is_scheduled = matches!(instance.trigger.kind, TriggerKind::Interval | TriggerKind::DailyAt);
    let effective_interval = match instance.trigger.kind {
        TriggerKind::Interval => instance.trigger.interval_secs,
        TriggerKind::DailyAt => Some(86_400),
        TriggerKind::Manual => None,
    };
    let (daily_time, tz_offset_mins) = match instance.trigger.kind {
        TriggerKind::DailyAt => (
            Some(instance.trigger.daily_time.as_deref().unwrap_or("08:00")),
            Some(instance.trigger.tz_offset_mins.unwrap_or(480)),
        ),
        _ => (None, None),
    };
    let input = actual::RecoveryInput {
        is_paused: instance.status == InstanceStatus::Paused,
        is_needs_attention: instance.status == InstanceStatus::NeedsAttention,
        is_interval: is_scheduled,
        interval_secs: effective_interval,
        daily_time,
        tz_offset_mins,
        next_due_epoch: instance.trigger.next_due_epoch,
        last_round_status: instance.last_round_status.as_deref(),
        missed_ask_threshold: policy.missed_ask_threshold,
        now_epoch,
    };
    let decision = actual::evaluate_recovery_core(&input);
    if let Some(t) = trace {
        t.exit("R4c", CODE_PATH, json!(decision));
    }
    decision
}
