//! C3a 卡带编排与导出 · 连接入口：组合卡带规则校验(C1)、整包检查(C2a)、安全路径(B4)与轨迹(B5)，
//! 为作者开发台提供实时草稿校验与一键导出便携目录卡带包（带 C2a 闭环整包复验）。

#[path = "../code/impl.rs"]
mod actual;

use crate::{card_rules, pkg_inspect, safe_fs, telemetry::TraceCollector};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub use actual::{DraftPackageSpec, DraftViewInput, DraftViewOutput};

const CODE_PATH: &str = "studio/author_desk/author_studio/code/impl.rs";
static EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);

/// 实时校验作者在可视化编排器中编辑的卡带草稿（复用 C1 校验规则与 C2a 公开视图边界规则）。
pub fn validate_draft(spec: &DraftPackageSpec, trace: Option<&TraceCollector>) -> Value {
    if let Some(t) = trace {
        t.enter(
            "C3a",
            CODE_PATH,
            json!({"action": "validate_draft", "card_id": spec.card["id"]}),
        );
    }
    let card_bytes = match serde_json::to_vec_pretty(&spec.card) {
        Ok(b) => b,
        Err(e) => {
            if let Some(t) = trace {
                t.fail("C3a", CODE_PATH, "C3a", "draft.serialize", &e.to_string());
            }
            return json!({"valid": false, "error": {"code": "draft.serialize", "message": e.to_string()}});
        }
    };
    let card_val = match card_rules::validate_card_bytes(&card_bytes, trace) {
        Ok(card) => card.validation_json(),
        Err(err) => err.public_response(),
    };
    if card_val["valid"] != true {
        if let Some(t) = trace {
            t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "C1"}));
        }
        return json!({
            "valid": false,
            "stage": "card_rules",
            "card_validation": card_val,
            "error": card_val["error"],
        });
    }

    let view = match actual::build_view_object(&spec.card, &spec.view_inputs, &spec.view_outputs) {
        Ok(v) => v,
        Err(msg) => {
            if let Some(t) = trace {
                t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "view"}));
            }
            return json!({
                "valid": false,
                "stage": "view",
                "error": {"code": "view.invalid", "message": msg},
            });
        }
    };

    if let Err(err) = pkg_inspect::validate_desktop_view(&view, &spec.card) {
        if let Some(t) = trace {
            t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "view_contract"}));
        }
        return json!({
            "valid": false,
            "stage": "view",
            "error": {"code": err.code, "message": err.internal_reason},
        });
    }

    if let Some(t) = trace {
        t.exit(
            "C3a",
            CODE_PATH,
            json!({"valid": true, "digest": card_val["digest"], "plan": card_val["plan"]}),
        );
    }
    json!({
        "valid": true,
        "digest": card_val["digest"],
        "plan": card_val["plan"],
        "view": view,
        "card_validation": card_val,
    })
}

/// 一键导出标准便携目录卡带包（relay.package/1），写盘后立即调用 C2a 整包检查做闭环复验。
pub fn export_portable_package(
    spec: &DraftPackageSpec,
    source_cards_root: &Path,
    exports_parent_dir: &Path,
    trace: Option<&TraceCollector>,
) -> Result<Value, String> {
    if let Some(t) = trace {
        t.enter(
            "C3a",
            CODE_PATH,
            json!({"action": "export_portable_package", "card_id": spec.card["id"]}),
        );
    }

    let validation = validate_draft(spec, trace);
    if validation["valid"] != true {
        let msg = validation["error"]["message"]
            .as_str()
            .unwrap_or("草稿校验未通过");
        if let Some(t) = trace {
            t.fail("C3a", CODE_PATH, "C3a", "draft.invalid", msg);
        }
        return Err(format!("导出中止：{msg}"));
    }

    let plan: Vec<String> = validation["plan"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let view = &validation["view"];

    let companions = actual::collect_companion_files(source_cards_root);
    let manifest = actual::build_manifest_json(&spec.card, view, &companions)?;
    let readme = actual::build_readme_markdown(
        &spec.card,
        &plan,
        view,
        spec.steward_note.as_deref(),
    );

    let card_bytes = serde_json::to_vec_pretty(&spec.card).map_err(|e| e.to_string())?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;

    let raw_slug = spec
        .export_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| spec.card["id"].as_str())
        .unwrap_or("exported-card");
    let slug = actual::sanitize_export_slug(raw_slug);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seq = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let folder_name = format!("{slug}-{ts}-{seq}");
    if !safe_fs::is_valid_request_id(&folder_name) {
        return Err("生成的导出目录名不合法".into());
    }
    let export_dir: PathBuf = exports_parent_dir.join(&folder_name);

    let files = actual::write_portable_package_dir(
        &export_dir,
        &card_bytes,
        &manifest_bytes,
        &readme,
        &companions,
    )?;

    // 导出后立即走 C2a 整包检查做闭环复验，确保拿到真实可分发的 sha256 整包摘要
    let inspected = pkg_inspect::package_inspect_traced(&export_dir, trace);
    if inspected["ok"] != true {
        let _ = std::fs::remove_dir_all(&export_dir);
        let msg = inspected["error"]["message"]
            .as_str()
            .unwrap_or("C2a 整包复验失败");
        if let Some(t) = trace {
            t.fail("C3a", CODE_PATH, "C2a", "package.verify_failed", msg);
        }
        return Err(format!("导出后的便携包未通过 C2a 整包复验：{msg}"));
    }

    let pkg_digest = inspected["digest"].as_str().unwrap_or("").to_owned();
    let card_digest = inspected["card_digest"].as_str().unwrap_or("").to_owned();
    let clean_export_dir = export_dir
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    if let Some(t) = trace {
        t.exit(
            "C3a",
            CODE_PATH,
            json!({
                "ok": true,
                "export_dir": clean_export_dir,
                "package_digest": pkg_digest,
                "files": files.len()
            }),
        );
    }

    Ok(json!({
        "ok": true,
        "export_dir": clean_export_dir,
        "folder_name": folder_name,
        "package_digest": pkg_digest,
        "card_digest": card_digest,
        "plan": plan,
        "files": files,
        "c2a_verified": true,
        "c2a_inspect": inspected,
    }))
}
