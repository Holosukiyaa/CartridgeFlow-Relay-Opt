//! R1 本机授权与绑定 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

use crate::{safe_fs, strict_json, telemetry::TraceCollector};
use serde_json::json;
use std::path::Path;

pub use actual::{Bindings, Role};

const CODE_PATH: &str = "runtime/bindings/code/impl.rs";

impl Bindings {
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::load_traced(path, None, None)
    }

    pub fn load_with_artifacts(path: &Path, cards_root: &Path, runs_root: &Path) -> Result<Self, String> {
        Self::load_traced(path, Some((cards_root, runs_root)), None)
    }

    pub fn load_traced(
        path: &Path,
        roots: Option<(&Path, &Path)>,
        trace: Option<&TraceCollector>,
    ) -> Result<Self, String> {
        if let Some(t) = trace {
            t.enter("R1", CODE_PATH, json!({"with_artifacts": roots.is_some()}));
        }
        let outcome = (|| {
            let resolved_roots = match roots {
                Some((cards, runs)) => {
                    let c = safe_fs::canonical_existing_dir(cards)?;
                    let r = safe_fs::canonical_existing_dir(runs)?;
                    if safe_fs::paths_overlap(&c, &r) {
                        return Err("卡带目录与运行记录目录不能重叠".into());
                    }
                    Some((c, r))
                }
                None => None,
            };
            let parse_json = |raw: &[u8]| strict_json::parse_card_json(raw).map_err(|e| e.detail);
            let check_exact = |v: &serde_json::Value, req: &[&str], opt: &[&str]| {
                strict_json::check_exact_fields(v, req, opt).map(|_| ())
            };
            let deps = actual::BindingDeps {
                max_bytes: strict_json::MAX_CARD_BYTES,
                parse_json: &parse_json,
                check_exact: &check_exact,
                is_ident: &safe_fs::is_valid_identifier,
                canonical_dir: &safe_fs::canonical_existing_dir,
                paths_overlap: &safe_fs::paths_overlap,
            };
            let pair = resolved_roots.as_ref().map(|(c, r)| (c.as_path(), r.as_path()));
            actual::load_bindings_core(path, pair, &deps)
        })();
        if let Some(t) = trace {
            match &outcome {
                Ok(b) => t.exit("R1", CODE_PATH, json!({"roles": b.roles.len(), "timeout_ms": b.timeout.as_millis()})),
                Err(e) => t.fail("R1", CODE_PATH, "R1", "run.binding", e),
            }
        }
        outcome
    }
}
