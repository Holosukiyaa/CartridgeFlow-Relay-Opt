//! C3d 节点试跑实验室 · 连接入口：
//! 组合 R1 本机绑定、R2a 入参解析、R2b Schema 校验与 B4 安全路径，
//! 为 C3 作者开发台桌面 IPC 与 C3c author-mcp 提供统一的真实单步/级联/扫频试跑、
//! 预览图抓取、人工框选批注与一键转正锁定能力（与 R3a 正式运行保险库完全隔离）。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    run_admission,
    run_preflight,
    safe_fs,
};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub use actual::{
    BboxNorm, BboxPx, LoadedPreviewImage, PinnedStepEntry, TrialAnnotation, TrialExecutionResult,
    TrialImageMeta, TrialPinsFile, TrialRecord, TrialRequest, TrialSweepSpec,
    build_compact_trial_payload, encode_base64, load_pins, trial_store_root,
};

/// 根据 bindings.json 构造与正式运行 100% 一致的角色启动清单。
fn load_trial_roles(
    bindings_path: &Path,
    cards_root: &Path,
    runs_root: &Path,
) -> Result<(BTreeMap<String, actual::TrialRoleSpec>, PathBuf, std::time::Duration), String> {
    let bindings = if runs_root.is_dir() {
        Bindings::load_with_artifacts(bindings_path, cards_root, runs_root)
    } else {
        Bindings::load(bindings_path)
    }
    .map_err(|e| format!("加载 bindings.json 失败：{e}"))?;

    // 同时从原始 JSON 提取各角色 artifacts_root 路径，方便自动发现预览图
    let raw_bindings: Value = fs::read_to_string(bindings_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);

    let mut roles = BTreeMap::new();
    for (name, role) in bindings.roles {
        let ar_hint = raw_bindings["roles"][&name]["artifacts_root"]
            .as_str()
            .map(PathBuf::from);
        roles.insert(
            name,
            actual::TrialRoleSpec {
                command: role.command,
                args: role.args,
                env: role.env,
                tools: role.tools,
                artifacts_root_hint: ar_hint,
            },
        );
    }
    Ok((roles, bindings.cwd, bindings.timeout))
}

/// 真实执行单步 / 向下级联 / 参数扫频试跑。
pub async fn run_step_trial(
    cards_root: &Path,
    runs_root: &Path,
    bindings_path: &Path,
    card: &Value,
    default_inputs: &Map<String, Value>,
    req: TrialRequest,
) -> Result<TrialExecutionResult, String> {
    let (roles_map, cwd, timeout) = load_trial_roles(bindings_path, cards_root, runs_root)?;
    let callbacks = actual::TrialCallbacks {
        build_args: &run_admission::arguments,
        compile_schema: &run_preflight::compile_schema,
        validate_schema: &run_preflight::validate_schema,
        check_value: &run_admission::check_value,
        map_service_error: &run_preflight::map_service_error,
    };
    actual::run_trial_core(
        cards_root,
        runs_root,
        card,
        default_inputs,
        &roles_map,
        &cwd,
        timeout,
        &req,
        &callbacks,
    )
    .await
}

/// 列出最近试跑记录 + 当前各步骤锁定状态（供 GUI 历史列表与 author-mcp 使用）。
pub fn list_trials_summary(runs_root: &Path, step_filter: Option<&str>, limit: usize) -> Value {
    let pins = actual::load_pins(runs_root);
    let recs = actual::list_trial_records(runs_root, step_filter, limit);
    let anns = actual::list_annotations(runs_root, None, step_filter, false);
    let items: Vec<Value> = recs
        .iter()
        .map(|r| {
            let ann_count = anns.iter().filter(|a| a.trial_id == r.trial_id).count();
            let unresolved = anns
                .iter()
                .filter(|a| a.trial_id == r.trial_id && !a.resolved)
                .count();
            json!({
                "trial_id": r.trial_id,
                "card_id": r.card_id,
                "step_id": r.step_id,
                "mode": r.mode,
                "preset_id": r.preset_id,
                "preset_name": r.preset_name,
                "stop_after": r.stop_after,
                "ok": r.ok,
                "epoch": r.epoch,
                "elapsed_ms": r.elapsed_ms,
                "exit_code": r.exit_code,
                "error_code": r.error_code,
                "error_message": r.error_message,
                "image_count": r.images.len(),
                "annotation_count": ann_count,
                "unresolved_annotations": unresolved,
                "upstream_sources": r.upstream_sources,
                "is_locked": pins.locked.get(&r.step_id).map(|p| p.trial_id == r.trial_id).unwrap_or(false),
            })
        })
        .collect();
    let locked_map: BTreeMap<String, Value> = pins
        .locked
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                json!({
                    "trial_id": v.trial_id,
                    "version": v.version,
                    "approved_by": v.approved_by,
                    "reason": v.reason,
                    "output_digest": v.output_digest,
                    "promoted_at_epoch": v.promoted_at_epoch,
                    "preview_rel_path": v.preview_rel_path,
                }),
            )
        })
        .collect();
    json!({
        "ok": true,
        "trials": items,
        "locked_steps": locked_map,
    })
}

