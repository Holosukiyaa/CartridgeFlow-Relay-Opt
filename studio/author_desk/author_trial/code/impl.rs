//! C3d 节点试跑实验室 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 职责：
//! 1. 管理与 R3a 物理隔离的 `<runs_root>-trials/` 草稿试跑仓（trial-NNNN / pinned.json / annotations.json / changelog.jsonl）；
//! 2. 使用与 R1/R2 完全一致的子进程参数与干净环境变量真实拉起外部 MCP 工具，额外捕获完整 stderr 与退出码且不脱敏；
//! 3. 支持单步试跑、上游锁定/最近结果继承、downstream 向下级联、sweep 批量参数扫频、预览图提取与 Base64 编码；
//! 4. 支持人类框选批注读写与一键转正锁定（写 pinned.json + CHANGELOG.md）。

use jsonschema::Validator;
use rmcp::{
    RoleClient, ServiceError, ServiceExt,
    model::{
        CallToolRequest, CallToolRequestParams, CallToolResult, ClientConfig, ClientRequest,
        ProtocolVersion, ServerResult, Tool,
    },
    service::{PeerRequestOptions, RunningService},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::AsyncReadExt,
    process::{Child, Command},
    task::JoinHandle,
};

pub const MAX_STDERR_STORE_BYTES: usize = 262_144;
pub const MAX_INLINE_STDERR_LINES: usize = 40;
pub const MAX_INLINE_STDERR_CHARS: usize = 3_200;
pub const MAX_INLINE_OUTPUT_CHARS: usize = 4_096;
pub const MAX_PREVIEW_IMAGES: usize = 6;
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SWEEP_VALUES: usize = 6;
pub const MAX_DISCOVERED_TOOLS: usize = 256;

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

