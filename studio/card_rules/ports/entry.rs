//! C1 卡带规则校验 · 连接入口：汇总严格 JSON 解析、安全路径校验与轨迹记录。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    safe_fs,
    strict_json::{self, MAX_CARD_BYTES},
    telemetry::TraceCollector,
};
use cap_std::{ambient_authority, fs::Dir};
use serde_json::{Value, json};
use std::{fs::File, io::{self, Read}, path::Path};

pub use actual::{CardError, Reference, ValidatedCard, ValueType, decode_reference, value_matches};

const CODE_PATH: &str = "studio/card_rules/code/impl.rs";

pub fn validate_card_bytes(raw: &[u8], trace: Option<&TraceCollector>) -> Result<ValidatedCard, CardError> {
    if let Some(t) = trace {
        t.enter("C1", CODE_PATH, json!({"bytes": raw.len()}));
    }
    let outcome = (|| {
        let root = strict_json::parse_card_json(raw).map_err(|e| {
            let code = if e.is_limit() { "card.limit" } else { "card.json" };
            CardError::new(code, "$", e.detail)
        })?;
        let digest = strict_json::canonical_digest(&root)
            .map_err(|e| CardError::new("card.json", "$", e.detail))?;
        actual::validate_card_value(root, digest, &safe_fs::is_valid_identifier)
    })();
    if let Some(t) = trace {
        match &outcome {
            Ok(v) => t.exit("C1", CODE_PATH, json!({"digest": v.digest, "plan": v.plan})),
            Err(e) => t.fail("C1", CODE_PATH, "C1", e.code, &e.internal_reason),
        }
    }
    outcome
}

pub fn validate_bytes(raw: &[u8]) -> Value {
    match validate_card_bytes(raw, None) {
        Ok(card) => card.validation_json(),
        Err(err) => err.public_response(),
    }
}

pub fn validate_file(path: &Path) -> Value {
    validate_file_traced(path, None)
}

pub fn validate_file_traced(path: &Path, trace: Option<&TraceCollector>) -> Value {
    let read_res: Result<Vec<u8>, CardError> = (|| {
        let file = File::open(path).map_err(|e| CardError::new("card.io", "$", format!("打开卡带失败：{e}")))?;
        let mut raw = Vec::new();
        file.take((MAX_CARD_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|e| CardError::new("card.io", "$", format!("读取卡带失败：{e}")))?;
        Ok(raw)
    })();
    match read_res {
        Ok(raw) => match validate_card_bytes(&raw, trace) {
            Ok(card) => card.validation_json(),
            Err(err) => err.public_response(),
        },
        Err(err) => {
            if let Some(t) = trace {
                t.enter("C1", CODE_PATH, json!({"action": "validate_file"}));
                t.fail("C1", CODE_PATH, "C1", err.code, &err.internal_reason);
            }
            err.public_response()
        }
    }
}

/// 只读卡带目录能力（生命周期内仅通过 cap-std Dir 句柄访问）。
pub struct CardStore {
    root: Dir,
}

impl CardStore {
    pub fn open(root: &Path) -> io::Result<Self> {
        Dir::open_ambient_dir(root, ambient_authority()).map(|root| Self { root })
    }

    pub fn inspect(&self, path: &str, include_card: bool) -> Value {
        self.inspect_traced(path, include_card, None)
    }

    pub fn inspect_traced(&self, path: &str, include_card: bool, trace: Option<&TraceCollector>) -> Value {
        if !safe_fs::is_safe_relative_path(path, true, false, None) {
            let err = CardError::new("card.io", "$", format!("卡带相对路径 `{path}` 不合法"));
            if let Some(t) = trace {
                t.enter("C1", CODE_PATH, json!({"path": path}));
                t.fail("C1", CODE_PATH, "C1", err.code, &err.internal_reason);
            }
            return err.public_response();
        }
        let raw = match actual::read_card_bytes_in_dir(&self.root, path, MAX_CARD_BYTES) {
            Ok(raw) => raw,
            Err(e) => {
                let err = CardError::new("card.io", "$", format!("读取目录内卡带失败：{e}"));
                if let Some(t) = trace {
                    t.enter("C1", CODE_PATH, json!({"path": path}));
                    t.fail("C1", CODE_PATH, "C1", err.code, &err.internal_reason);
                }
                return err.public_response();
            }
        };
        match validate_card_bytes(&raw, trace) {
            Ok(validated) => {
                let validation = validated.validation_json();
                if include_card {
                    json!({"card": validated.raw_value, "validation": validation})
                } else {
                    validation
                }
            }
            Err(err) => err.public_response(),
        }
    }
}
