//! C2 目录卡带管理 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

use crate::{pkg_inspect, pkg_prepare, telemetry::TraceCollector};
use serde_json::{Value, json};
use std::path::Path;

const CODE_PATH: &str = "studio/package_hub/code/impl.rs";

pub fn package_inspect(root: &Path) -> Value {
    package_inspect_traced(root, None)
}

pub fn package_inspect_traced(root: &Path, trace: Option<&TraceCollector>) -> Value {
    if let Some(t) = trace {
        t.enter("C2", CODE_PATH, json!({"action": "inspect"}));
    }
    let res = actual::dispatch_inspect(root, |p| pkg_inspect::package_inspect_traced(p, trace));
    if let Some(t) = trace {
        if res["ok"] == true {
            t.exit("C2", CODE_PATH, json!({"ok": true, "digest": res["digest"]}));
        } else {
            let code = res["error"]["code"].as_str().unwrap_or("package.io");
            t.fail("C2", CODE_PATH, "C2a", code, res["error"]["message"].as_str().unwrap_or(""));
        }
    }
    res
}

pub fn package_prepare(source: &Path, digest: &str, local: &Path, out: &Path) -> Value {
    package_prepare_traced(source, digest, local, out, None)
}

pub fn package_prepare_traced(
    source: &Path,
    digest: &str,
    local: &Path,
    out: &Path,
    trace: Option<&TraceCollector>,
) -> Value {
    if let Some(t) = trace {
        t.enter("C2", CODE_PATH, json!({"action": "prepare"}));
    }
    let res = actual::dispatch_prepare(source, digest, local, out, |s, d, l, o| {
        pkg_prepare::package_prepare_traced(s, d, l, o, trace)
    });
    if let Some(t) = trace {
        if res["ok"] == true {
            t.exit("C2", CODE_PATH, json!({"ok": true, "digest": res["digest"]}));
        } else {
            let code = res["error"]["code"].as_str().unwrap_or("package.io");
            t.fail("C2", CODE_PATH, "C2b", code, res["error"]["message"].as_str().unwrap_or(""));
        }
    }
    res
}
