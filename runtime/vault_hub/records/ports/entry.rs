//! R3a 运行记录库 · 连接入口：组合严格 JSON、安全文件原语、卡带校验、文件产物库与轨迹记录。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    artifacts_vault, card_rules, safe_fs, strict_json,
    telemetry::TraceCollector,
};
use cap_std::fs::Dir;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub use actual::{CommitFence, MAX_RECORD_BYTES, MAX_SLOTS, PublishFailure};

const CODE_PATH: &str = "runtime/vault_hub/records/code/impl.rs";

pub struct RecordStore {
    core: actual::RecordStoreCore,
}

fn check_value_bounds(value: &Value) -> Result<usize, String> {
    fn walk(v: &Value, depth: usize) -> Result<(), String> {
        match v {
            Value::Number(n) => {
                let f = n.as_f64().ok_or("非法数值")?;
                if !f.is_finite() || f.abs() > strict_json::MAX_SAFE_NUMBER_F64 {
                    return Err("数值超出安全上限".into());
                }
            }
            Value::Array(a) => {
                if depth >= 32 {
                    return Err("数组嵌套超限".into());
                }
                for item in a {
                    walk(item, depth + 1)?;
                }
            }
            Value::Object(m) => {
                if depth >= 32 {
                    return Err("对象嵌套超限".into());
                }
                for item in m.values() {
                    walk(item, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(value, 0)?;
    let len = serde_json::to_vec(value).map_err(|e| e.to_string())?.len();
    if len > strict_json::MAX_CARD_BYTES {
        return Err("单值序列化超过 256 KiB".into());
    }
    Ok(len)
}

macro_rules! with_deps {
    ($deps:ident, $body:expr) => {{
        let parse_record = |raw: &[u8]| strict_json::parse_strict(raw, MAX_RECORD_BYTES, 40).map_err(|e| e.detail);
        let canonical = |v: &Value| strict_json::canonical_digest(v).map_err(|e| e.detail);
        let check_exact = |v: &Value, req: &[&str], opt: &[&str]| strict_json::check_exact_fields(v, req, opt).map(|_| ());
        let $deps = actual::RecordDeps {
            parse_record_json: &parse_record,
            canonical_digest: &canonical,
            sha256_hex: &strict_json::sha256_hex,
            is_hex: &strict_json::is_sha256_hex,
            is_digest: &strict_json::is_sha256_digest,
            check_exact: &check_exact,
            valid_id: &safe_fs::is_valid_request_id,
            validate_card_bytes: &card_rules::validate_bytes,
            value_matches: &card_rules::value_matches,
            check_value_bounds: &check_value_bounds,
            verify_artifacts: &artifacts_vault::verify,
            dir_names: &safe_fs::dir_entry_names,
            ordinary: &safe_fs::is_ordinary_entry,
            exists: &safe_fs::entry_exists,
            write_new_synced: &safe_fs::write_new_synced_in_dir,
            sync_dir: &safe_fs::sync_dir,
        };
        $body
    }};
}

impl RecordStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        with_deps!(deps, actual::RecordStoreCore::open(path, &deps).map(|core| Self { core }))
    }

    pub fn open_rolling(path: &Path, max_slots: usize) -> Result<Self, String> {
        with_deps!(
            deps,
            actual::RecordStoreCore::open_rolling(path, max_slots, &deps).map(|core| Self { core })
        )
    }

    pub fn reports(&self) -> BTreeMap<String, Value> {
        self.core.reports()
    }

    pub fn ordered_ids(&self) -> Vec<String> {
        self.core.ordered_ids()
    }

    pub fn run_dir(&self, id: &str) -> Result<Arc<Dir>, String> {
        with_deps!(deps, self.core.run_dir(id, &deps))
    }

    pub fn reserve(&self, card: &Value, report: &Value, trace: Option<&TraceCollector>) -> Result<(), String> {
        if let Some(t) = trace {
            t.enter("R3a", CODE_PATH, json!({"action": "reserve", "request_id": report["request_id"]}));
        }
        let res = with_deps!(deps, self.core.reserve(card, report, &deps));
        if let Some(t) = trace {
            match &res {
                Ok(()) => t.exit("R3a", CODE_PATH, json!({"reserved": true})),
                Err(e) => t.fail("R3a", CODE_PATH, "R3a", "run.storage", e),
            }
        }
        res
    }

    pub fn replay(&self, id: &str) -> Result<Value, String> {
        with_deps!(deps, self.core.replay(id, &deps))
    }

    pub fn read(&self, id: &str, live: Option<Value>) -> Value {
        with_deps!(deps, self.core.read(id, live, &deps))
    }

    pub fn publish(
        &self,
        card: &Value,
        report: &mut Value,
        cancel: &CommitFence,
        trace: Option<&TraceCollector>,
    ) -> Result<(), PublishFailure> {
        if let Some(t) = trace {
            t.enter("R3a", CODE_PATH, json!({"action": "publish", "request_id": report["request_id"], "status": report["status"]}));
        }
        let res = with_deps!(deps, self.core.publish(card, report, cancel, &deps));
        if let Some(t) = trace {
            match &res {
                Ok(()) => t.exit("R3a", CODE_PATH, json!({"published": true, "record_path": report["record_path"]})),
                Err(PublishFailure::CancelledBeforeCommit) => {
                    t.exit("R3a", CODE_PATH, json!({"published": false, "reason": "cancelled_before_commit"}));
                }
                Err(PublishFailure::Storage(msg)) => {
                    t.fail("R3a", CODE_PATH, "R3a", "run.storage", msg);
                }
            }
        }
        res
    }

    pub fn rollback(&self, id: &str, dir: &Dir) -> Result<(), String> {
        self.core.rollback(id, dir)
    }
}
