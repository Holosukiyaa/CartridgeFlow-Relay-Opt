//! C3d 试跑数据结构、编码工具、独立试跑仓存取、批注与转正锁定。

use jsonschema::Validator;
use rmcp::ServiceError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut h = Sha256::new();
    h.update(bytes);
    let mut out = String::from("sha256:");
    for b in h.finalize() {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// 纯 Rust RFC 4648 标准 Base64 编码器（零新增第三方依赖，严格保持 --offline --locked）。
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 与 `runs_root` 同级的独立试跑仓目录（物理隔离 R3a 正式记录库）。
pub fn trial_store_root(runs_root: &Path) -> PathBuf {
    let name = runs_root
        .file_name()
        .map(|n| format!("{}-trials", n.to_string_lossy()))
        .unwrap_or_else(|| "relay-trials".to_owned());
    runs_root.parent().unwrap_or(runs_root).join(name)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PinnedStepEntry {
    pub step_id: String,
    pub trial_id: String,
    pub version: u64,
    pub output: Value,
    pub output_digest: String,
    pub approved_by: String,
    pub reason: String,
    pub promoted_at_epoch: u64,
    #[serde(default)]
    pub preview_rel_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LatestStepEntry {
    pub step_id: String,
    pub trial_id: String,
    pub output: Value,
    pub output_digest: String,
    pub epoch: u64,
    #[serde(default)]
    pub preview_rel_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialPinsFile {
    pub schema: String,
    pub next_seq: u64,
    #[serde(default)]
    pub locked: BTreeMap<String, PinnedStepEntry>,
    #[serde(default)]
    pub latest: BTreeMap<String, LatestStepEntry>,
}

impl Default for TrialPinsFile {
    fn default() -> Self {
        Self {
            schema: "relay.trial-pins/1".to_owned(),
            next_seq: 1,
            locked: BTreeMap::new(),
            latest: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BboxNorm {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BboxPx {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialAnnotation {
    pub id: String,
    pub trial_id: String,
    pub step_id: String,
    pub image_index: usize,
    pub image_label: String,
    pub bbox_norm: BboxNorm,
    #[serde(default)]
    pub bbox_px: Option<BboxPx>,
    pub note: String,
    pub author: String,
    pub epoch: u64,
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationsFile {
    pub schema: String,
    pub next_seq: u64,
    #[serde(default)]
    pub items: Vec<TrialAnnotation>,
}

impl Default for AnnotationsFile {
    fn default() -> Self {
        Self {
            schema: "relay.trial-annotations/1".to_owned(),
            next_seq: 1,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialImageMeta {
    pub index: usize,
    pub label: String,
    pub step_id: String,
    pub media_type: String,
    pub rel_path: String,
    pub abs_path: String,
    pub bytes: usize,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialStepOutcome {
    pub step_id: String,
    pub tool_name: String,
    pub role: String,
    pub ok: bool,
    pub elapsed_ms: u64,
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub checks: Value,
    #[serde(default)]
    pub output: Option<Value>,
    #[serde(default)]
    pub output_digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialRecord {
    pub schema: String,
    pub trial_id: String,
    pub card_id: String,
    pub step_id: String,
    pub mode: String, // "single" | "downstream" | "sweep"
    pub ok: bool,
    pub epoch: u64,
    pub elapsed_ms: u64,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub inputs_used: Value,
    #[serde(default)]
    pub upstream_sources: BTreeMap<String, String>,
    #[serde(default)]
    pub steps: Vec<TrialStepOutcome>,
    #[serde(default)]
    pub images: Vec<TrialImageMeta>,
    #[serde(default)]
    pub diff_vs_prev: Option<Value>,
    #[serde(default)]
    pub diff_vs_locked: Option<Value>,
    #[serde(default)]
    pub prev_trial_id: Option<String>,
    #[serde(default)]
    pub locked_trial_id: Option<String>,
    #[serde(default)]
    pub stderr_tail: String,
    pub stderr_total_bytes: usize,
    pub stderr_truncated: bool,
    pub stderr_lines_omitted: usize,
    pub stderr_log_path: String,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub preset_name: Option<String>,
    #[serde(default)]
    pub stop_after: Option<String>,
    #[serde(default)]
    pub skipped_steps: BTreeMap<String, String>,
    #[serde(default)]
    pub awaiting_human_step: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TrialRoleSpec {
    pub command: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(OsString, OsString)>,
    pub tools: BTreeSet<String>,
    pub artifacts_root_hint: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct TrialSweepSpec {
    pub param: String,
    pub values: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct TrialRequest {
    pub card_id: String,
    pub step_id: String,
    pub overrides: Map<String, Value>,
    pub upstream_overrides: Map<String, Value>,
    pub downstream: bool,
    pub auto_upstream: bool,
    pub sweep: Option<TrialSweepSpec>,
    pub preset_id: Option<String>,
    pub preset_name: Option<String>,
    pub stop_after: Option<String>,
    pub skipped_steps: BTreeMap<String, String>,
    pub step_strategies: BTreeMap<String, Value>,
}

pub struct TrialCallbacks<'a> {
    pub build_args: &'a (dyn Fn(&Value, &Value, &BTreeMap<String, Value>) -> Result<Value, &'static str> + Sync),
    pub compile_schema: &'a (dyn Fn(&Value) -> Result<Validator, &'static str> + Sync),
    pub validate_schema: &'a (dyn Fn(&Validator, &Value) -> Result<(), &'static str> + Sync),
    pub check_value: &'a (dyn Fn(&Value) -> Result<usize, &'static str> + Sync),
    pub map_service_error: &'a (dyn Fn(ServiceError) -> (&'static str, &'static str, String) + Sync),
}

pub struct LoadedPreviewImage {
    pub meta: TrialImageMeta,
    pub base64_data: String,
}

pub struct TrialExecutionResult {
    pub record: TrialRecord,
    pub preview_images: Vec<LoadedPreviewImage>,
}

pub(super) fn atomic_write_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建试跑目录失败：{e}"))?;
    }
    let tmp = path.with_extension(format!("tmp.{}.{}", std::process::id(), now_epoch_secs()));
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| format!("序列化 JSON 失败：{e}"))?;
    fs::write(&tmp, &bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
        fs::write(path, &bytes).map_err(|e| format!("写入目标文件失败：{e}"))?;
    }
    Ok(())
}

pub fn load_pins(runs_root: &Path) -> TrialPinsFile {
    let path = trial_store_root(runs_root).join("pinned.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<TrialPinsFile>(&s).ok())
        .unwrap_or_default()
}

pub fn save_pins(runs_root: &Path, pins: &TrialPinsFile) -> Result<(), String> {
    let path = trial_store_root(runs_root).join("pinned.json");
    atomic_write_json(&path, pins)
}

pub fn load_annotations(runs_root: &Path) -> AnnotationsFile {
    let path = trial_store_root(runs_root).join("annotations.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<AnnotationsFile>(&s).ok())
        .unwrap_or_default()
}

pub fn save_annotations(runs_root: &Path, file: &AnnotationsFile) -> Result<(), String> {
    let path = trial_store_root(runs_root).join("annotations.json");
    atomic_write_json(&path, file)
}

pub fn load_trial_record(runs_root: &Path, trial_id: &str) -> Result<TrialRecord, String> {
    let path = trial_store_root(runs_root)
        .join("trials")
        .join(trial_id)
        .join("record.json");
    let raw = fs::read_to_string(&path)
        .map_err(|_| format!("未找到试跑记录 `{trial_id}`"))?;
    serde_json::from_str(&raw).map_err(|e| format!("解析试跑记录 `{trial_id}` 失败：{e}"))
}

pub fn list_trial_records(runs_root: &Path, step_filter: Option<&str>, limit: usize) -> Vec<TrialRecord> {
    let dir = trial_store_root(runs_root).join("trials");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut recs = Vec::new();
    for entry in entries.flatten() {
        let rec_path = entry.path().join("record.json");
        if let Ok(raw) = fs::read_to_string(&rec_path) {
            if let Ok(rec) = serde_json::from_str::<TrialRecord>(&raw) {
                if step_filter.map(|f| rec.step_id == f || rec.steps.iter().any(|s| s.step_id == f)).unwrap_or(true) {
                    recs.push(rec);
                }
            }
        }
    }
    recs.sort_by(|a, b| b.trial_id.cmp(&a.trial_id));
    recs.truncate(limit.max(1));
    recs
}

pub fn load_trial_images_base64(runs_root: &Path, record: &TrialRecord) -> Vec<LoadedPreviewImage> {
    let root = trial_store_root(runs_root);
    let mut out = Vec::new();
    for meta in &record.images {
        let p = root.join(&meta.rel_path);
        if let Ok(bytes) = fs::read(&p) {
            if bytes.len() <= MAX_IMAGE_BYTES {
                out.push(LoadedPreviewImage {
                    meta: meta.clone(),
                    base64_data: encode_base64(&bytes),
                });
            }
        }
    }
    out
}

/// 添加人类框选批注（写入 `<runs_root>-trials/annotations.json`）。
pub fn add_annotation(
    runs_root: &Path,
    trial_id: &str,
    image_index: usize,
    bbox_norm: BboxNorm,
    note: &str,
    author: &str,
) -> Result<TrialAnnotation, String> {
    let trimmed = note.trim();
    if trimmed.is_empty() {
        return Err("批注内容不能为空".to_owned());
    }
    let rec = load_trial_record(runs_root, trial_id)?;
    let clamped = BboxNorm {
        x: bbox_norm.x.clamp(0.0, 1.0),
        y: bbox_norm.y.clamp(0.0, 1.0),
        w: bbox_norm.w.clamp(0.0, 1.0),
        h: bbox_norm.h.clamp(0.0, 1.0),
    };
    let (img_label, step_id, bbox_px) = if let Some(img) = rec.images.get(image_index) {
        let px = match (img.width, img.height) {
            (Some(iw), Some(ih)) => Some(BboxPx {
                x: (clamped.x * iw as f64).round() as u32,
                y: (clamped.y * ih as f64).round() as u32,
                w: (clamped.w * iw as f64).round() as u32,
                h: (clamped.h * ih as f64).round() as u32,
            }),
            _ => None,
        };
        (img.label.clone(), img.step_id.clone(), px)
    } else {
        (format!("image_{image_index}"), rec.step_id.clone(), None)
    };

    let mut file = load_annotations(runs_root);
    let seq = file.next_seq.max(1);
    file.next_seq = seq + 1;
    let ann = TrialAnnotation {
        id: format!("ann-{seq:04}"),
        trial_id: trial_id.to_owned(),
        step_id,
        image_index,
        image_label: img_label,
        bbox_norm: clamped,
        bbox_px,
        note: trimmed.to_owned(),
        author: if author.trim().is_empty() {
            "author".to_owned()
        } else {
            author.trim().to_owned()
        },
        epoch: now_epoch_secs(),
        resolved: false,
    };
    file.items.push(ann.clone());
    save_annotations(runs_root, &file)?;
    Ok(ann)
}

pub fn list_annotations(
    runs_root: &Path,
    trial_id: Option<&str>,
    step_id: Option<&str>,
    unresolved_only: bool,
) -> Vec<TrialAnnotation> {
    let file = load_annotations(runs_root);
    file.items
        .into_iter()
        .filter(|a| trial_id.map(|t| a.trial_id == t).unwrap_or(true))
        .filter(|a| step_id.map(|s| a.step_id == s).unwrap_or(true))
        .filter(|a| !unresolved_only || !a.resolved)
        .collect()
}

pub fn mark_annotation_resolved(runs_root: &Path, annotation_id: &str) -> Result<TrialAnnotation, String> {
    let mut file = load_annotations(runs_root);
    let Some(item) = file.items.iter_mut().find(|a| a.id == annotation_id) else {
        return Err(format!("未找到批注 `{annotation_id}`"));
    };
    item.resolved = true;
    let cloned = item.clone();
    save_annotations(runs_root, &file)?;
    Ok(cloned)
}

/// 一键转正锁定：将人类确认的 trial-NNNN 升为对应步骤的锁定版本，并记录 changelog。
pub fn promote_trial(
    cards_root: &Path,
    runs_root: &Path,
    trial_id: &str,
    step_id_opt: Option<&str>,
    reason: &str,
    approved_by: &str,
) -> Result<Value, String> {
    let reason_clean = reason.trim();
    if reason_clean.is_empty() {
        return Err("转正锁定必须写明 reason（修改/确认原因）".to_owned());
    }
    let rec = load_trial_record(runs_root, trial_id)?;
    let target_step = step_id_opt.unwrap_or(&rec.step_id);
    let outcome = rec
        .steps
        .iter()
        .rev()
        .find(|s| s.step_id == target_step && s.ok && s.output.is_some())
        .ok_or_else(|| format!("试跑 `{trial_id}` 中步骤 `{target_step}` 没有可转正的成功产出"))?;
    let output = outcome.output.clone().unwrap();
    let output_digest = outcome
        .output_digest
        .clone()
        .unwrap_or_else(|| sha256_hex(serde_json::to_string(&output).unwrap_or_default().as_bytes()));
    let preview_rel = rec
        .images
        .iter()
        .find(|m| m.step_id == target_step)
        .map(|m| m.rel_path.clone());

    let approver = if approved_by.trim().is_empty() {
        "author".to_owned()
    } else {
        approved_by.trim().to_owned()
    };

    let mut pins = load_pins(runs_root);
    let next_ver = pins
        .locked
        .get(target_step)
        .map(|e| e.version + 1)
        .unwrap_or(1);
    let now = now_epoch_secs();
    let entry = PinnedStepEntry {
        step_id: target_step.to_owned(),
        trial_id: trial_id.to_owned(),
        version: next_ver,
        output,
        output_digest: output_digest.clone(),
        approved_by: approver.clone(),
        reason: reason_clean.to_owned(),
        promoted_at_epoch: now,
        preview_rel_path: preview_rel,
    };
    pins.locked.insert(target_step.to_owned(), entry.clone());
    save_pins(runs_root, &pins)?;

    // 1. 追加结构化 JSONL 到试跑仓 changelog.jsonl
    let log_record = json!({
        "schema": "relay.trial-promote/1",
        "epoch": now,
        "card_id": rec.card_id,
        "step_id": target_step,
        "version": next_ver,
        "trial_id": trial_id,
        "approved_by": approver,
        "reason": reason_clean,
        "output_digest": output_digest,
    });
    let jsonl_path = trial_store_root(runs_root).join("changelog.jsonl");
    if let Ok(line) = serde_json::to_string(&log_record) {
        let mut prev = fs::read_to_string(&jsonl_path).unwrap_or_default();
        prev.push_str(&line);
        prev.push('\n');
        let _ = fs::write(&jsonl_path, prev);
    }

    // 2. 追加可读变更记录到 <cards_root>/CHANGELOG.md（进入正式版本可追踪体系）
    let md_path = cards_root.join("CHANGELOG.md");
    let mut md = fs::read_to_string(&md_path).unwrap_or_else(|_| "# Cartridge Changelog\n\n".to_owned());
    md.push_str(&format!(
        "- **[{step}] v{ver}** (`{trial}`) · 确认人：`{who}` · 时间戳：`{now}`\n  - 原因：{reason}\n  - 产出摘要：`{digest}`\n\n",
        step = target_step,
        ver = next_ver,
        trial = trial_id,
        who = approver,
        now = now,
        reason = reason_clean,
        digest = output_digest
    ));
    fs::write(&md_path, md).map_err(|e| format!("写入 CHANGELOG.md 失败：{e}"))?;

    Ok(json!({
        "ok": true,
        "promoted": {
            "step_id": target_step,
            "version": next_ver,
            "trial_id": trial_id,
            "approved_by": approver,
            "reason": reason_clean,
            "output_digest": output_digest,
            "changelog_path": md_path.to_string_lossy().trim_start_matches(r"\\?\")
        }
    }))
}
