//! R4b 实例与独立记忆 · 连接入口：组合安全 ID 校验(B4)与轨迹录制(B5)，保障同卡带多实例记忆完全隔离。

#[path = "../code/impl.rs"]
mod actual;

use crate::{safe_fs, telemetry::TraceCollector};
use serde_json::{Map, Value, json};
use std::path::Path;

pub use actual::{
    FleetBudgetConfig, FleetStewardDiskState, InstanceLogEntry, InstanceMemory, InstanceRecord,
    InstanceStatus, InstanceStewardDiskState, InstanceUsageView, MemoryRoundEntry,
    PolicyOverrideSnap, ProviderUsageView, RoundUsageSummary, TriggerKind, TriggerSpec,
    UsageLedgerEntry, UsageRollup, UsageWindowStats, WatchdogConfig, collect_usage_from_outputs,
    compute_budget_pct_and_level, now_epoch_secs,
};

const CODE_PATH: &str = "runtime/desktop_host/instance_store/code/impl.rs";

/// R4b 直接以实例 ID 拼接目录名（不做 SHA-256 哈希），因此必须严禁 `.`/`..`/尾点空格及 Windows 保留设备名。
fn is_safe_instance_id(id: &str) -> bool {
    safe_fs::is_valid_request_id(id)
        && !matches!(id, "." | "..")
        && !id.ends_with(['.', ' '])
        && !safe_fs::is_windows_device_name(id)
}

pub struct InstanceStore {
    core: actual::InstanceStoreCore,
}

impl InstanceStore {
    pub fn open(runs_root: &Path) -> Result<Self, String> {
        Ok(Self {
            core: actual::InstanceStoreCore::open(runs_root)?,
        })
    }

    pub fn create(&self, record: &InstanceRecord, trace: Option<&TraceCollector>) -> Result<(), String> {
        if let Some(t) = trace {
            t.enter("R4b", CODE_PATH, json!({"action": "create", "instance_id": record.id}));
        }
        let res = self.core.create(record, &is_safe_instance_id);
        if let Some(t) = trace {
            match &res {
                Ok(()) => t.exit("R4b", CODE_PATH, json!({"created": record.id})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.storage", e),
            }
        }
        res
    }

    pub fn save(&self, record: &InstanceRecord) -> Result<(), String> {
        self.core.save(record, &is_safe_instance_id)
    }

    pub fn update<F>(&self, id: &str, mutate: F) -> Result<InstanceRecord, String>
    where
        F: FnOnce(&mut InstanceRecord),
    {
        self.core.update(id, &is_safe_instance_id, mutate)
    }

    pub fn load(&self, id: &str) -> Result<InstanceRecord, String> {
        self.core.load(id, &is_safe_instance_id)
    }

    pub fn load_all(&self) -> Result<Vec<InstanceRecord>, String> {
        self.core.load_all(&is_safe_instance_id)
    }

    pub fn stage_hot_update(
        &self,
        id: &str,
        new_inputs: Map<String, Value>,
        trace: Option<&TraceCollector>,
    ) -> Result<InstanceRecord, String> {
        if let Some(t) = trace {
            t.enter("R4b", CODE_PATH, json!({"action": "hot_update_stage", "instance_id": id}));
        }
        let res = self.core.stage_hot_update(id, new_inputs, &is_safe_instance_id);
        if let Some(t) = trace {
            match &res {
                Ok(_) => t.exit("R4b", CODE_PATH, json!({"staged_for_next_round": true})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.storage", e),
            }
        }
        res
    }

    pub fn commit_inputs_for_round(
        &self,
        id: &str,
        trace: Option<&TraceCollector>,
    ) -> Result<(InstanceRecord, Map<String, Value>, bool), String> {
        if let Some(t) = trace {
            t.enter("R4b", CODE_PATH, json!({"action": "commit_round_inputs", "instance_id": id}));
        }
        let res = self.core.commit_inputs_for_round(id, &is_safe_instance_id);
        if let Some(t) = trace {
            match &res {
                Ok((_, _, applied)) => t.exit("R4b", CODE_PATH, json!({"hot_update_applied": applied})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.storage", e),
            }
        }
        res
    }

    pub fn read_memory(&self, id: &str) -> Result<InstanceMemory, String> {
        self.core.read_memory(id, &is_safe_instance_id)
    }

    pub fn append_memory_round(
        &self,
        id: &str,
        entry: MemoryRoundEntry,
        max_entries: usize,
        trace: Option<&TraceCollector>,
    ) -> Result<InstanceMemory, String> {
        if let Some(t) = trace {
            t.enter("R4b", CODE_PATH, json!({"action": "append_memory", "instance_id": id, "round_id": entry.round_id}));
        }
        let res = self
            .core
            .append_memory_round(id, entry, max_entries, &is_safe_instance_id);
        if let Some(t) = trace {
            match &res {
                Ok(m) => t.exit("R4b", CODE_PATH, json!({"memory_rounds": m.rounds.len()})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.memory", e),
            }
        }
        res
    }

    pub fn append_log(&self, id: &str, kind: &str, message: &str) -> Result<(), String> {
        self.core.append_log(id, kind, message, &is_safe_instance_id)
    }

    pub fn read_recent_logs(&self, id: &str, limit: usize) -> Result<Vec<InstanceLogEntry>, String> {
        self.core.read_recent_logs(id, limit, &is_safe_instance_id)
    }

    pub fn steward_sandbox_dir(&self) -> std::path::PathBuf {
        self.core.steward_sandbox_dir()
    }

    pub fn read_steward_state(&self, id: &str) -> Result<InstanceStewardDiskState, String> {
        self.core.read_steward_state(id, &is_safe_instance_id)
    }

    pub fn update_steward_state<F>(&self, id: &str, mutate: F) -> Result<InstanceStewardDiskState, String>
    where
        F: FnOnce(&mut InstanceStewardDiskState),
    {
        self.core
            .update_steward_state(id, &is_safe_instance_id, mutate)
    }

    pub fn read_fleet_steward_state(&self) -> Result<FleetStewardDiskState, String> {
        self.core.read_fleet_steward_state()
    }

    pub fn update_fleet_steward_state<F>(&self, mutate: F) -> Result<FleetStewardDiskState, String>
    where
        F: FnOnce(&mut FleetStewardDiskState),
    {
        self.core.update_fleet_steward_state(mutate)
    }

    pub fn read_steward_engine_raw(&self) -> Result<Option<Value>, String> {
        self.core.read_steward_engine_raw()
    }

    pub fn save_steward_engine_raw(&self, val: &Value) -> Result<(), String> {
        self.core.save_steward_engine_raw(val)
    }

    pub fn update_memory_facts<F>(&self, id: &str, mutate: F) -> Result<InstanceMemory, String>
    where
        F: FnOnce(&mut std::collections::BTreeMap<String, Value>),
    {
        self.core.update_memory_facts(id, &is_safe_instance_id, mutate)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        self.core.delete(id, &is_safe_instance_id)
    }

    pub fn append_usage_entry(&self, entry: &UsageLedgerEntry) -> Result<(), String> {
        self.core.append_usage_entry(entry, &is_safe_instance_id)
    }

    pub fn read_fleet_budget(&self) -> FleetBudgetConfig {
        self.core.read_fleet_budget()
    }

    pub fn save_fleet_budget(&self, cfg: &FleetBudgetConfig) -> Result<FleetBudgetConfig, String> {
        self.core.save_fleet_budget(cfg)
    }

    pub fn compute_usage_rollup(&self, now_epoch: u64) -> UsageRollup {
        self.core.compute_usage_rollup(now_epoch, &is_safe_instance_id)
    }
}
