//! R3b 文件产物库 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

use crate::{safe_fs, telemetry::TraceCollector};
use cap_std::fs::Dir;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

const CODE_PATH: &str = "runtime/vault_hub/artifacts/code/impl.rs";

fn make_deps<'a>(is_safe_path: &'a dyn Fn(&str) -> bool) -> actual::ArtifactDeps<'a> {
    actual::ArtifactDeps {
        is_ident: &safe_fs::is_valid_identifier,
        is_safe_path,
        open_checked: &safe_fs::open_regular_file_checked,
        sync_dir: &safe_fs::sync_dir,
    }
}

pub fn import(
    source: Option<&Dir>,
    destination: &Dir,
    step: &str,
    value: &Value,
    files: &mut Vec<Value>,
    cancel: &AtomicBool,
    trace: Option<&TraceCollector>,
) -> Result<(), (&'static str, String)> {
    let has_manifest = value.get("relay_artifacts").is_some();
    if has_manifest {
        if let Some(t) = trace {
            t.enter("R3b", CODE_PATH, json!({"step": step}));
        }
    }
    let safe_path = |p: &str| safe_fs::is_safe_relative_path(p, false, false, None);
    let deps = make_deps(&safe_path);
    let res = actual::import_artifacts_core(source, destination, step, value, files, cancel, &deps);
    if has_manifest {
        match &res {
            Ok(n) => {
                if let Some(t) = trace {
                    t.exit("R3b", CODE_PATH, json!({"imported": n}));
                }
            }
            Err((code, msg)) => crate::telemetry::record_failure(trace, "R3b", CODE_PATH, "R3b", code, msg),
        }
    }
    res.map(|_| ())
}

pub fn verify(destination: &Dir, files: &[Value]) -> Result<(), String> {
    let safe_path = |p: &str| safe_fs::is_safe_relative_path(p, false, false, None);
    let deps = make_deps(&safe_path);
    actual::verify_artifacts_core(destination, files, &deps)
}
