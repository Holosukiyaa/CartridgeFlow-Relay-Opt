//! R4b 实例与独立记忆 · 连接入口：组合安全 ID 校验(B4)与轨迹录制(B5)，保障同卡带多实例记忆完全隔离。

#[path = "../code/impl.rs"]
mod actual;

use crate::{safe_fs, telemetry::TraceCollector};
use serde_json::{Map, Value, json};
use std::path::Path;

pub use actual::{
    InstanceLogEntry, InstanceMemory, InstanceRecord, InstanceStatus, MemoryRoundEntry,
    PolicyOverrideSnap, TriggerKind, TriggerSpec, now_epoch_secs,
};

const CODE_PATH: &str = "runtime/desktop_host/instance_store/code/impl.rs";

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
        let res = self.core.create(record, &safe_fs::is_valid_request_id);
        if let Some(t) = trace {
            match &res {
                Ok(()) => t.exit("R4b", CODE_PATH, json!({"created": record.id})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.storage", e),
            }
        }
        res
    }

    pub fn save(&self, record: &InstanceRecord) -> Result<(), String> {
        self.core.save(record, &safe_fs::is_valid_request_id)
    }

    pub fn update<F>(&self, id: &str, mutate: F) -> Result<InstanceRecord, String>
    where
        F: FnOnce(&mut InstanceRecord),
    {
        self.core.update(id, &safe_fs::is_valid_request_id, mutate)
    }

    pub fn load(&self, id: &str) -> Result<InstanceRecord, String> {
        self.core.load(id, &safe_fs::is_valid_request_id)
    }

    pub fn load_all(&self) -> Result<Vec<InstanceRecord>, String> {
        self.core.load_all(&safe_fs::is_valid_request_id)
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
        let res = self.core.stage_hot_update(id, new_inputs, &safe_fs::is_valid_request_id);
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
        let res = self.core.commit_inputs_for_round(id, &safe_fs::is_valid_request_id);
        if let Some(t) = trace {
            match &res {
                Ok((_, _, applied)) => t.exit("R4b", CODE_PATH, json!({"hot_update_applied": applied})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.storage", e),
            }
        }
        res
    }

    pub fn read_memory(&self, id: &str) -> Result<InstanceMemory, String> {
        self.core.read_memory(id, &safe_fs::is_valid_request_id)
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
            .append_memory_round(id, entry, max_entries, &safe_fs::is_valid_request_id);
        if let Some(t) = trace {
            match &res {
                Ok(m) => t.exit("R4b", CODE_PATH, json!({"memory_rounds": m.rounds.len()})),
                Err(e) => t.fail("R4b", CODE_PATH, "R4b", "instance.memory", e),
            }
        }
        res
    }

    pub fn append_log(&self, id: &str, kind: &str, message: &str) -> Result<(), String> {
        self.core.append_log(id, kind, message, &safe_fs::is_valid_request_id)
    }

    pub fn read_recent_logs(&self, id: &str, limit: usize) -> Result<Vec<InstanceLogEntry>, String> {
        self.core.read_recent_logs(id, limit, &safe_fs::is_valid_request_id)
    }
}