/// 从 PNG 文件头读取宽高（IHDR 块前 24 字节，零额外图像库依赖）。
pub fn probe_image_dimensions(bytes: &[u8], mime: &str) -> Option<(u32, u32)> {
    if mime == "image/png" && bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    None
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

fn atomic_write_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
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

/// 计算单步或向下级联的执行拓扑序列（以及缺失的前置依赖）。
pub fn plan_trial_steps(card: &Value, target_step: &str, downstream: bool) -> Result<(Vec<String>, Vec<String>), String> {
    let steps = card["steps"]
        .as_array()
        .ok_or("卡带缺少 steps 数组")?;
    let mut step_order = Vec::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rev_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for s in steps {
        let Some(sid) = s["id"].as_str() else {
            continue;
        };
        step_order.push(sid.to_owned());
        let mut deps = Vec::new();
        if let Some(args) = s["args"].as_object() {
            for val in args.values() {
                if let Some(dep) = val.get("step").and_then(Value::as_str) {
                    if !deps.iter().any(|d| d == dep) {
                        deps.push(dep.to_owned());
                    }
                    rev_map.entry(dep.to_owned()).or_default().push(sid.to_owned());
                }
            }
        }
        deps_map.insert(sid.to_owned(), deps);
    }

    if !deps_map.contains_key(target_step) {
        return Err(format!(
            "步骤 `{target_step}` 不存在于卡带中（可选步骤：{}）",
            step_order.join(", ")
        ));
    }

    let mut target_set = BTreeSet::new();
    target_set.insert(target_step.to_owned());
    if downstream {
        let mut q = VecDeque::new();
        q.push_back(target_step.to_owned());
        while let Some(cur) = q.pop_front() {
            if let Some(children) = rev_map.get(&cur) {
                for ch in children {
                    if target_set.insert(ch.clone()) {
                        q.push_back(ch.clone());
                    }
                }
            }
        }
    }

    // 保持原始拓扑顺序（假定 card 已通过 C1 拓扑校验，同时做一次 Kahn 排序保证依赖前置）
    let mut selected: Vec<String> = step_order
        .iter()
        .filter(|s| target_set.contains(*s))
        .cloned()
        .collect();
    // 简单拓扑调整：确保 selected 内部依赖先执行
    let mut ordered = Vec::new();
    let mut remaining = selected.clone();
    for _ in 0..(remaining.len() + 1) {
        let mut progressed = false;
        let mut next_rem = Vec::new();
        for sid in remaining {
            let ready = deps_map[&sid]
                .iter()
                .all(|d| !target_set.contains(d) || ordered.iter().any(|o| o == d));
            if ready {
                ordered.push(sid);
                progressed = true;
            } else {
                next_rem.push(sid);
            }
        }
        remaining = next_rem;
        if remaining.is_empty() || !progressed {
            break;
        }
    }
    ordered.extend(remaining);
    selected = ordered;

    // 收集所有外部上游依赖（属于祖先链但不在 selected 中）
    let mut external_deps = Vec::new();
    for sid in &selected {
        for dep in &deps_map[sid] {
            if !target_set.contains(dep) && !external_deps.iter().any(|x| x == dep) {
                external_deps.push(dep.clone());
            }
        }
    }
    Ok((selected, external_deps))
}

/// 递归查找满足某个缺失前置步骤的全部上游祖先链（按拓扑顺序返回）。
pub fn collect_ancestor_chain(card: &Value, needed: &[String], have: &BTreeSet<String>) -> Vec<String> {
    let steps = card["steps"].as_array().cloned().unwrap_or_default();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut step_order = Vec::new();
    for s in &steps {
        if let Some(sid) = s["id"].as_str() {
            step_order.push(sid.to_owned());
            let deps = s["args"]
                .as_object()
                .map(|m| {
                    m.values()
                        .filter_map(|v| v.get("step").and_then(Value::as_str).map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            deps_map.insert(sid.to_owned(), deps);
        }
    }
    let mut missing = BTreeSet::new();
    let mut q: VecDeque<String> = needed.iter().cloned().collect();
    while let Some(cur) = q.pop_front() {
        if have.contains(&cur) || !missing.insert(cur.clone()) {
            continue;
        }
        if let Some(ds) = deps_map.get(&cur) {
            for d in ds {
                if !have.contains(d) {
                    q.push_back(d.clone());
                }
            }
        }
    }
    step_order
        .into_iter()
        .filter(|s| missing.contains(s))
        .collect()
}

struct StderrBuffer {
    bytes: Vec<u8>,
    total_bytes: usize,
    truncated: bool,
}

struct LiveRoleConn {
    child: Child,
    service: Option<RunningService<RoleClient, ClientConfig>>,
    stderr_task: Option<JoinHandle<StderrBuffer>>,
    tools: BTreeMap<String, Tool>,
}

async fn spawn_live_role(
    role_name: &str,
    spec: &TrialRoleSpec,
    extra_env: &[(OsString, OsString)],
    cwd: &Path,
    timeout: Duration,
) -> Result<LiveRoleConn, (String, Option<i32>, StderrBuffer)> {
    let mut command = Command::new(&spec.command);
    command
        .args(&spec.args)
        .current_dir(cwd)
        .env_clear()
        .envs(spec.env.iter().cloned())
        .envs(extra_env.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let mut child = command.spawn().map_err(|e| {
        (
            format!("启动角色 `{role_name}` 子进程失败（{}）：{e}", spec.command.display()),
            None,
            StderrBuffer {
                bytes: Vec::new(),
                total_bytes: 0,
                truncated: false,
            },
        )
    })?;

    let stdout = child.stdout.take().unwrap();
    let stdin = child.stdin.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let mut total_bytes = 0usize;
        let mut truncated = false;
        let mut chunk = [0u8; 4096];
        loop {
            match stderr.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    total_bytes += n;
                    if buf.len() < MAX_STDERR_STORE_BYTES {
                        let remain = MAX_STDERR_STORE_BYTES - buf.len();
                        let take = n.min(remain);
                        buf.extend_from_slice(&chunk[..take]);
                        if take < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
            }
        }
        StderrBuffer {
            bytes: buf,
            total_bytes,
            truncated,
        }
    });

    let cfg = ClientConfig::default().with_protocol_version(ProtocolVersion::V_2025_11_25);
    let handshake = tokio::time::timeout(timeout, cfg.serve((stdout, stdin))).await;
    let service = match handshake {
        Ok(Ok(svc)) => svc,
        Ok(Err(e)) => {
            let (exit_code, sbuf) = reap_child(&mut child, stderr_task).await;
            return Err((format!("角色 `{role_name}` MCP 2025-11-25 握手失败：{e}"), exit_code, sbuf));
        }
        Err(_) => {
            let (exit_code, sbuf) = reap_child(&mut child, stderr_task).await;
            return Err((
                format!("角色 `{role_name}` MCP 握手超时（{}ms）", timeout.as_millis()),
                exit_code,
                sbuf,
            ));
        }
    };

    let listing = match tokio::time::timeout(timeout, service.list_tools(None)).await {
        Ok(Ok(list)) => list,
        Ok(Err(e)) => {
            drop(service);
            let (exit_code, sbuf) = reap_child(&mut child, stderr_task).await;
            return Err((format!("角色 `{role_name}` tools/list 失败：{e}"), exit_code, sbuf));
        }
        Err(_) => {
            drop(service);
            let (exit_code, sbuf) = reap_child(&mut child, stderr_task).await;
            return Err((
                format!("角色 `{role_name}` tools/list 超时（{}ms）", timeout.as_millis()),
                exit_code,
                sbuf,
            ));
        }
    };

    if listing.next_cursor.is_some() || listing.tools.len() > MAX_DISCOVERED_TOOLS {
        drop(service);
        let (exit_code, sbuf) = reap_child(&mut child, stderr_task).await;
        return Err((
            format!("角色 `{role_name}` 工具列表分页或数量超过 {MAX_DISCOVERED_TOOLS}"),
            exit_code,
            sbuf,
        ));
    }

    let mut tools = BTreeMap::new();
    for t in listing.tools {
        tools.insert(t.name.to_string(), t);
    }

    Ok(LiveRoleConn {
        child,
        service: Some(service),
        stderr_task: Some(stderr_task),
        tools,
    })
}

async fn reap_child(
    child: &mut Child,
    stderr_task: JoinHandle<StderrBuffer>,
) -> (Option<i32>, StderrBuffer) {
    let mut exit_code = child.try_wait().ok().flatten().and_then(|s| s.code());
    if exit_code.is_none() {
        let _ = child.kill().await;
        exit_code = tokio::time::timeout(Duration::from_secs(2), child.wait())
            .await
            .ok()
            .and_then(|r| r.ok())
            .and_then(|s| s.code());
    }
    let sbuf = tokio::time::timeout(Duration::from_secs(2), stderr_task)
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or(StderrBuffer {
            bytes: Vec::new(),
            total_bytes: 0,
            truncated: false,
        });
    (exit_code, sbuf)
}

async fn shutdown_all_conns(conns: &mut BTreeMap<String, LiveRoleConn>) -> (Option<i32>, StderrBuffer) {
    let mut combined = Vec::new();
    let mut total_bytes = 0usize;
    let mut truncated = false;
    let mut last_nonzero_exit = None;

    for (role, mut conn) in std::mem::take(conns) {
        if let Some(svc) = conn.service.take() {
            drop(svc);
        }
        let Some(task) = conn.stderr_task.take() else {
            continue;
        };
        let (code, sbuf) = reap_child(&mut conn.child, task).await;
        if let Some(c) = code {
            if c != 0 {
                last_nonzero_exit = Some(c);
            }
        }
        total_bytes += sbuf.total_bytes;
        truncated |= sbuf.truncated;
        if !sbuf.bytes.is_empty() {
            if !combined.is_empty() {
                combined.extend_from_slice(b"\n");
            }
            combined.extend_from_slice(format!("--- stderr [{role}] ---\n").as_bytes());
            let remain = MAX_STDERR_STORE_BYTES.saturating_sub(combined.len());
            let take = sbuf.bytes.len().min(remain);
            combined.extend_from_slice(&sbuf.bytes[..take]);
            if take < sbuf.bytes.len() {
                truncated = true;
            }
        }
    }

    (
        last_nonzero_exit,
        StderrBuffer {
            bytes: combined,
            total_bytes,
            truncated,
        },
    )
}

fn summarize_stderr(raw: &[u8], total_bytes: usize, store_truncated: bool) -> (String, bool, usize) {
    let text = String::from_utf8_lossy(raw);
    let lines: Vec<&str> = text.lines().collect();
    let total_lines = lines.len();
    let tail_start = total_lines.saturating_sub(MAX_INLINE_STDERR_LINES);
    let mut tail = lines[tail_start..].join("\n");
    let mut truncated = store_truncated || tail_start > 0;
    if tail.chars().count() > MAX_INLINE_STDERR_CHARS {
        let skip = tail.chars().count() - MAX_INLINE_STDERR_CHARS;
        tail = tail.chars().skip(skip).collect();
        truncated = true;
    }
    let _ = total_bytes;
    (tail, truncated, tail_start)
}

/// 从工具返回的 JSON 输出提取结构化体检/检查摘要（不写死特定业务字段，兼容常见结构）。
pub fn extract_checks_summary(output: &Value) -> Value {
    let Some(obj) = output.as_object() else {
        return json!({});
    };
    let mut summary = Map::new();
    for key in [
        "ok",
        "all_passed",
        "errors",
        "warnings",
        "error_count",
        "warning_count",
        "physics_summary",
        "summary",
        "stats",
        "checks",
        "bones",
        "frames",
        "frames_checked",
        "duration_sec",
        "style_summary",
        "clips",
    ] {
        if let Some(v) = obj.get(key) {
            summary.insert(key.to_owned(), v.clone());
        }
    }
    Value::Object(summary)
}

/// 递归对比前后两次试跑（或与锁定版本）的数值/布尔/短字符串差异（最多返回 24 项）。
pub fn compute_value_diff(before: &Value, after: &Value) -> Value {
    fn walk(prefix: &str, a: &Value, b: &Value, out: &mut Vec<Value>) {
        if out.len() >= 24 || a == b {
            return;
        }
        match (a, b) {
            (Value::Object(ma), Value::Object(mb)) => {
                let mut keys = BTreeSet::new();
                keys.extend(ma.keys().cloned());
                keys.extend(mb.keys().cloned());
                for k in keys {
                    if out.len() >= 24 {
                        break;
                    }
                    let path = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    match (ma.get(&k), mb.get(&k)) {
                        (Some(va), Some(vb)) => walk(&path, va, vb, out),
                        (Some(va), None) => out.push(json!({"path": path, "before": va, "after": null})),
                        (None, Some(vb)) => out.push(json!({"path": path, "before": null, "after": vb})),
                        (None, None) => {}
                    }
                }
            }
            (Value::Number(na), Value::Number(nb)) => {
                let delta = match (na.as_f64(), nb.as_f64()) {
                    (Some(fa), Some(fb)) => json!(((fb - fa) * 1000.0).round() / 1000.0),
                    _ => Value::Null,
                };
                out.push(json!({"path": prefix, "before": na, "after": nb, "delta": delta}));
            }
            (Value::Bool(_), Value::Bool(_)) => {
                out.push(json!({"path": prefix, "before": a, "after": b}));
            }
            (Value::String(sa), Value::String(sb)) => {
                if sa.chars().count() <= 120 && sb.chars().count() <= 120 {
                    out.push(json!({"path": prefix, "before": sa, "after": sb}));
                } else {
                    out.push(json!({
                        "path": prefix,
                        "before_len": sa.len(),
                        "after_len": sb.len(),
                        "changed": true
                    }));
                }
            }
            (Value::Array(aa), Value::Array(ab)) => {
                if aa.len() != ab.len() {
                    out.push(json!({
                        "path": format!("{prefix}.length"),
                        "before": aa.len(),
                        "after": ab.len(),
                        "delta": (ab.len() as i64) - (aa.len() as i64)
                    }));
                }
                for (i, (va, vb)) in aa.iter().zip(ab.iter()).take(8).enumerate() {
                    walk(&format!("{prefix}[{i}]"), va, vb, out);
                }
            }
            _ => {
                out.push(json!({"path": prefix, "before": a, "after": b}));
            }
        }
    }
    let mut changes = Vec::new();
    walk("", before, after, &mut changes);
    json!({
        "changed_count": changes.len(),
        "changes": changes
    })
}

fn infer_image_mime(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        _ => None,
    }
}

fn collect_image_candidates(val: &Value, label_hint: &str, out: &mut Vec<(String, String)>) {
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower.ends_with(".png")
                || lower.ends_with(".jpg")
                || lower.ends_with(".jpeg")
                || lower.ends_with(".webp")
            {
                out.push((label_hint.to_owned(), trimmed.to_owned()));
            }
        }
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                let lbl = if label_hint.is_empty() {
                    format!("img_{}", i + 1)
                } else {
                    format!("{label_hint}_{}", i + 1)
                };
                collect_image_candidates(item, &lbl, out);
            }
        }
        Value::Object(map) => {
            // 识别 relay_artifacts 条目 {"path": "...", "media_type": "image/..."}
            if let (Some(p), Some(mt)) = (
                map.get("path").and_then(Value::as_str),
                map.get("media_type").and_then(Value::as_str),
            ) {
                if mt.starts_with("image/") {
                    let lbl = map
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or(if label_hint.is_empty() { "artifact" } else { label_hint });
                    out.push((lbl.to_owned(), p.to_owned()));
                    return;
                }
            }
            for (k, v) in map {
                let next_lbl = if label_hint.is_empty() {
                    k.clone()
                } else {
                    format!("{label_hint}.{k}")
                };
                collect_image_candidates(v, &next_lbl, out);
            }
        }
        _ => {}
    }
}