/// 读取单次试跑完整详情（含按需完整 stderr.log、完整输出 JSON、图片 Base64 数据 URI 与人类批注）。
pub fn read_trial_detail(
    runs_root: &Path,
    trial_id: &str,
    include_logs: bool,
    include_output: bool,
    include_images: bool,
) -> Result<(Value, Vec<LoadedPreviewImage>), String> {
    if !safe_fs::is_valid_request_id(trial_id) {
        return Err("非法 trial_id 格式".to_owned());
    }
    let rec = actual::load_trial_record(runs_root, trial_id)?;
    let anns = actual::list_annotations(runs_root, Some(trial_id), None, false);
    let pins = actual::load_pins(runs_root);
    let images = if include_images {
        actual::load_trial_images_base64(runs_root, &rec)
    } else {
        Vec::new()
    };

    let full_stderr = if include_logs {
        fs::read_to_string(&rec.stderr_log_path).ok()
    } else {
        None
    };

    let images_json: Vec<Value> = rec
        .images
        .iter()
        .map(|m| {
            let data_url = images
                .iter()
                .find(|li| li.meta.index == m.index)
                .map(|li| format!("data:{};base64,{}", m.media_type, li.base64_data));
            json!({
                "index": m.index,
                "label": m.label,
                "step_id": m.step_id,
                "media_type": m.media_type,
                "bytes": m.bytes,
                "width": m.width,
                "height": m.height,
                "variant": m.variant,
                "abs_path": m.abs_path,
                "data_url": data_url,
            })
        })
        .collect();

    let mut payload = if include_output {
        serde_json::to_value(&rec).unwrap_or_else(|_| json!({}))
    } else {
        actual::build_compact_trial_payload(
            &rec,
            "Pass include_output=true or include_logs=true if you need full raw JSON or full stderr.",
        )
    };
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("images".to_owned(), Value::Array(images_json));
        obj.insert("annotations".to_owned(), serde_json::to_value(&anns).unwrap_or_else(|_| json!([])));
        obj.insert(
            "is_locked".to_owned(),
            Value::Bool(
                pins.locked
                    .get(&rec.step_id)
                    .map(|p| p.trial_id == rec.trial_id)
                    .unwrap_or(false),
            ),
        );
        if let Some(logs) = full_stderr {
            obj.insert("stderr_full".to_owned(), Value::String(logs));
        }
    }
    Ok((payload, images))
}

/// 添加人类在设计台试跑图上的框选批注。
pub fn add_trial_annotation(
    runs_root: &Path,
    trial_id: &str,
    image_index: usize,
    bbox_norm: BboxNorm,
    note: &str,
    author: &str,
) -> Result<TrialAnnotation, String> {
    if !safe_fs::is_valid_request_id(trial_id) {
        return Err("非法 trial_id 格式".to_owned());
    }
    actual::add_annotation(runs_root, trial_id, image_index, bbox_norm, note, author)
}

/// 读取人类反馈批注（支持按 trial_id / step_id / 未解决筛选）。
pub fn read_trial_feedback(
    runs_root: &Path,
    trial_id: Option<&str>,
    step_id: Option<&str>,
    unresolved_only: bool,
) -> Value {
    let items = actual::list_annotations(runs_root, trial_id, step_id, unresolved_only);
    json!({
        "ok": true,
        "count": items.len(),
        "annotations": items,
    })
}

/// 将某条批注标记为已处理。
pub fn resolve_trial_annotation(runs_root: &Path, annotation_id: &str) -> Result<TrialAnnotation, String> {
    if !safe_fs::is_valid_request_id(annotation_id) {
        return Err("非法 annotation_id 格式".to_owned());
    }
    actual::mark_annotation_resolved(runs_root, annotation_id)
}

/// 一键转正锁定某个试跑结果。
pub fn promote_trial_to_locked(
    cards_root: &Path,
    runs_root: &Path,
    trial_id: &str,
    step_id: Option<&str>,
    reason: &str,
    approved_by: &str,
) -> Result<Value, String> {
    if !safe_fs::is_valid_request_id(trial_id) {
        return Err("非法 trial_id 格式".to_owned());
    }
    actual::promote_trial(cards_root, runs_root, trial_id, step_id, reason, approved_by)
}
