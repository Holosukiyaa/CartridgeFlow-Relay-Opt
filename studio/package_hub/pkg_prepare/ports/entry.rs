//! C2b 本机准备 · 连接入口：组合整包快照、本机授权校验、系统原子发布与轨迹记录。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    pkg_inspect::{self, PackageError},
    safe_fs, strict_json,
    telemetry::TraceCollector,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const CODE_PATH: &str = "studio/package_hub/pkg_prepare/code/impl.rs";

fn resolve_relay_exe() -> PathBuf {
    let cur = std::env::current_exe().ok();
    if let Some(ref p) = cur {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem.eq_ignore_ascii_case("cartridgeflow-relay") {
            return p.clone();
        }
    }
    let bin_name = if cfg!(windows) { "cartridgeflow-relay.exe" } else { "cartridgeflow-relay" };
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for ancestor in manifest_dir.ancestors().skip(1).take(2) {
        let cand = ancestor.join("cf-relay-bin").join(bin_name);
        if cand.is_file() {
            return cand;
        }
    }
    let fixed = manifest_dir.join("bin").join(bin_name);
    if fixed.is_file() {
        return fixed;
    }
    cur.unwrap_or_else(|| PathBuf::from(bin_name))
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
        t.enter("C2b", CODE_PATH, json!({"expected_digest": digest}));
    }
    let outcome: Result<Value, PackageError> = (|| {
        let snapshot = pkg_inspect::load_snapshot(source, trace)?;
        let local_json = pkg_inspect::read_bounded_json(local)?;
        let input = actual::PrepareInput {
            source_root: &snapshot.root,
            manifest: &snapshot.manifest,
            card: &snapshot.card,
            card_digest: &snapshot.card_digest,
            package_digest: &snapshot.digest,
            files: &snapshot.files,
        };
        let verify_bindings = |b: &Path, c: &Path, r: &Path| {
            Bindings::load_with_artifacts(b, c, r).map(|_| ())
        };
        let relay_exe = resolve_relay_exe();
        let deps = actual::PrepareDeps {
            is_ident: &safe_fs::is_valid_identifier,
            path_is_within: &safe_fs::path_is_within,
            write_new_synced: &safe_fs::write_new_synced_path,
            atomic_publish_dir: &safe_fs::atomic_publish_dir_no_replace,
            verify_bindings: &verify_bindings,
            relay_exe: &relay_exe,
            max_json_bytes: strict_json::MAX_CARD_BYTES,
        };
        actual::prepare_core(&input, digest, &local_json, out, &deps)
            .map_err(|e| PackageError::new(e.code, e.internal_reason))
    })();
    match &outcome {
        Ok(v) => {
            if let Some(t) = trace {
                t.exit("C2b", CODE_PATH, json!({"ok": true, "digest": v["digest"]}));
            }
        }
        Err(e) => crate::telemetry::record_failure(trace, "C2b", CODE_PATH, "C2b", e.code, &e.internal_reason),
    }
    outcome.unwrap_or_else(|e| e.public_response())
}