fn resolve_candidate_file(raw: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    let p = PathBuf::from(raw);
    if p.is_absolute() && p.is_file() {
        return Some(p);
    }
    if !p.is_absolute() && !raw.contains("..") {
        for dir in search_dirs {
            let cand = dir.join(&p);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn sanitize_label_slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('_').to_owned();
    if trimmed.is_empty() {
        "preview".to_owned()
    } else {
        trimmed
    }
}

fn image_label_priority(label: &str) -> u8 {
    let lower = label.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "preview_path" | "storyboard_path" | "cover_path" | "preview" | "image_path"
    ) {
        0
    } else if !lower.contains('.') {
        1
    } else {
        2
    }
}

/// 抽取工具结果里的预览图（兼容 MCP 原生 ImageContent 与 JSON 中的图片路径），拷贝落盘并编码 Base64。
/// 优先采纳主预览图（preview_path / storyboard_path / cover_path），并按单步配额与总上限截断，
/// 避免上游中间底图挤占目标步骤的回传名额。
#[allow(clippy::too_many_arguments)]
fn harvest_step_images(
    trial_dir: &Path,
    store_root: &Path,
    step_id: &str,
    variant: Option<&str>,
    raw_res: &CallToolResult,
    parsed_output: &Value,
    search_dirs: &[PathBuf],
    metas: &mut Vec<TrialImageMeta>,
    loaded: &mut Vec<LoadedPreviewImage>,
    seen_hashes: &mut BTreeSet<String>,
    max_for_step: usize,
    total_cap: usize,
) {
    let previews_dir = trial_dir.join("previews");
    let _ = fs::create_dir_all(&previews_dir);
    let mut added_here = 0usize;

    // 1. 先检查 MCP 工具是否直接返回了原生 ImageContent
    for (ci, block) in raw_res.content.iter().enumerate() {
        if metas.len() >= total_cap || added_here >= max_for_step {
            return;
        }
        if let Some(img) = block.as_image() {
            let hash = sha256_hex(img.data.as_bytes());
            if !seen_hashes.insert(hash) {
                continue;
            }
            let mime = img.mime_type.clone();
            let ext = match mime.as_str() {
                "image/jpeg" => "jpg",
                "image/webp" => "webp",
                _ => "png",
            };
            let idx = metas.len();
            let lbl = match variant {
                Some(v) => format!("{step_id} ({v})"),
                None => format!("{step_id}_img_{}", ci + 1),
            };
            let fname = format!("{:02}_{}.{}", idx + 1, sanitize_label_slug(&lbl), ext);
            let full = previews_dir.join(&fname);
            let raw_bytes = decode_base64_simple(&img.data).unwrap_or_default();
            if raw_bytes.len() > MAX_IMAGE_BYTES {
                continue;
            }
            let dims = probe_image_dimensions(&raw_bytes, &mime);
            let _ = fs::write(&full, &raw_bytes);
            let rel = full
                .strip_prefix(store_root)
                .unwrap_or(&full)
                .to_string_lossy()
                .replace('\\', "/");
            let meta = TrialImageMeta {
                index: idx,
                label: lbl,
                step_id: step_id.to_owned(),
                media_type: mime,
                rel_path: rel,
                abs_path: full.to_string_lossy().trim_start_matches(r"\\?\").to_owned(),
                bytes: raw_bytes.len(),
                width: dims.map(|d| d.0),
                height: dims.map(|d| d.1),
                variant: variant.map(str::to_owned),
            };
            metas.push(meta.clone());
            loaded.push(LoadedPreviewImage {
                meta,
                base64_data: img.data.clone(),
            });
            added_here += 1;
        }
    }

    // 2. 再扫描 JSON 输出里的图片路径（主预览字段优先，嵌套中间图层靠后）
    let mut cands = Vec::new();
    collect_image_candidates(parsed_output, "", &mut cands);
    cands.sort_by_key(|(lbl, _)| image_label_priority(lbl));
    for (lbl_raw, path_str) in cands {
        if metas.len() >= total_cap || added_here >= max_for_step {
            return;
        }
        let Some(src) = resolve_candidate_file(&path_str, search_dirs) else {
            continue;
        };
        let Some(mime) = infer_image_mime(&src) else {
            continue;
        };
        let Ok(bytes) = fs::read(&src) else {
            continue;
        };
        if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
            continue;
        }
        let hash = sha256_hex(&bytes);
        if !seen_hashes.insert(hash) {
            continue;
        }
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        let idx = metas.len();
        let base_lbl = if lbl_raw.is_empty() {
            src.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("preview")
                .to_owned()
        } else {
            lbl_raw
        };
        let lbl = match variant {
            Some(v) => format!("{base_lbl} ({v})"),
            None => base_lbl,
        };
        let fname = format!("{:02}_{}.{}", idx + 1, sanitize_label_slug(&lbl), ext);
        let dst = previews_dir.join(&fname);
        let _ = fs::write(&dst, &bytes);
        let dims = probe_image_dimensions(&bytes, mime);
        let rel = dst
            .strip_prefix(store_root)
            .unwrap_or(&dst)
            .to_string_lossy()
            .replace('\\', "/");
        let meta = TrialImageMeta {
            index: idx,
            label: lbl,
            step_id: step_id.to_owned(),
            media_type: mime.to_owned(),
            rel_path: rel,
            abs_path: dst.to_string_lossy().trim_start_matches(r"\\?\").to_owned(),
            bytes: bytes.len(),
            width: dims.map(|d| d.0),
            height: dims.map(|d| d.1),
            variant: variant.map(str::to_owned),
        };
        metas.push(meta.clone());
        loaded.push(LoadedPreviewImage {
            meta,
            base64_data: encode_base64(&bytes),
        });
        added_here += 1;
    }
}

fn decode_base64_simple(s: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for ch in clean.chunks_exact(4) {
        let a = val(ch[0])?;
        let b = val(ch[1])?;
        out.push((a << 2) | (b >> 4));
        if ch[2] != b'=' {
            let c = val(ch[2])?;
            out.push((b << 4) | (c >> 2));
            if ch[3] != b'=' {
                let d = val(ch[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

fn parse_tool_output_for_trial(
    res: &CallToolResult,
    output_schema: Option<&Validator>,
    callbacks: &TrialCallbacks<'_>,
) -> Result<Value, String> {
    if res.is_error == Some(true) {
        let texts: Vec<String> = res
            .content
            .iter()
            .filter_map(|c| c.as_text().map(|t| t.text.clone()))
            .collect();
        let msg = if texts.is_empty() {
            res.structured_content
                .as_ref()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "外部工具返回 is_error=true 但未提供错误文本".to_owned())
        } else {
            texts.join("\n")
        };
        return Err(msg);
    }
    let value = if let Some(v) = &res.structured_content {
        v.clone()
    } else if let Some(text) = res.content.iter().find_map(|c| c.as_text().map(|t| t.text.clone())) {
        serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text))
    } else if res.content.iter().any(|c| c.as_image().is_some()) {
        json!({"ok": true, "images_returned": res.content.iter().filter(|c| c.as_image().is_some()).count()})
    } else {
        return Err("外部工具未返回 structuredContent、文本或图片内容".to_owned());
    };
    let _ = (callbacks.check_value)(&value);
    if let Some(schema) = output_schema {
        if (callbacks.validate_schema)(schema, &value).is_err() {
            return Err(format!("工具输出不符合声明的 outputSchema：{value}"));
        }
    }
    Ok(value)
}

#[allow(clippy::too_many_arguments)]
async fn invoke_single_step_on_conn(
    step_id: &str,
    card: &Value,
    inputs: &Value,
    step_values: &BTreeMap<String, Value>,
    roles_map: &BTreeMap<String, TrialRoleSpec>,
    extra_env: &[(OsString, OsString)],
    conns: &mut BTreeMap<String, LiveRoleConn>,
    cwd: &Path,
    timeout: Duration,
    callbacks: &TrialCallbacks<'_>,
) -> Result<(String, String, Value, CallToolResult, u64), (String, String, String, String, u64, Option<i32>, Option<StderrBuffer>)> {
    let t0 = Instant::now();
    let step = card["steps"]
        .as_array()
        .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(step_id)))
        .ok_or_else(|| {
            (
                String::new(),
                String::new(),
                "trial.step_not_found".to_owned(),
                format!("步骤 `{step_id}` 不存在"),
                0,
                None,
                None,
            )
        })?;
    let alias = step["tool"].as_str().unwrap_or("");
    let tool_decl = &card["tools"][alias];
    let role = tool_decl["role"].as_str().unwrap_or("").to_owned();
    let tool_name = tool_decl["name"].as_str().unwrap_or("").to_owned();

    let Some(spec) = roles_map.get(&role) else {
        return Err((
            role.clone(),
            tool_name,
            "trial.binding".to_owned(),
            format!("步骤 `{step_id}` 引用的角色 `{role}` 不在 bindings.json 中"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        ));
    };
    if !spec.tools.contains(&tool_name) {
        return Err((
            role.clone(),
            tool_name.clone(),
            "trial.binding".to_owned(),
            format!("角色 `{role}` 的白名单未授权工具 `{tool_name}`"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        ));
    }

    if !conns.contains_key(&role) {
        match spawn_live_role(&role, spec, extra_env, cwd, timeout).await {
            Ok(conn) => {
                conns.insert(role.clone(), conn);
            }
            Err((msg, exit_code, sbuf)) => {
                return Err((
                    role,
                    tool_name,
                    "trial.start".to_owned(),
                    msg,
                    t0.elapsed().as_millis() as u64,
                    exit_code,
                    Some(sbuf),
                ));
            }
        }
    }

    let arguments = (callbacks.build_args)(step, inputs, step_values).map_err(|code| {
        (
            role.clone(),
            tool_name.clone(),
            code.to_owned(),
            format!("步骤 `{step_id}` 组装参数失败（{code}）：请确认所有入参和上游依赖已就绪"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        )
    })?;

    let conn = conns.get(&role).unwrap();
    let Some(discovered_tool) = conn.tools.get(&tool_name) else {
        return Err((
            role,
            tool_name.clone(),
            "trial.discovery".to_owned(),
            format!("角色实际 MCP 服务未暴露工具 `{tool_name}`"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        ));
    };

    let input_schema = Value::Object((*discovered_tool.input_schema).clone());
    let input_val = (callbacks.compile_schema)(&input_schema).map_err(|code| {
        (
            role.clone(),
            tool_name.clone(),
            code.to_owned(),
            format!("编译工具 `{tool_name}` 输入 Schema 失败"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        )
    })?;
    if (callbacks.validate_schema)(&input_val, &arguments).is_err() {
        return Err((
            role,
            tool_name.clone(),
            "trial.schema".to_owned(),
            format!("步骤 `{step_id}` 入参不符合工具 `{tool_name}` 的 inputSchema：{arguments}"),
            t0.elapsed().as_millis() as u64,
            None,
            None,
        ));
    }
    let output_val = match discovered_tool.output_schema.as_ref() {
        Some(s) => Some((callbacks.compile_schema)(&Value::Object((**s).clone())).map_err(|code| {
            (
                role.clone(),
                tool_name.clone(),
                code.to_owned(),
                format!("编译工具 `{tool_name}` 输出 Schema 失败"),
                t0.elapsed().as_millis() as u64,
                None,
                None,
            )
        })?),
        None => None,
    };

    let peer = conn.service.as_ref().unwrap().peer().clone();
    let params = CallToolRequestParams::new(tool_name.clone())
        .with_arguments(arguments.as_object().cloned().unwrap_or_default());

    let call_fut = async {
        let handle = peer
            .send_cancellable_request(
                ClientRequest::CallToolRequest(CallToolRequest::new(params)),
                PeerRequestOptions::no_options(),
            )
            .await
            .map_err(|e| (callbacks.map_service_error)(e))?;
        let raw = handle
            .rx
            .await
            .map_err(|_| ("trial.transport", "$.steps", format!("步骤 `{step_id}` 响应通道中断（子进程可能已崩溃）")))?;
        raw.map_err(|e| (callbacks.map_service_error)(e))
    };

    let server_res = match tokio::time::timeout(timeout, call_fut).await {
        Ok(Ok(res)) => res,
        Ok(Err((code, _, detail))) => {
            return Err((
                role,
                tool_name,
                code.to_owned(),
                detail,
                t0.elapsed().as_millis() as u64,
                None,
                None,
            ));
        }
        Err(_) => {
            return Err((
                role,
                tool_name,
                "trial.timeout".to_owned(),
                format!("步骤 `{step_id}` 执行超过 {}ms 超时上限", timeout.as_millis()),
                t0.elapsed().as_millis() as u64,
                None,
                None,
            ));
        }
    };

    let elapsed_ms = t0.elapsed().as_millis() as u64;
    let raw_tool_res = match server_res {
        ServerResult::CallToolResult(res) => res,
        _ => {
            return Err((
                role,
                tool_name,
                "trial.result".to_owned(),
                "外部 MCP 服务返回了非 CallToolResult 响应".to_owned(),
                elapsed_ms,
                None,
                None,
            ));
        }
    };

    let parsed = parse_tool_output_for_trial(&raw_tool_res, output_val.as_ref(), callbacks).map_err(|msg| {
        (
            role.clone(),
            tool_name.clone(),
            "trial.tool".to_owned(),
            msg,
            elapsed_ms,
            None,
            None,
        )
    })?;

    Ok((role, tool_name, parsed, raw_tool_res, elapsed_ms))
}

/// 核心真实试跑入口：免 prepare、复用 R1 干净环境、不碰 R3a、一次返回图片+结构化摘要+未脱敏报错。
#[allow(clippy::too_many_arguments)]
pub async fn run_trial_core(
    cards_root: &Path,
    runs_root: &Path,
    card: &Value,
    default_inputs: &Map<String, Value>,
    roles_map: &BTreeMap<String, TrialRoleSpec>,
    cwd: &Path,
    timeout: Duration,
    req: &TrialRequest,
    callbacks: &TrialCallbacks<'_>,
) -> Result<TrialExecutionResult, String> {
    let total_t0 = Instant::now();
    let store_root = trial_store_root(runs_root);
    fs::create_dir_all(store_root.join("trials")).map_err(|e| format!("创建试跑仓失败：{e}"))?;

    let mut pins = load_pins(runs_root);
    let seq = pins.next_seq.max(1);
    let trial_id = format!("trial-{seq:04}");
    pins.next_seq = seq + 1;
    save_pins(runs_root, &pins)?;

    let trial_dir = store_root.join("trials").join(&trial_id);
    fs::create_dir_all(&trial_dir).map_err(|e| format!("创建试跑目录失败：{e}"))?;

    // 1. 组装最终入参（草稿默认值 + 本次 overrides）与预设策略上下文文件
    let mut merged_inputs = default_inputs.clone();
    for (k, v) in &req.overrides {
        merged_inputs.insert(k.clone(), v.clone());
    }

    let mut extra_env: Vec<(OsString, OsString)> = Vec::new();
    // 平台原生人工接力与跨卡带共享媒体资产仓路径注入（隔离于 R3a 正式存证库）
    let runs_parent = runs_root.parent().unwrap_or(runs_root);
    let relays_root_name = runs_root
        .file_name()
        .map(|n| format!("{}-relays", n.to_string_lossy()))
        .unwrap_or_else(|| "relay-relays".to_owned());
    let safe_cid = if !req.card_id.is_empty()
        && req.card_id.len() <= 64
        && req.card_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        req.card_id.as_str()
    } else {
        "_default"
    };
    let relay_card_dir = runs_parent.join(&relays_root_name).join(safe_cid);
    let media_vault_root = runs_parent.join("vaults");
    extra_env.push((
        OsString::from("CF_RELAY_STATE_DIR"),
        OsString::from(relay_card_dir.to_string_lossy().trim_start_matches(r"\\?\")),
    ));
    extra_env.push((
        OsString::from("CF_MEDIA_VAULT_ROOT"),
        OsString::from(media_vault_root.to_string_lossy().trim_start_matches(r"\\?\")),
    ));
    if req.preset_id.is_some() || !req.step_strategies.is_empty() {
        let strat_path = trial_dir.join("preset_strategy.json");
        let strat_doc = json!({
            "schema": "relay.preset-runtime/1",
            "preset_id": req.preset_id,
            "preset_name": req.preset_name,
            "stop_after": req.stop_after,
            "skipped_steps": req.skipped_steps,
            "steps": req.step_strategies,
        });
        atomic_write_json(&strat_path, &strat_doc)?;
        extra_env.push((
            OsString::from("CF_RELAY_PRESET_FILE"),
            OsString::from(strat_path.to_string_lossy().trim_start_matches(r"\\?\")),
        ));
        if let Some(pid) = &req.preset_id {
            extra_env.push((OsString::from("CF_RELAY_PRESET_ID"), OsString::from(pid)));
        }
    }

    // 2. 计算计划执行步骤与外部上游依赖（若处于预设裁枝/提前止步模式，按预设过滤下游跳过步骤）
    let (raw_selected_steps, _) = plan_trial_steps(card, &req.step_id, req.downstream)?;
    let mut effective_skipped: BTreeMap<String, String> = req.skipped_steps.clone();
    if let Some(sa) = req.stop_after.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let all_ids: Vec<&str> = card["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s["id"].as_str())
            .collect();
        if let Some(pos) = all_ids.iter().position(|id| *id == sa) {
            for sid in all_ids.iter().skip(pos + 1) {
                effective_skipped
                    .entry((*sid).to_owned())
                    .or_insert_with(|| "stop_after".to_owned());
            }
        }
    }
    let selected_steps: Vec<String> = if req.downstream {
        raw_selected_steps
            .iter()
            .filter(|sid| !effective_skipped.contains_key(*sid))
            .cloned()
            .collect()
    } else {
        raw_selected_steps.clone()
    };
    let skipped_in_plan: Vec<(String, String)> = if req.downstream {
        raw_selected_steps
            .iter()
            .filter_map(|sid| effective_skipped.get(sid).map(|r| (sid.clone(), r.clone())))
            .collect()
    } else {
        Vec::new()
    };
    let selected_set: BTreeSet<String> = selected_steps.iter().cloned().collect();
    let mut external_deps = Vec::new();
    for sid in &selected_steps {
        if let Some(step_obj) = card["steps"]
            .as_array()
            .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(sid.as_str())))
        {
            if let Some(args_obj) = step_obj["args"].as_object() {
                for v in args_obj.values() {
                    if let Some(dep) = v.get("step").and_then(Value::as_str) {
                        if !selected_set.contains(dep)
                            && !effective_skipped.contains_key(dep)
                            && !external_deps.iter().any(|x| x == dep)
                        {
                            external_deps.push(dep.to_owned());
                        }
                    }
                }
            }
        }
    }

    // 3. 解析上游依赖：upstream_overrides > locked > latest；被预设 bypass 跳过的上游优先复用已锁定/最近结果，否则注入旁路占位对象
    let mut step_values: BTreeMap<String, Value> = BTreeMap::new();
    let mut upstream_sources: BTreeMap<String, String> = BTreeMap::new();
    for (skipped_dep, reason) in &effective_skipped {
        if let Some(ov) = req.upstream_overrides.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), ov.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_override({reason})"));
        } else if let Some(locked) = pins.locked.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), locked.output.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_locked:v{}({})", locked.version, locked.trial_id));
        } else if let Some(latest) = pins.latest.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), latest.output.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_latest({})", latest.trial_id));
        } else {
            step_values.insert(skipped_dep.clone(), json!({"skipped_by_preset": reason, "relay_status": "bypassed"}));
            upstream_sources.insert(skipped_dep.clone(), format!("skipped_by_preset({reason})"));
        }
    }
    let mut missing_deps = Vec::new();
    for dep in &external_deps {
        if let Some(ov) = req.upstream_overrides.get(dep) {
            step_values.insert(dep.clone(), ov.clone());
            upstream_sources.insert(dep.clone(), "override".to_owned());
        } else if let Some(locked) = pins.locked.get(dep) {
            step_values.insert(dep.clone(), locked.output.clone());
            upstream_sources.insert(
                dep.clone(),
                format!("locked:v{}({})", locked.version, locked.trial_id),
            );
        } else if let Some(latest) = pins.latest.get(dep) {
            step_values.insert(dep.clone(), latest.output.clone());
            upstream_sources.insert(dep.clone(), format!("latest({})", latest.trial_id));
        } else {
            missing_deps.push(dep.clone());
        }
    }

    let mut prefix_steps = Vec::new();
    if !missing_deps.is_empty() {
        if req.auto_upstream {
            let have: BTreeSet<String> = step_values.keys().cloned().collect();
            prefix_steps = collect_ancestor_chain(card, &missing_deps, &have);
            for p in &prefix_steps {
                upstream_sources.insert(p.clone(), format!("auto_ran({trial_id})"));
            }
        } else {
            return Err(format!(
                "步骤 `{}` 依赖的上游步骤尚无已锁定或试跑结果：{}。请先试跑上游步骤，或传入 auto_upstream=true / upstream_overrides。",
                req.step_id,
                missing_deps.join(", ")
            ));
        }
    }

    // 记录对比基准（本次执行前的 prev_latest 与 locked）
    let prev_snapshot = pins.latest.get(&req.step_id).cloned();
    let locked_snapshot = pins.locked.get(&req.step_id).cloned();

    // 图片扫描目录：cards_root、bindings.cwd、人工接力仓、跨卡带共享媒体仓与各角色 artifacts_root
    let mut search_dirs = vec![
        cards_root.to_path_buf(),
        cwd.to_path_buf(),
        relay_card_dir.join("assets"),
        media_vault_root.clone(),
    ];
    if let Some(parent) = cards_root.parent() {
        search_dirs.push(parent.to_path_buf());
    }
    for spec in roles_map.values() {
        if let Some(ar) = &spec.artifacts_root_hint {
            search_dirs.push(ar.clone());
        }
    }

    let mut conns: BTreeMap<String, LiveRoleConn> = BTreeMap::new();
    let mut step_outcomes: Vec<TrialStepOutcome> = Vec::new();
    let mut image_metas: Vec<TrialImageMeta> = Vec::new();
    let mut loaded_images: Vec<LoadedPreviewImage> = Vec::new();
    let mut seen_img_hashes: BTreeSet<String> = BTreeSet::new();
    let mut overall_ok = true;
    let mut first_error: Option<(String, String)> = None;
    let mut spawn_err_stderr: Option<StderrBuffer> = None;
    let mut spawn_err_exit: Option<i32> = None;
    let mut awaiting_human_step: Option<String> = None;

    let mode = if req.sweep.is_some() {
        "sweep"
    } else if req.downstream {
        "downstream"
    } else {
        "single"
    };

    // 4. 先跑 auto_upstream 缺失前置（如有）
    let base_inputs_val = Value::Object(merged_inputs.clone());
    for pre in &prefix_steps {
        match invoke_single_step_on_conn(
            pre,
            card,
            &base_inputs_val,
            &step_values,
            roles_map,
            &extra_env,
            &mut conns,
            cwd,
            timeout,
            callbacks,
        )
        .await
        {
            Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                let before_imgs = image_metas.len();
                harvest_step_images(
                    &trial_dir,
                    &store_root,
                    pre,
                    None,
                    &raw_res,
                    &parsed,
                    &search_dirs,
                    &mut image_metas,
                    &mut loaded_images,
                    &mut seen_img_hashes,
                    1,
                    MAX_PREVIEW_IMAGES.saturating_sub(1),
                );
                let first_rel = image_metas.get(before_imgs).map(|m| m.rel_path.clone());
                pins.latest.insert(
                    pre.clone(),
                    LatestStepEntry {
                        step_id: pre.clone(),
                        trial_id: trial_id.clone(),
                        output: parsed.clone(),
                        output_digest: digest.clone(),
                        epoch: now_epoch_secs(),
                        preview_rel_path: first_rel,
                    },
                );
                let pre_awaiting = parsed
                    .get("relay_status")
                    .and_then(Value::as_str)
                    .map(|s| s == "awaiting_human")
                    .unwrap_or(false);
                step_values.insert(pre.clone(), parsed.clone());
                step_outcomes.push(TrialStepOutcome {
                    step_id: pre.clone(),
                    tool_name,
                    role,
                    ok: true,
                    elapsed_ms,
                    variant: Some("auto_upstream".to_owned()),
                    error_code: None,
                    error_message: None,
                    exit_code: Some(0),
                    checks: extract_checks_summary(&parsed),
                    output: Some(parsed),
                    output_digest: Some(digest),
                });
                if pre_awaiting {
                    awaiting_human_step = Some(pre.clone());
                    break;
                }
            }
            Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                overall_ok = false;
                first_error = Some((code.clone(), msg.clone()));
                spawn_err_exit = exit_code;
                spawn_err_stderr = sbuf;
                step_outcomes.push(TrialStepOutcome {
                    step_id: pre.clone(),
                    tool_name,
                    role,
                    ok: false,
                    elapsed_ms,
                    variant: Some("auto_upstream".to_owned()),
                    error_code: Some(code),
                    error_message: Some(msg),
                    exit_code,
                    checks: json!({}),
                    output: None,
                    output_digest: None,
                });
                break;
            }
        }
    }

    // 5. 执行目标步骤（扫频模式 or 单步/向下级联模式；若上游自动前置停在人工接力节点，则优雅停下交棒）
    if overall_ok && awaiting_human_step.is_none() {
        if let Some(sweep) = &req.sweep {
            let vals: Vec<Value> = sweep.values.iter().take(MAX_SWEEP_VALUES).cloned().collect();
            for val in vals {
                let mut var_inputs = merged_inputs.clone();
                var_inputs.insert(sweep.param.clone(), val.clone());
                let var_label = format!(
                    "{}={}",
                    sweep.param,
                    val.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| val.to_string())
                );
                let var_val = Value::Object(var_inputs);
                match invoke_single_step_on_conn(
                    &req.step_id,
                    card,
                    &var_val,
                    &step_values,
                    roles_map,
                    &extra_env,
                    &mut conns,
                    cwd,
                    timeout,
                    callbacks,
                )
                .await
                {
                    Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                        let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                        harvest_step_images(
                            &trial_dir,
                            &store_root,
                            &req.step_id,
                            Some(&var_label),
                            &raw_res,
                            &parsed,
                            &search_dirs,
                            &mut image_metas,
                            &mut loaded_images,
                            &mut seen_img_hashes,
                            1,
                            MAX_PREVIEW_IMAGES,
                        );
                        step_outcomes.push(TrialStepOutcome {
                            step_id: req.step_id.clone(),
                            tool_name,
                            role,
                            ok: true,
                            elapsed_ms,
                            variant: Some(var_label),
                            error_code: None,
                            error_message: None,
                            exit_code: Some(0),
                            checks: extract_checks_summary(&parsed),
                            output: Some(parsed),
                            output_digest: Some(digest),
                        });
                    }
                    Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                        overall_ok = false;
                        if first_error.is_none() {
                            first_error = Some((code.clone(), msg.clone()));
                        }
                        if spawn_err_exit.is_none() {
                            spawn_err_exit = exit_code;
                        }
                        if spawn_err_stderr.is_none() {
                            spawn_err_stderr = sbuf;
                        }
                        step_outcomes.push(TrialStepOutcome {
                            step_id: req.step_id.clone(),
                            tool_name,
                            role,
                            ok: false,
                            elapsed_ms,
                            variant: Some(var_label),
                            error_code: Some(code),
                            error_message: Some(msg),
                            exit_code,
                            checks: json!({}),
                            output: None,
                            output_digest: None,
                        });
                    }
                }
            }
        } else {
            for sid in &selected_steps {
                match invoke_single_step_on_conn(
                    sid,
                    card,
                    &base_inputs_val,
                    &step_values,
                    roles_map,
                    &extra_env,
                    &mut conns,
                    cwd,
                    timeout,
                    callbacks,
                )
                .await
                {
                    Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                        let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                        let before_imgs = image_metas.len();
                        let per_step_cap = if selected_steps.len() > 1 { 2 } else { MAX_PREVIEW_IMAGES };
                        harvest_step_images(
                            &trial_dir,
                            &store_root,
                            sid,
                            None,
                            &raw_res,
                            &parsed,
                            &search_dirs,
                            &mut image_metas,
                            &mut loaded_images,
                            &mut seen_img_hashes,
                            per_step_cap,
                            MAX_PREVIEW_IMAGES,
                        );
                        let first_rel = image_metas.get(before_imgs).map(|m| m.rel_path.clone());
                        pins.latest.insert(
                            sid.clone(),
                            LatestStepEntry {
                                step_id: sid.clone(),
                                trial_id: trial_id.clone(),
                                output: parsed.clone(),
                                output_digest: digest.clone(),
                                epoch: now_epoch_secs(),
                                preview_rel_path: first_rel,
                            },
                        );
                        let is_awaiting_human = parsed
                            .get("relay_status")
                            .and_then(Value::as_str)
                            .map(|s| s == "awaiting_human")
                            .unwrap_or(false);
                        step_values.insert(sid.clone(), parsed.clone());
                        step_outcomes.push(TrialStepOutcome {
                            step_id: sid.clone(),
                            tool_name,
                            role,
                            ok: true,
                            elapsed_ms,
                            variant: None,
                            error_code: None,
                            error_message: None,
                            exit_code: Some(0),
                            checks: extract_checks_summary(&parsed),
                            output: Some(parsed),
                            output_digest: Some(digest),
                        });
                        if is_awaiting_human {
                            awaiting_human_step = Some(sid.clone());
                            break;
                        }
                    }
                    Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                        overall_ok = false;
                        first_error = Some((code.clone(), msg.clone()));
                        spawn_err_exit = exit_code;
                        spawn_err_stderr = sbuf;
                        step_outcomes.push(TrialStepOutcome {
                            step_id: sid.clone(),
                            tool_name,
                            role,
                            ok: false,
                            elapsed_ms,
                            variant: None,
                            error_code: Some(code),
                            error_message: Some(msg),
                            exit_code,
                            checks: json!({}),
                            output: None,
                            output_digest: None,
                        });
                        break;
                    }
                }
            }
            if overall_ok {
                for (skipped_sid, reason) in &skipped_in_plan {
                    let step_obj = card["steps"]
                        .as_array()
                        .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(skipped_sid.as_str())));
                    let alias = step_obj.and_then(|s| s["tool"].as_str()).unwrap_or("");
                    let tool_decl = &card["tools"][alias];
                    step_outcomes.push(TrialStepOutcome {
                        step_id: skipped_sid.clone(),
                        tool_name: tool_decl["name"].as_str().unwrap_or(alias).to_owned(),
                        role: tool_decl["role"].as_str().unwrap_or("").to_owned(),
                        ok: true,
                        elapsed_ms: 0,
                        variant: Some(format!("skipped_by_preset:{reason}")),
                        error_code: None,
                        error_message: None,
                        exit_code: Some(0),
                        checks: json!({"skipped_by_preset": reason}),
                        output: None,
                        output_digest: None,
                    });
                }
            }
        }
    }

    // 6. 关闭所有试跑子进程并汇集完整 stderr + 退出码
    let (conn_exit, mut stderr_buf) = shutdown_all_conns(&mut conns).await;
    if let Some(sb) = spawn_err_stderr {
        stderr_buf.total_bytes += sb.total_bytes;
        stderr_buf.truncated |= sb.truncated;
        if !sb.bytes.is_empty() {
            if !stderr_buf.bytes.is_empty() {
                stderr_buf.bytes.extend_from_slice(b"\n");
            }
            stderr_buf.bytes.extend_from_slice(&sb.bytes);
        }
    }
    let final_exit = if overall_ok {
        Some(0)
    } else {
        spawn_err_exit.or(conn_exit)
    };

    let stderr_log_path = trial_dir.join("stderr.log");
    let _ = fs::write(&stderr_log_path, &stderr_buf.bytes);
    let (stderr_tail, stderr_truncated, stderr_lines_omitted) =
        summarize_stderr(&stderr_buf.bytes, stderr_buf.total_bytes, stderr_buf.truncated);

    // 7. 计算目标步骤相对于上一次试跑和已锁定版本的数值差异
    let primary_output = step_outcomes
        .iter()
        .find(|s| s.step_id == req.step_id && s.ok)
        .and_then(|s| s.output.as_ref());
    let diff_vs_prev = primary_output.and_then(|cur| {
        prev_snapshot
            .as_ref()
            .map(|p| compute_value_diff(&p.output, cur))
    });
    let diff_vs_locked = primary_output.and_then(|cur| {
        locked_snapshot
            .as_ref()
            .map(|l| compute_value_diff(&l.output, cur))
    });

    // 保存最新的 pinned.latest（仅当试跑成功更新了 latest 时写盘）
    save_pins(runs_root, &pins)?;

    let record = TrialRecord {
        schema: "relay.trial-record/1".to_owned(),
        trial_id: trial_id.clone(),
        card_id: req.card_id.clone(),
        step_id: req.step_id.clone(),
        mode: mode.to_owned(),
        ok: overall_ok,
        epoch: now_epoch_secs(),
        elapsed_ms: total_t0.elapsed().as_millis() as u64,
        exit_code: final_exit,
        error_code: first_error.as_ref().map(|(c, _)| c.clone()),
        error_message: first_error.as_ref().map(|(_, m)| m.clone()),
        inputs_used: base_inputs_val,
        upstream_sources,
        steps: step_outcomes,
        images: image_metas,
        diff_vs_prev,
        diff_vs_locked,
        prev_trial_id: prev_snapshot.map(|p| p.trial_id),
        locked_trial_id: locked_snapshot.map(|l| l.trial_id),
        stderr_tail,
        stderr_total_bytes: stderr_buf.total_bytes,
        stderr_truncated,
        stderr_lines_omitted,
        stderr_log_path: stderr_log_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned(),
        preset_id: req.preset_id.clone(),
        preset_name: req.preset_name.clone(),
        stop_after: req.stop_after.clone(),
        skipped_steps: effective_skipped,
        awaiting_human_step,
    };

    atomic_write_json(&trial_dir.join("record.json"), &record)?;

    Ok(TrialExecutionResult {
        record,
        preview_images: loaded_images,
    })
}

