//! R4b 实例与独立记忆 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责每个长期运行实例的独立目录持久化、独立跨轮次记忆本（同卡带多实例绝不串记忆）、
//! 公开参数“下一轮生效”热更新草稿与提交、以及实例专属运行日志（events.jsonl）。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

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
}

fn default_budget_warn_pct() -> u32 {
    70
}

fn default_budget_pause_on_limit() -> bool {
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
        }
    }
}

/// 单轮资源消耗摘要（记录在 memory.json 与 usage.jsonl 中）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoundUsageSummary {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub total_tokens: u64,
    #[serde(default)]
    pub image_count: u64,
    #[serde(default)]
    pub audio_chars: u64,
    #[serde(default)]
    pub est_cost_usd: f64,
    #[serde(default)]
    pub calls: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

impl RoundUsageSummary {
    pub fn is_empty(&self) -> bool {
        self.total_tokens == 0
            && self.input_tokens == 0
            && self.output_tokens == 0
            && self.image_count == 0
            && self.audio_chars == 0
            && self.est_cost_usd <= 0.0
    }

    pub fn merge_step(&mut self, val: &Value) {
        let Some(obj) = val.as_object() else { return };
        let inp = obj.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
        let out = obj.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
        let raw_tot = obj.get("total_tokens").and_then(Value::as_u64).unwrap_or(0);
        let tot = if raw_tot > 0 { raw_tot } else { inp.saturating_add(out) };
        let img = obj.get("image_count").and_then(Value::as_u64).unwrap_or(0);
        let aud = obj.get("audio_chars").and_then(Value::as_u64).unwrap_or(0);
        let cost = obj
            .get("est_cost_usd")
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite() && *x >= 0.0)
            .unwrap_or(0.0);
        let calls = obj.get("calls").and_then(Value::as_u64).unwrap_or(1).max(1) as u32;
        if tot == 0 && img == 0 && aud == 0 && cost <= 0.0 {
            return;
        }
        self.input_tokens = self.input_tokens.saturating_add(inp);
        self.output_tokens = self.output_tokens.saturating_add(out);
        self.total_tokens = self.total_tokens.saturating_add(tot);
        self.image_count = self.image_count.saturating_add(img);
        self.audio_chars = self.audio_chars.saturating_add(aud);
        self.est_cost_usd += cost;
        self.calls = self.calls.saturating_add(calls);
        if self.provider.is_none() {
            self.provider = obj
                .get("provider")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
        if self.model.is_none() {
            self.model = obj
                .get("model")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
    }
}

/// 递归扫描任意输出对象中的可选 `_usage` / `usage` / `_telemetry` 作为回退采集来源。
pub fn collect_usage_from_outputs(val: &Value, acc: &mut RoundUsageSummary) {
    match val {
        Value::Object(map) => {
            for key in ["_usage", "usage", "_telemetry"] {
                if let Some(u) = map.get(key).filter(|v| v.is_object()) {
                    acc.merge_step(u);
                }
            }
            for (k, v) in map {
                if !matches!(k.as_str(), "_usage" | "usage" | "_telemetry") {
                    collect_usage_from_outputs(v, acc);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter().take(16) {
                collect_usage_from_outputs(item, acc);
            }
        }
        _ => {}
    }
}

/// 资源消耗账本单行（追加写入 `<instance_id>/usage.jsonl` 与 `_fleet_usage.jsonl`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageLedgerEntry {
    pub timestamp_epoch: u64,
    pub instance_id: String,
    pub instance_name: String,
    pub card_id: String,
    pub round_id: String,
    pub source: String, // "round" | "steward"
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    #[serde(default)]
    pub image_count: u64,
    #[serde(default)]
    pub audio_chars: u64,
    #[serde(default)]
    pub est_cost_usd: f64,
    #[serde(default)]
    pub calls: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// 全站机队级资源预算与告警阈值配置（持久化于 `_fleet_budget.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetBudgetConfig {
    #[serde(default = "default_fleet_budget_schema")]
    pub schema: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_token_limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_cost_limit_usd: Option<f64>,
    #[serde(default = "default_budget_warn_pct")]
    pub warn_pct: u32,
    #[serde(default = "default_budget_pause_on_limit")]
    pub pause_all_on_limit: bool,
    #[serde(default)]
    pub updated_at_epoch: u64,
}

fn default_fleet_budget_schema() -> String {
    "relay.fleet-budget/1".into()
}

impl Default for FleetBudgetConfig {
    fn default() -> Self {
        Self {
            schema: default_fleet_budget_schema(),
            daily_token_limit: None,
            daily_cost_limit_usd: None,
            warn_pct: default_budget_warn_pct(),
            pause_all_on_limit: default_budget_pause_on_limit(),
            updated_at_epoch: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageWindowStats {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub image_count: u64,
    pub audio_chars: u64,
    pub est_cost_usd: f64,
    pub rounds: u64,
    pub calls: u64,
}

impl UsageWindowStats {
    fn add_entry(&mut self, e: &UsageLedgerEntry) {
        self.input_tokens = self.input_tokens.saturating_add(e.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(e.output_tokens);
        self.total_tokens = self.total_tokens.saturating_add(e.total_tokens);
        self.image_count = self.image_count.saturating_add(e.image_count);
        self.audio_chars = self.audio_chars.saturating_add(e.audio_chars);
        self.est_cost_usd += e.est_cost_usd;
        if e.source == "round" {
            self.rounds = self.rounds.saturating_add(1);
        }
        self.calls = self.calls.saturating_add(e.calls.max(1) as u64);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceUsageView {
    pub instance_id: String,
    pub instance_name: String,
    pub card_id: String,
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub today_rounds: u64,
    pub last_7d_tokens: u64,
    pub last_7d_cost_usd: f64,
    pub daily_token_limit: Option<u64>,
    pub daily_cost_limit_usd: Option<f64>,
    pub warn_pct: u32,
    pub round_token_spike_limit: Option<u64>,
    pub budget_pause_on_limit: bool,
    pub pct_used: f64,
    pub alert_level: String, // "ok" | "warn" | "critical"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderUsageView {
    pub name: String,
    pub today_tokens: u64,
    pub today_cost_usd: f64,
    pub last_7d_tokens: u64,
    pub last_7d_cost_usd: f64,
    pub calls_7d: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRollup {
    pub as_of_epoch: u64,
    pub today: UsageWindowStats,
    pub last_24h: UsageWindowStats,
    pub last_7d: UsageWindowStats,
    pub fleet_budget: FleetBudgetConfig,
    pub fleet_pct_used: f64,
    pub fleet_alert_level: String, // "ok" | "warn" | "critical"
    pub by_instance: Vec<InstanceUsageView>,
    pub by_provider: Vec<ProviderUsageView>,
    pub by_model: Vec<ProviderUsageView>,
    pub recent_entries: Vec<UsageLedgerEntry>,
}

pub fn compute_budget_pct_and_level(
    tokens: u64,
    cost_usd: f64,
    token_limit: Option<u64>,
    cost_limit_usd: Option<f64>,
    warn_pct: u32,
) -> (f64, String) {
    let t_pct = token_limit
        .filter(|&l| l > 0)
        .map(|l| (tokens as f64 / l as f64) * 100.0)
        .unwrap_or(0.0);
    let c_pct = cost_limit_usd
        .filter(|&l| l.is_finite() && l > 0.0)
        .map(|l| (cost_usd / l) * 100.0)
        .unwrap_or(0.0);
    let pct = t_pct.max(c_pct);
    let has_limit = token_limit.is_some_and(|l| l > 0)
        || cost_limit_usd.is_some_and(|l| l.is_finite() && l > 0.0);
    let level = if !has_limit {
        "ok"
    } else if pct >= 100.0 {
        "critical"
    } else if pct >= warn_pct.clamp(10, 95) as f64 {
        "warn"
    } else {
        "ok"
    };
    (pct, level.to_owned())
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

pub struct InstanceStoreCore {
    root: PathBuf,
    io_lock: Mutex<()>,
}

impl InstanceStoreCore {
    /// 实例档案存放在 runs_root 同级的 `<runs_root>-instances` 目录，绝不混入 R3a 保险库内部结构。
    pub fn open(runs_root: &Path) -> Result<Self, String> {
        let base_name = runs_root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("runs");
        let root = runs_root.with_file_name(format!("{base_name}-instances"));
        fs::create_dir_all(&root).map_err(|e| format!("创建实例根目录失败：{e}"))?;
        Ok(Self {
            root,
            io_lock: Mutex::new(()),
        })
    }

    fn instance_dir(&self, id: &str, valid_id: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
        if !valid_id(id) {
            return Err(format!("实例 ID `{id}` 不合法"));
        }
        Ok(self.root.join(id))
    }

    #[cfg(windows)]
    fn atomic_replace_file(from: &Path, to: &Path) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let src: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } == 0 {
            let os_err = std::io::Error::last_os_error();
            return Err(format!("原子替换落盘失败：{os_err}"));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    fn atomic_replace_file(from: &Path, to: &Path) -> Result<(), String> {
        fs::rename(from, to).map_err(|e| format!("原子落盘重命名失败：{e}"))
    }

    fn atomic_write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
        let parent = path.parent().ok_or("缺少父目录")?;
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!("序列化失败：{e}"))?;
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(
            ".{}.tmp-{}-{seq}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
            std::process::id()
        ));
        {
            let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败：{e}"))?;
            f.write_all(&bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
            f.sync_all().map_err(|e| format!("刷盘临时文件失败：{e}"))?;
        }
        if let Err(err) = Self::atomic_replace_file(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    fn load_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let raw = fs::read(dir.join("instance.json"))
            .map_err(|e| format!("读取实例 `{id}` 状态失败：{e}"))?;
        let rec: InstanceRecord =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例 `{id}` 状态失败：{e}"))?;
        if rec.schema != "relay.instance/1" || rec.id != id {
            return Err(format!("实例 `{id}` 档案校验不通过"));
        }
        Ok(rec)
    }

    fn read_memory_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("memory.json");
        if !path.is_file() {
            return Ok(InstanceMemory {
                schema: "relay.instance-memory/1".into(),
                instance_id: id.to_owned(),
                rounds: Vec::new(),
                facts: BTreeMap::new(),
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取实例记忆失败：{e}"))?;
        let mem: InstanceMemory =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例记忆失败：{e}"))?;
        if mem.instance_id != id {
            return Err("实例记忆归属 ID 不匹配".into());
        }
        Ok(mem)
    }

    fn append_log_unlocked(
        &self,
        id: &str,
        kind: &str,
        message: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let dir = self.instance_dir(id, valid_id)?;
        let entry = InstanceLogEntry {
            timestamp_epoch: now_epoch_secs(),
            kind: kind.to_owned(),
            message: message.to_owned(),
        };
        let line = serde_json::to_string(&entry).map_err(|e| e.to_string())?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("events.jsonl"))
            .map_err(|e| format!("写入实例日志失败：{e}"))?;
        writeln!(f, "{line}").map_err(|e| format!("追加实例日志失败：{e}"))?;
        Ok(())
    }

    pub fn create(
        &self,
        record: &InstanceRecord,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(&record.id, valid_id)?;
        if dir.exists() {
            return Err(format!("实例 `{}` 已存在", record.id));
        }
        fs::create_dir_all(&dir).map_err(|e| format!("创建实例目录失败：{e}"))?;
        Self::atomic_write_json(&dir.join("instance.json"), record)?;
        let memory = InstanceMemory {
            schema: "relay.instance-memory/1".into(),
            instance_id: record.id.clone(),
            rounds: Vec::new(),
            facts: BTreeMap::new(),
        };
        Self::atomic_write_json(&dir.join("memory.json"), &memory)?;
        self.append_log_unlocked(&record.id, "created", &format!("创建长期实例「{}」", record.name), valid_id)?;
        Ok(())
    }

    pub fn save(
        &self,
        record: &InstanceRecord,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(&record.id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{}` 目录不存在", record.id));
        }
        Self::atomic_write_json(&dir.join("instance.json"), record)
    }

    /// 在互斥锁内原子执行“读取最新实例状态 -> 局部合并修改 -> 原子写回”，避免并发暂停/热更新被旧快照覆盖。
    pub fn update<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceRecord, String>
    where
        F: FnOnce(&mut InstanceRecord),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let mut rec = self.load_unlocked(id, valid_id)?;
        mutate(&mut rec);
        Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
        Ok(rec)
    }

    pub fn load(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.load_unlocked(id, valid_id)
    }

    pub fn load_all(&self, valid_id: &dyn Fn(&str) -> bool) -> Result<Vec<InstanceRecord>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        let entries = fs::read_dir(&self.root).map_err(|e| format!("读取实例目录失败：{e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.path().is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !valid_id(&name) || !entry.path().join("instance.json").is_file() {
                continue;
            }
            if let Ok(rec) = self.load_unlocked(&name, valid_id) {
                out.push(rec);
            }
        }
        out.sort_by_key(|r| r.created_at_epoch);
        Ok(out)
    }

    /// 登记参数热更新草稿（全流程在互斥锁内完成，不干扰当前运行中的轮次，下一轮开始时自动生效）。
    pub fn stage_hot_update(
        &self,
        id: &str,
        new_inputs: Map<String, Value>,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut rec = self.load_unlocked(id, valid_id)?;
        rec.pending_inputs = Some(new_inputs);
        rec.updated_at_epoch = now_epoch_secs();
        rec.notice = Some("已保存参数热更新，将在下一轮执行时自动生效。".into());
        Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
        self.append_log_unlocked(id, "hot_update_staged", "已登记公开参数热更新（下一轮生效）", valid_id)?;
        Ok(rec)
    }

    /// 在新一轮启动瞬间在互斥锁内原子提交待生效热更新，返回本轮实际使用的 inputs 与是否发生了热更新。
    pub fn commit_inputs_for_round(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(InstanceRecord, Map<String, Value>, bool), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut rec = self.load_unlocked(id, valid_id)?;
        let hot_applied = if let Some(pending) = rec.pending_inputs.take() {
            rec.active_inputs = pending;
            rec.updated_at_epoch = now_epoch_secs();
            Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
            self.append_log_unlocked(id, "hot_update_applied", "待生效的参数热更新已在本轮自动生效", valid_id)?;
            true
        } else {
            false
        };
        let inputs = rec.active_inputs.clone();
        Ok((rec, inputs, hot_applied))
    }

    pub fn read_memory(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_memory_unlocked(id, valid_id)
    }

    pub fn append_memory_round(
        &self,
        id: &str,
        entry: MemoryRoundEntry,
        max_entries: usize,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut mem = self.read_memory_unlocked(id, valid_id)?;
        mem.schema = "relay.instance-memory/1".into();
        mem.instance_id = id.to_owned();
        mem.facts.insert("last_round_id".into(), Value::String(entry.round_id.clone()));
        mem.facts.insert("last_status".into(), Value::String(entry.status.clone()));
        mem.facts.insert("last_outputs".into(), entry.outputs_summary.clone());
        mem.rounds.push(entry);
        let cap = max_entries.max(1);
        if mem.rounds.len() > cap {
            let excess = mem.rounds.len() - cap;
            mem.rounds.drain(0..excess);
        }
        Self::atomic_write_json(&dir.join("memory.json"), &mem)?;
        Ok(mem)
    }

    pub fn append_log(
        &self,
        id: &str,
        kind: &str,
        message: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.append_log_unlocked(id, kind, message, valid_id)
    }

    pub fn read_recent_logs(
        &self,
        id: &str,
        limit: usize,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<InstanceLogEntry>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("events.jsonl");
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("读取实例日志失败：{e}"))?;
        let mut logs: Vec<InstanceLogEntry> = text
            .lines()
            .filter_map(|line| serde_json::from_str::<InstanceLogEntry>(line).ok())
            .collect();
        if logs.len() > limit {
            logs = logs.split_off(logs.len() - limit);
        }
        Ok(logs)
    }

    /// 返回专供可选外部 Agent CLI 驱动使用的物理空沙箱目录（与卡带目录及存证库彻底隔绝）。
    pub fn steward_sandbox_dir(&self) -> PathBuf {
        let dir = self.root.join("_steward_sandbox");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn read_steward_state_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceStewardDiskState, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("steward_state.json");
        if !path.is_file() {
            return Ok(InstanceStewardDiskState {
                schema: "relay.instance-steward-state/1".into(),
                instance_id: id.to_owned(),
                messages: Vec::new(),
                pending_proposals: Vec::new(),
                latest_briefing: None,
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取实例管家状态失败：{e}"))?;
        let mut st: InstanceStewardDiskState =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例管家状态失败：{e}"))?;
        if !st.instance_id.is_empty() && st.instance_id != id {
            return Err("实例管家状态归属 ID 不匹配".into());
        }
        st.schema = "relay.instance-steward-state/1".into();
        st.instance_id = id.to_owned();
        Ok(st)
    }

    pub fn read_steward_state(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceStewardDiskState, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_steward_state_unlocked(id, valid_id)
    }

    pub fn update_steward_state<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceStewardDiskState, String>
    where
        F: FnOnce(&mut InstanceStewardDiskState),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let mut st = self.read_steward_state_unlocked(id, valid_id)?;
        mutate(&mut st);
        st.schema = "relay.instance-steward-state/1".into();
        st.instance_id = id.to_owned();
        if st.messages.len() > 40 {
            let excess = st.messages.len() - 40;
            st.messages.drain(0..excess);
        }
        if st.pending_proposals.len() > 12 {
            let excess = st.pending_proposals.len() - 12;
            st.pending_proposals.drain(0..excess);
        }
        Self::atomic_write_json(&dir.join("steward_state.json"), &st)?;
        Ok(st)
    }

    fn read_fleet_steward_unlocked(&self) -> Result<FleetStewardDiskState, String> {
        let path = self.root.join("_fleet_steward.json");
        if !path.is_file() {
            return Ok(FleetStewardDiskState {
                schema: "relay.fleet-steward-state/1".into(),
                messages: Vec::new(),
                pending_proposals: Vec::new(),
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取总控调度 AI 状态失败：{e}"))?;
        let mut st: FleetStewardDiskState =
            serde_json::from_slice(&raw).map_err(|e| format!("解析总控调度 AI 状态失败：{e}"))?;
        st.schema = "relay.fleet-steward-state/1".into();
        Ok(st)
    }

    pub fn read_fleet_steward_state(&self) -> Result<FleetStewardDiskState, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_fleet_steward_unlocked()
    }

    pub fn update_fleet_steward_state<F>(&self, mutate: F) -> Result<FleetStewardDiskState, String>
    where
        F: FnOnce(&mut FleetStewardDiskState),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = self.read_fleet_steward_unlocked()?;
        mutate(&mut st);
        st.schema = "relay.fleet-steward-state/1".into();
        if st.messages.len() > 40 {
            let excess = st.messages.len() - 40;
            st.messages.drain(0..excess);
        }
        if st.pending_proposals.len() > 12 {
            let excess = st.pending_proposals.len() - 12;
            st.pending_proposals.drain(0..excess);
        }
        Self::atomic_write_json(&self.root.join("_fleet_steward.json"), &st)?;
        Ok(st)
    }

    pub fn read_steward_engine_raw(&self) -> Result<Option<Value>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.root.join("_steward_engine.json");
        if !path.is_file() {
            return Ok(None);
        }
        let raw = fs::read(&path).map_err(|e| format!("读取管家引擎配置失败：{e}"))?;
        let val: Value =
            serde_json::from_slice(&raw).map_err(|e| format!("解析管家引擎配置失败：{e}"))?;
        Ok(Some(val))
    }

    pub fn save_steward_engine_raw(&self, val: &Value) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        Self::atomic_write_json(&self.root.join("_steward_engine.json"), val)
    }

    pub fn update_memory_facts<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceMemory, String>
    where
        F: FnOnce(&mut BTreeMap<String, Value>),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let path = dir.join("memory.json");
        let mut mem = if path.is_file() {
            let raw = fs::read(&path).map_err(|e| format!("读取实例记忆失败：{e}"))?;
            serde_json::from_slice::<InstanceMemory>(&raw)
                .map_err(|e| format!("解析实例记忆失败：{e}"))?
        } else {
            InstanceMemory {
                schema: "relay.instance-memory/1".into(),
                instance_id: id.to_owned(),
                rounds: Vec::new(),
                facts: BTreeMap::new(),
            }
        };
        mutate(&mut mem.facts);
        mem.schema = "relay.instance-memory/1".into();
        mem.instance_id = id.to_owned();
        Self::atomic_write_json(&path, &mem)?;
        Ok(mem)
    }

    pub fn delete(&self, id: &str, valid_id: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 不存在"));
        }
        fs::remove_dir_all(&dir).map_err(|e| format!("删除实例目录失败：{e}"))
    }

    pub fn append_usage_entry(
        &self,
        entry: &UsageLedgerEntry,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let line = serde_json::to_string(entry).map_err(|e| format!("序列化资源账本失败：{e}"))?;
        let target = if entry.instance_id.is_empty() || entry.instance_id == "_fleet" {
            self.root.join("_fleet_usage.jsonl")
        } else {
            let dir = self.instance_dir(&entry.instance_id, valid_id)?;
            if !dir.is_dir() {
                return Err(format!("实例 `{}` 目录不存在", entry.instance_id));
            }
            dir.join("usage.jsonl")
        };
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&target)
            .map_err(|e| format!("写入资源账本失败：{e}"))?;
        writeln!(f, "{line}").map_err(|e| format!("追加资源账本失败：{e}"))?;
        Ok(())
    }

    fn read_fleet_budget_unlocked(&self) -> FleetBudgetConfig {
        let path = self.root.join("_fleet_budget.json");
        fs::read(&path)
            .ok()
            .and_then(|raw| serde_json::from_slice::<FleetBudgetConfig>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn read_fleet_budget(&self) -> FleetBudgetConfig {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_fleet_budget_unlocked()
    }

    pub fn save_fleet_budget(&self, cfg: &FleetBudgetConfig) -> Result<FleetBudgetConfig, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut clean = cfg.clone();
        clean.schema = default_fleet_budget_schema();
        clean.warn_pct = clean.warn_pct.clamp(10, 95);
        if clean.daily_token_limit == Some(0) {
            clean.daily_token_limit = None;
        }
        if clean
            .daily_cost_limit_usd
            .is_some_and(|v| !v.is_finite() || v <= 0.0)
        {
            clean.daily_cost_limit_usd = None;
        }
        Self::atomic_write_json(&self.root.join("_fleet_budget.json"), &clean)?;
        Ok(clean)
    }

    fn read_jsonl_entries(path: &Path, cutoff_epoch: u64, out: &mut Vec<UsageLedgerEntry>) {
        let Ok(raw) = fs::read_to_string(path) else { return };
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<UsageLedgerEntry>(t)
                && entry.timestamp_epoch >= cutoff_epoch
            {
                out.push(entry);
            }
        }
    }

    /// 聚合今日 / 24h / 近 7 日资源燃料消耗视图（按实例、按供应商、按模型 + 三档阈值告警级别）。
    pub fn compute_usage_rollup(
        &self,
        now_epoch: u64,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> UsageRollup {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let fleet_budget = self.read_fleet_budget_unlocked();
        let cutoff_7d = now_epoch.saturating_sub(7 * 86_400);
        let cutoff_24h = now_epoch.saturating_sub(86_400);
        // 以自然日（按 UTC+8 偏移对齐中国区运营口径，单日 86400s）切分“今日”
        let tz_shift: u64 = 8 * 3600;
        let today_start = ((now_epoch.saturating_add(tz_shift)) / 86_400)
            .saturating_mul(86_400)
            .saturating_sub(tz_shift);

        let mut all_entries: Vec<UsageLedgerEntry> = Vec::new();
        Self::read_jsonl_entries(&self.root.join("_fleet_usage.jsonl"), cutoff_7d, &mut all_entries);

        let mut instances_meta: BTreeMap<String, InstanceRecord> = BTreeMap::new();
        if let Ok(rd) = fs::read_dir(&self.root) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_dir() {
                    continue;
                }
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
                if name.starts_with('_') || !valid_id(name) {
                    continue;
                }
                if let Ok(rec) = self.load_unlocked(name, valid_id) {
                    instances_meta.insert(rec.id.clone(), rec);
                }
                Self::read_jsonl_entries(&p.join("usage.jsonl"), cutoff_7d, &mut all_entries);
            }
        }

        all_entries.sort_by_key(|e| e.timestamp_epoch);

        let mut today = UsageWindowStats::default();
        let mut last_24h = UsageWindowStats::default();
        let mut last_7d = UsageWindowStats::default();
        let mut inst_today: BTreeMap<String, (u64, f64, u64)> = BTreeMap::new();
        let mut inst_7d: BTreeMap<String, (u64, f64)> = BTreeMap::new();
        let mut prov_map: BTreeMap<String, (u64, f64, u64, f64, u64)> = BTreeMap::new();
        let mut model_map: BTreeMap<String, (u64, f64, u64, f64, u64)> = BTreeMap::new();

        for e in &all_entries {
            last_7d.add_entry(e);
            let is_24h = e.timestamp_epoch >= cutoff_24h;
            let is_today = e.timestamp_epoch >= today_start;
            if is_24h {
                last_24h.add_entry(e);
            }
            if is_today {
                today.add_entry(e);
            }

            if !e.instance_id.is_empty() && e.instance_id != "_fleet" {
                let e7 = inst_7d.entry(e.instance_id.clone()).or_insert((0, 0.0));
                e7.0 = e7.0.saturating_add(e.total_tokens);
                e7.1 += e.est_cost_usd;
                if is_today {
                    let et = inst_today.entry(e.instance_id.clone()).or_insert((0, 0.0, 0));
                    et.0 = et.0.saturating_add(e.total_tokens);
                    et.1 += e.est_cost_usd;
                    if e.source == "round" {
                        et.2 = et.2.saturating_add(1);
                    }
                }
            }

            let prov = e.provider.as_deref().unwrap_or("未标注供应商").to_owned();
            let pm = prov_map.entry(prov).or_insert((0, 0.0, 0, 0.0, 0));
            pm.2 = pm.2.saturating_add(e.total_tokens);
            pm.3 += e.est_cost_usd;
            pm.4 = pm.4.saturating_add(e.calls.max(1) as u64);
            if is_today {
                pm.0 = pm.0.saturating_add(e.total_tokens);
                pm.1 += e.est_cost_usd;
            }

            let model = e.model.as_deref().unwrap_or("未标注模型").to_owned();
            let mm = model_map.entry(model).or_insert((0, 0.0, 0, 0.0, 0));
            mm.2 = mm.2.saturating_add(e.total_tokens);
            mm.3 += e.est_cost_usd;
            mm.4 = mm.4.saturating_add(e.calls.max(1) as u64);
            if is_today {
                mm.0 = mm.0.saturating_add(e.total_tokens);
                mm.1 += e.est_cost_usd;
            }
        }

        let mut by_instance: Vec<InstanceUsageView> = instances_meta
            .values()
            .map(|inst| {
                let (t_tok, t_cost, t_rnd) = inst_today.get(&inst.id).copied().unwrap_or((0, 0.0, 0));
                let (w_tok, w_cost) = inst_7d.get(&inst.id).copied().unwrap_or((0, 0.0));
                let (pct_used, alert_level) = compute_budget_pct_and_level(
                    t_tok,
                    t_cost,
                    inst.watchdog.daily_token_limit,
                    inst.watchdog.daily_cost_limit_usd,
                    inst.watchdog.budget_warn_pct,
                );
                InstanceUsageView {
                    instance_id: inst.id.clone(),
                    instance_name: inst.name.clone(),
                    card_id: inst.card_id.clone(),
                    today_tokens: t_tok,
                    today_cost_usd: t_cost,
                    today_rounds: t_rnd,
                    last_7d_tokens: w_tok,
                    last_7d_cost_usd: w_cost,
                    daily_token_limit: inst.watchdog.daily_token_limit,
                    daily_cost_limit_usd: inst.watchdog.daily_cost_limit_usd,
                    warn_pct: inst.watchdog.budget_warn_pct,
                    round_token_spike_limit: inst.watchdog.round_token_spike_limit,
                    budget_pause_on_limit: inst.watchdog.budget_pause_on_limit,
                    pct_used,
                    alert_level,
                }
            })
            .collect();
        by_instance.sort_by(|a, b| b.today_tokens.cmp(&a.today_tokens).then_with(|| a.instance_id.cmp(&b.instance_id)));

        let mut by_provider: Vec<ProviderUsageView> = prov_map
            .into_iter()
            .map(|(name, (t_tok, t_cost, w_tok, w_cost, calls_7d))| ProviderUsageView {
                name,
                today_tokens: t_tok,
                today_cost_usd: t_cost,
                last_7d_tokens: w_tok,
                last_7d_cost_usd: w_cost,
                calls_7d,
            })
            .collect();
        by_provider.sort_by(|a, b| b.last_7d_tokens.cmp(&a.last_7d_tokens));

        let mut by_model: Vec<ProviderUsageView> = model_map
            .into_iter()
            .map(|(name, (t_tok, t_cost, w_tok, w_cost, calls_7d))| ProviderUsageView {
                name,
                today_tokens: t_tok,
                today_cost_usd: t_cost,
                last_7d_tokens: w_tok,
                last_7d_cost_usd: w_cost,
                calls_7d,
            })
            .collect();
        by_model.sort_by(|a, b| b.last_7d_tokens.cmp(&a.last_7d_tokens));

        let (fleet_pct_used, fleet_alert_level) = compute_budget_pct_and_level(
            today.total_tokens,
            today.est_cost_usd,
            fleet_budget.daily_token_limit,
            fleet_budget.daily_cost_limit_usd,
            fleet_budget.warn_pct,
        );

        let recent_entries: Vec<UsageLedgerEntry> = all_entries.into_iter().rev().take(30).collect();

        UsageRollup {
            as_of_epoch: now_epoch,
            today,
            last_24h,
            last_7d,
            fleet_budget,
            fleet_pct_used,
            fleet_alert_level,
            by_instance,
            by_provider,
            by_model,
            recent_entries,
        }
    }
}
