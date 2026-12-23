//! C3d 真实 MCP 角色子进程管理、stderr 采集、预览图抓取与单步工具调用。

use jsonschema::Validator;
use rmcp::{
    RoleClient, ServiceExt,
    model::{
        CallToolRequest, CallToolRequestParams, CallToolResult, ClientConfig, ClientRequest,
        ProtocolVersion, ServerResult, Tool,
    },
    service::{PeerRequestOptions, RunningService},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncReadExt,
    process::{Child, Command},
    task::JoinHandle,
};

use super::store::{
    LoadedPreviewImage, MAX_IMAGE_BYTES, TrialCallbacks, TrialImageMeta, TrialRoleSpec,
    encode_base64, sha256_hex,
};

pub const MAX_STDERR_STORE_BYTES: usize = 262_144;
pub const MAX_INLINE_STDERR_LINES: usize = 40;
pub const MAX_INLINE_STDERR_CHARS: usize = 3_200;
pub const MAX_DISCOVERED_TOOLS: usize = 256;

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

pub(super) struct StderrBuffer {
    pub(super) bytes: Vec<u8>,
    pub(super) total_bytes: usize,
    pub(super) truncated: bool,
}

pub(super) struct LiveRoleConn {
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

pub(super) async fn shutdown_all_conns(conns: &mut BTreeMap<String, LiveRoleConn>) -> (Option<i32>, StderrBuffer) {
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

pub(super) fn summarize_stderr(raw: &[u8], total_bytes: usize, store_truncated: bool) -> (String, bool, usize) {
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
pub(super) fn harvest_step_images(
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
pub(super) async fn invoke_single_step_on_conn(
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