/// 生成给 MCP 返回的紧凑摘要（默认短小精悍，绝不静默截断：截断了就明确标明字节数与完整拉取方式）。
pub fn build_compact_trial_payload(record: &TrialRecord, next_hint: &str) -> Value {
    let steps_compact: Vec<Value> = record
        .steps
        .iter()
        .map(|s| {
            let mut out_preview = Value::Null;
            let mut output_truncated = false;
            let mut output_bytes = 0usize;
            if let Some(o) = &s.output {
                let raw = serde_json::to_string(o).unwrap_or_default();
                output_bytes = raw.len();
                if raw.chars().count() <= MAX_INLINE_OUTPUT_CHARS {
                    out_preview = o.clone();
                } else {
                    output_truncated = true;
                    let head: String = raw.chars().take(1_200).collect();
                    out_preview = json!({
                        "_truncated": true,
                        "total_bytes": output_bytes,
                        "preview": format!("{head}..."),
                        "read_full": format!("Call cf_trial_read(trial_id=\"{}\", include_output=true)", record.trial_id)
                    });
                }
            }
            json!({
                "step_id": s.step_id,
                "tool_name": s.tool_name,
                "ok": s.ok,
                "elapsed_ms": s.elapsed_ms,
                "variant": s.variant,
                "error_code": s.error_code,
                "error_message": s.error_message,
                "checks": s.checks,
                "output_digest": s.output_digest,
                "output_truncated": output_truncated,
                "output_bytes": output_bytes,
                "output": out_preview
            })
        })
        .collect();

    json!({
        "ok": record.ok,
        "trial_id": record.trial_id,
        "card_id": record.card_id,
        "step_id": record.step_id,
        "mode": record.mode,
        "preset_id": record.preset_id,
        "preset_name": record.preset_name,
        "stop_after": record.stop_after,
        "skipped_steps": record.skipped_steps,
        "awaiting_human_step": record.awaiting_human_step,
        "elapsed_ms": record.elapsed_ms,
        "exit_code": record.exit_code,
        "error": record.error_code.as_ref().map(|c| json!({
            "code": c,
            "message": record.error_message,
            "stderr_tail": record.stderr_tail,
            "stderr_truncated": record.stderr_truncated,
            "stderr_lines_omitted": record.stderr_lines_omitted,
            "stderr_total_bytes": record.stderr_total_bytes,
            "read_full_logs": format!("Call cf_trial_read(trial_id=\"{}\", include_logs=true)", record.trial_id)
        })),
        "upstream_sources": record.upstream_sources,
        "steps": steps_compact,
        "images": record.images.iter().map(|m| json!({
            "index": m.index,
            "label": m.label,
            "step_id": m.step_id,
            "media_type": m.media_type,
            "bytes": m.bytes,
            "width": m.width,
            "height": m.height,
            "variant": m.variant,
            "abs_path": m.abs_path
        })).collect::<Vec<_>>(),
        "prev_trial_id": record.prev_trial_id,
        "locked_trial_id": record.locked_trial_id,
        "diff_vs_prev": record.diff_vs_prev,
        "diff_vs_locked": record.diff_vs_locked,
        "stderr_summary": {
            "total_bytes": record.stderr_total_bytes,
            "truncated": record.stderr_truncated,
            "lines_omitted": record.stderr_lines_omitted,
            "tail": if record.ok { String::new() } else { record.stderr_tail.clone() },
            "full_logs_hint": if record.stderr_total_bytes > 0 {
                Some(format!("Call cf_trial_read(trial_id=\"{}\", include_logs=true)", record.trial_id))
            } else {
                None
            }
        },
        "draft_only": true,
        "next_hint": next_hint
    })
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
