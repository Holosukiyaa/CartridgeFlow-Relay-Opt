//! C0 卡带与创作台 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

use crate::{card_rules, package_hub, telemetry::TraceCollector};
use serde_json::{Value, json};
use std::path::Path;

const CODE_PATH: &str = "studio/code/impl.rs";

pub fn validate_card_file(path: &Path, trace: Option<&TraceCollector>) -> Value {
    if let Some(t) = trace {
        t.enter("C0", CODE_PATH, json!({"action": "validate_card"}));
    }
    let res = actual::forward(|| card_rules::validate_file_traced(path, trace));
    if let Some(t) = trace {
        if res["valid"] == true {
            t.exit("C0", CODE_PATH, json!({"valid": true, "digest": res["digest"]}));
        } else {
            let code = res["error"]["code"].as_str().unwrap_or("card.io");
            t.fail("C0", CODE_PATH, "C1", code, res["error"]["message"].as_str().unwrap_or(""));
        }
    }
    res
}

pub fn inspect_package(root: &Path, trace: Option<&TraceCollector>) -> Value {
    if let Some(t) = trace {
        t.enter("C0", CODE_PATH, json!({"action": "package_inspect"}));
    }
    let res = actual::forward(|| package_hub::package_inspect_traced(root, trace));
    if let Some(t) = trace {
        if res["ok"] == true {
            t.exit("C0", CODE_PATH, json!({"ok": true}));
        } else {
            let code = res["error"]["code"].as_str().unwrap_or("package.io");
            t.fail("C0", CODE_PATH, "C2a", code, res["error"]["message"].as_str().unwrap_or(""));
        }
    }
    res
}

pub fn prepare_package(
    source: &Path,
    digest: &str,
    local: &Path,
    out: &Path,
    trace: Option<&TraceCollector>,
) -> Value {
    if let Some(t) = trace {
        t.enter("C0", CODE_PATH, json!({"action": "package_prepare"}));
    }
    let res = actual::forward(|| package_hub::package_prepare_traced(source, digest, local, out, trace));
    if let Some(t) = trace {
        if res["ok"] == true {
            t.exit("C0", CODE_PATH, json!({"ok": true}));
        } else {
            let code = res["error"]["code"].as_str().unwrap_or("package.io");
            t.fail("C0", CODE_PATH, "C2b", code, res["error"]["message"].as_str().unwrap_or(""));
        }
    }
    res
}
