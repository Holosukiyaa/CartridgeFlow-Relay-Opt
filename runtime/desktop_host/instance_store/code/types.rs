//! R4b 实例与独立记忆 · 实例状态、触发规格、看门狗配置与记忆/管家数据结构。

use super::RoundUsageSummary;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstanceStatus {
    Active,
    Paused,
    NeedsAttention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Manual,
    Interval,
    DailyAt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerSpec {
    pub kind: TriggerKind,
    pub interval_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_mins: Option<i32>,
    pub last_run_at_epoch: Option<u64>,
    pub next_due_epoch: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyOverrideSnap {
    pub max_auto_retries: Option<u32>,
    pub missed_ask_threshold: Option<u32>,
    pub memory_max_entries: Option<usize>,
}

impl Default for PolicyOverrideSnap {
    fn default() -> Self {
        Self {
            max_auto_retries: None,
            missed_ask_threshold: None,
            memory_max_entries: None,
        }
    }
}

/// 实例看门狗、寿命配额与跨房供料联动配置（0 Token 确定性哨兵先检测，命中异常再唤醒 AI 深度分析）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchdogConfig {
    #[serde(default = "default_watchdog_enabled")]
    pub enabled: bool,
    /// 连续多少轮“执行成功但产出为空或关键计数为 0”时触发软异常告警（0 表示关闭该项）
    #[serde(default = "default_empty_output_streak")]
    pub empty_output_streak_threshold: u32,
    /// 本轮耗时超过历史均值多少倍且 ≥ 15 秒时触发慢轮次预警（0.0 表示关闭该项）
    #[serde(default = "default_duration_spike_multiplier")]
    pub duration_spike_multiplier: f64,
    /// 每跑满多少轮自动触发一次管家周期复盘优化 Loop（0 表示关闭自动复盘）
    #[serde(default = "default_reflect_every_n")]
    pub reflect_every_n_rounds: u32,
    /// 限时自动停机截止时间戳（Unix 秒；到点自动切 Paused 并可选联动唤醒下游实例）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pause_at_epoch: Option<u64>,
    /// 限轮定量自动停机剩余轮数（每跑完 1 轮减 1；归零自动切 Paused 并可选联动唤醒下游实例）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rounds_remaining: Option<u64>,
    /// 跨实例流水线联动目标：当本实例限时/限轮任务完成停机（或库存达标）时，自动唤醒下游实例 ID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_complete_wake_instance_id: Option<String>,
    /// 库存达标自动联动阈值：共享数据仓中 24h 内未播鲜活新料 ≥ 该条数时自动唤醒下游实例（None 或 0 表示关闭）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_wake_on_fresh_count: Option<u64>,
    /// 单日 Token 预算上限（None 或 0 表示不限制）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_token_limit: Option<u64>,
    /// 单日费用预算上限 USD（None 或 <= 0 表示不限制）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_cost_limit_usd: Option<f64>,
    /// 资源预算黄线告警阈值百分比（默认 70%，范围 10..=95）
    #[serde(default = "default_budget_warn_pct")]
    pub budget_warn_pct: u32,
    /// 单轮 Token 异常飙升硬顶熔断阈值（None 或 0 表示关闭）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_token_spike_limit: Option<u64>,
    /// 达到 100% 预算红线后是否在本轮收官后自动软停（默认 true，绝不半路腰斩产物）
    #[serde(default = "default_budget_pause_on_limit")]
    pub budget_pause_on_limit: bool,
    /// 是否由单日预算红线自动软停（用于次日额度重置或调高阈值后自动恢复；用户手动暂停/恢复会清零该标记）
    #[serde(default)]
    pub paused_by_budget: bool,
}

pub(super) fn default_budget_warn_pct() -> u32 {
    70
}

pub(super) fn default_budget_pause_on_limit() -> bool {
    true
}

fn default_watchdog_enabled() -> bool {
    true
}

fn default_empty_output_streak() -> u32 {
    2
}

fn default_duration_spike_multiplier() -> f64 {
    3.0
}

fn default_reflect_every_n() -> u32 {
    5
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            enabled: default_watchdog_enabled(),
            empty_output_streak_threshold: default_empty_output_streak(),
            duration_spike_multiplier: default_duration_spike_multiplier(),
            reflect_every_n_rounds: default_reflect_every_n(),
            auto_pause_at_epoch: None,
            max_rounds_remaining: None,
            on_complete_wake_instance_id: None,
            auto_wake_on_fresh_count: None,
            daily_token_limit: None,
            daily_cost_limit_usd: None,
            budget_warn_pct: default_budget_warn_pct(),
            round_token_spike_limit: None,
            budget_pause_on_limit: default_budget_pause_on_limit(),
            paused_by_budget: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceRecord {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub card_id: String,
    pub card_digest: String,
    pub status: InstanceStatus,
    pub trigger: TriggerSpec,
    pub active_inputs: Map<String, Value>,
    pub pending_inputs: Option<Map<String, Value>>,
    pub policy_overrides: PolicyOverrideSnap,
    #[serde(default)]
    pub watchdog: WatchdogConfig,
    pub missed_pending_count: u32,
    pub total_rounds: u64,
    pub last_round_id: Option<String>,
    pub last_round_status: Option<String>,
    pub notice: Option<String>,
    pub created_at_epoch: u64,
    pub updated_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRoundEntry {
    pub round_id: String,
    pub timestamp_epoch: u64,
    pub trigger_reason: String,
    pub status: String,
    pub inputs_used: Map<String, Value>,
    pub outputs_summary: Value,
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoundUsageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_rev: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstanceMemory {
    pub schema: String,
    pub instance_id: String,
    #[serde(default)]
    pub rounds: Vec<MemoryRoundEntry>,
    #[serde(default)]
    pub facts: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceLogEntry {
    pub timestamp_epoch: u64,
    pub kind: String,
    pub message: String,
}

/// 单实例专属管家状态（物理存放在 `<runs_root>-instances/<id>/steward_state.json`，同卡带多实例绝不串话）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstanceStewardDiskState {
    pub schema: String,
    pub instance_id: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(default)]
    pub pending_proposals: Vec<Value>,
    #[serde(default)]
    pub latest_briefing: Option<Value>,
}

/// 运行台总控调度 AI 独立状态（物理存放在 `_fleet_steward.json`，绝不存储任何单实例私有记忆本）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetStewardDiskState {
    pub schema: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(default)]
    pub pending_proposals: Vec<Value>,
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
