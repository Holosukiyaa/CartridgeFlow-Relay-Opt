//! R4b 实例与独立记忆 · 资源燃料消耗统计、机队预算配置与账本聚合视图。

use super::{
    InstanceRecord, InstanceStoreCore,
    types::{default_budget_pause_on_limit, default_budget_warn_pct},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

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

const MAX_USAGE_LOG_BYTES: u64 = 2 * 1024 * 1024;
const KEEP_USAGE_MAX_LINES: usize = 5_000;
const KEEP_USAGE_DAYS_SECS: u64 = 90 * 86_400;

impl InstanceStoreCore {
    fn rotate_usage_log_if_needed(path: &Path, now_epoch: u64) {
        if !fs::metadata(path).is_ok_and(|m| m.len() > MAX_USAGE_LOG_BYTES) {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        let cutoff = now_epoch.saturating_sub(KEEP_USAGE_DAYS_SECS);
        let mut kept: Vec<&str> = raw
            .lines()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .filter(|t| {
                serde_json::from_str::<UsageLedgerEntry>(t)
                    .is_ok_and(|e| e.timestamp_epoch >= cutoff)
            })
            .collect();
        if kept.len() > KEEP_USAGE_MAX_LINES {
            kept = kept.split_off(kept.len() - KEEP_USAGE_MAX_LINES);
        }
        let mut rotated = kept.join("\n");
        if !rotated.is_empty() {
            rotated.push('\n');
        }
        let _ = Self::atomic_write_bytes(path, rotated.as_bytes());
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
        {
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&target)
                .map_err(|e| format!("写入资源账本失败：{e}"))?;
            writeln!(f, "{line}").map_err(|e| format!("追加资源账本失败：{e}"))?;
        }
        Self::rotate_usage_log_if_needed(&target, entry.timestamp_epoch);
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
