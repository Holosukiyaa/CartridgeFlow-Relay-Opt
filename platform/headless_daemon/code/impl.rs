//! B6 无头运行服务与通知 · 核心实现（纯内部实现，严禁引用其他房间）。
//! 提供零新增外部依赖的本机 HTTP/1.1 协议解析、Range 视频流、SSE 编码、成片库安全枚举、
//! SQLite 新闻库 Python 桥接、QQ 邮箱 SMTPS（curl -K -）通知以及纯命令行 ctl 客户端。

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_HEADER_BYTES: usize = 65_536;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const STREAM_CHUNK_BYTES: usize = 65_536;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct HeadlessOptions {
    pub config_path: PathBuf,
    pub listen_addr: String,
    pub data_dir: Option<PathBuf>,
    pub media_dir: Option<PathBuf>,
    pub news_db: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct RuntimePaths {
    pub data_dir: PathBuf,
    pub media_dir: PathBuf,
    pub evidence_dir: PathBuf,
    pub news_db: PathBuf,
    pub public_url: String,
    pub web_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SmtpNotifyConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub to: String,
    pub from_name: String,
    pub public_url: String,
    pub notify_all_success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub rel_path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified_epoch: u64,
    pub kind: String,
    pub ext: String,
}

/// 进程启动最早期从 `local.env` 加载可选环境变量（仅填未设置的变量，绝不覆盖外部显式注入值）。
pub fn load_local_env_file(path: &Path) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim().trim_matches('"').trim_matches('\'');
        if !key.is_empty() && env::var_os(key).is_none() {
            // SAFETY: invoked at process entry prior to worker thread creation.
            unsafe { env::set_var(key, val) };
        }
    }
}

pub fn resolve_runtime_paths(opts: &HeadlessOptions, runs_root: &Path) -> RuntimePaths {
    let base_name = runs_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("runs");
    let default_data = runs_root.with_file_name(format!("{base_name}-data"));
    let data_dir = opts
        .data_dir
        .clone()
        .or_else(|| env::var_os("CF_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from))
        .unwrap_or(default_data);

    let media_dir = opts
        .media_dir
        .clone()
        .or_else(|| env::var_os("CF_MEDIA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from))
        .or_else(|| env::var_os("CF_OUTPUT_DIR").filter(|v| !v.is_empty()).map(PathBuf::from))
        .unwrap_or_else(|| data_dir.join("media"));

    let evidence_dir = env::var_os("CF_EVIDENCE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("evidence"));

    let news_db = opts
        .news_db
        .clone()
        .or_else(|| env::var_os("CF_NEWS_DB").filter(|v| !v.is_empty()).map(PathBuf::from))
        .unwrap_or_else(|| data_dir.join("news.db"));

    let public_url = env::var("CF_PUBLIC_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("http://{}", opts.listen_addr));

    let web_token = env::var("CF_WEB_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let _ = fs::create_dir_all(&data_dir);
    let _ = fs::create_dir_all(&media_dir);
    let _ = fs::create_dir_all(&evidence_dir);

    RuntimePaths {
        data_dir,
        media_dir,
        evidence_dir,
        news_db,
        public_url,
        web_token,
    }
}

impl SmtpNotifyConfig {
    pub fn from_env(public_url: &str) -> Option<Self> {
        let user = sanitize_header_token(&env::var("CF_SMTP_USER").ok()?);
        let pass = sanitize_header_token(&env::var("CF_SMTP_PASS").ok()?);
        if user.is_empty() || pass.is_empty() {
            return None;
        }
        let host = env::var("CF_SMTP_HOST")
            .ok()
            .map(|s| sanitize_header_token(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "smtp.qq.com".to_owned());
        let port = env::var("CF_SMTP_PORT")
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .filter(|&p| p > 0)
            .unwrap_or(465);
        let to = env::var("CF_NOTIFY_TO")
            .ok()
            .map(|s| sanitize_header_token(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| user.clone());
        let from_name = env::var("CF_NOTIFY_FROM_NAME")
            .ok()
            .map(|s| sanitize_header_token(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "CF-Relay 运行台".to_owned());
        let notify_all_success = env::var("CF_NOTIFY_ALL_SUCCESS")
            .ok()
            .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        Some(Self {
            host,
            port,
            user,
            pass,
            to,
            from_name,
            public_url: public_url.to_owned(),
            notify_all_success,
        })
    }
}

pub fn sanitize_header_token(input: &str) -> String {
    input
        .chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn curl_escape_strict(value: &str) -> Result<String, String> {
    if value.contains('\r') || value.contains('\n') || value.contains('\0') {
        return Err("配置值包含非法换行或空字符".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 构造 RFC 5322 + RFC 2047 UTF-8 邮件正文（中文标题在 QQ 邮箱与微信提醒中无乱码）。
pub fn build_mime_message(
    from_name: &str,
    from_addr: &str,
    to_addr: &str,
    subject: &str,
    body_text: &str,
) -> String {
    let safe_from = sanitize_header_token(from_addr);
    let safe_to = sanitize_header_token(to_addr);
    let safe_name = sanitize_header_token(from_name);
    let safe_subject = sanitize_header_token(subject);
    let encoded_name = format!("=?UTF-8?B?{}?=", base64_encode(safe_name.as_bytes()));
    let encoded_subject = format!("=?UTF-8?B?{}?=", base64_encode(safe_subject.as_bytes()));
    let body_b64 = base64_encode(body_text.as_bytes());
    let mut wrapped = String::with_capacity(body_b64.len() + body_b64.len() / 76 * 2 + 4);
    for chunk in body_b64.as_bytes().chunks(76) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            wrapped.push_str(line);
            wrapped.push_str("\r\n");
        }
    }
    format!(
        "From: {encoded_name} <{safe_from}>\r\n\
         To: <{safe_to}>\r\n\
         Subject: {encoded_subject}\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=UTF-8\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         {wrapped}"
    )
}

/// 通过本机 curl SMTPS（465 隐式 TLS / 587 STARTTLS）发送 QQ 邮箱通知；授权码仅走 stdin `-K -`，绝不进命令行或磁盘。
pub fn send_smtp_email(
    cfg: &SmtpNotifyConfig,
    subject: &str,
    body_text: &str,
) -> Result<(), String> {
    let scheme = if cfg.port == 465 { "smtps" } else { "smtp" };
    let url = format!("{scheme}://{}:{}", cfg.host, cfg.port);
    let mime = build_mime_message(&cfg.from_name, &cfg.user, &cfg.to, subject, body_text);

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let eml_path = env::temp_dir().join(format!("cf-relay-mail-{pid}-{seq}.eml"));
    fs::write(&eml_path, mime.as_bytes()).map_err(|e| format!("写入临时邮件正文失败：{e}"))?;

    struct RemoveGuard(PathBuf);
    impl Drop for RemoveGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = RemoveGuard(eml_path.clone());

    let mut curl_cfg = String::new();
    curl_cfg.push_str(&format!("url = \"{}\"\n", curl_escape_strict(&url)?));
    curl_cfg.push_str("ssl-reqd\n");
    curl_cfg.push_str("max-time = 25\n");
    curl_cfg.push_str(&format!(
        "user = \"{}:{}\"\n",
        curl_escape_strict(&cfg.user)?,
        curl_escape_strict(&cfg.pass)?
    ));
    curl_cfg.push_str(&format!("mail-from = \"{}\"\n", curl_escape_strict(&cfg.user)?));
    curl_cfg.push_str(&format!("mail-rcpt = \"{}\"\n", curl_escape_strict(&cfg.to)?));
    curl_cfg.push_str(&format!(
        "upload-file = \"{}\"\n",
        curl_escape_strict(&eml_path.to_string_lossy())?
    ));

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    cmd.args(["-sS", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 {curl_bin} 发送邮件失败：{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_cfg.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待邮件发送响应失败：{e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("SMTP 发送失败：{}", err.trim()));
    }
    Ok(())
}

/// 判断是否应发送邮件提醒：失败/未知/待确认必发（排除纯管家聊天/已读/调度修改等交互事件防刷屏）；
/// 成功时若开启全量通知或产出含视频/成片路径也发。
pub fn should_notify_instance_event(
    cfg: &SmtpNotifyConfig,
    status: &str,
    inst_status: &str,
    has_media_output: bool,
) -> bool {
    if matches!(
        status,
        "steward_reply"
            | "steward_denied"
            | "steward_proposed"
            | "briefing_ack"
            | "trigger_updated"
            | "hot_update"
            | "budget_updated"
            | "watchdog_updated"
            | "release_activated"
    ) {
        return false;
    }
    if matches!(
        status,
        "failed" | "unknown" | "budget_warn" | "budget_paused" | "budget_alert" | "release_rolled_back"
    ) || inst_status == "needs_attention"
    {
        return true;
    }
    if status == "succeeded" && (cfg.notify_all_success || has_media_output) {
        return true;
    }
    false
}

/// 将 R4d 生成的结构化值班诊断简报 JSON 格式化为 QQ 邮箱纯文本段落（供 B6 告警邮件直接复用）。
pub fn format_briefing_email_section(briefing: &Value) -> Option<String> {
    if !briefing.is_object() {
        return None;
    }
    let summary = briefing.get("summary").and_then(Value::as_str)?.trim();
    if summary.is_empty() {
        return None;
    }
    let severity = briefing
        .get("severity")
        .and_then(Value::as_str)
        .unwrap_or("info");
    let error_code = briefing
        .get("error_code")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let trigger_event = briefing
        .get("trigger_event")
        .and_then(Value::as_str)
        .unwrap_or("round_failed");
    let attempts = briefing
        .get("attempts_used")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let recommended = briefing
        .get("recommended_action")
        .and_then(Value::as_str)
        .unwrap_or("");
    let boundary = briefing
        .get("fallback_boundary_note")
        .and_then(Value::as_str)
        .unwrap_or("");
    let detail_line = if trigger_event == "missed_threshold" {
        format!("触发事件：离线漏跑达确认阈值（{error_code}）")
    } else {
        let retries = attempts.saturating_sub(1);
        if retries == 0 {
            format!("错误码：{error_code}（尝试 {attempts} 次，未触发自动重试）")
        } else {
            format!("错误码：{error_code}（共尝试 {attempts} 次，其中自动重试 {retries} 次）")
        }
    };
    Some(format!(
        "【实例管家值班诊断简报 · {severity}】\n\
         {detail_line}\n\
         诊断结论：{summary}\n\
         处理建议：{recommended}\n\
         安全边界：{boundary}"
    ))
}

// ==================== HTTP/1.1 极薄解析与写出 ====================

pub fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &raw[i + 1..i + 3];
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse_query_string(qs: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for pair in qs.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

pub fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpRequest>, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    let n = reader.read_line(&mut request_line).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    let trimmed = request_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed.split_whitespace();
    let method = parts.next().ok_or("缺少 HTTP 方法")?.to_ascii_uppercase();
    let raw_target = parts.next().ok_or("缺少请求路径")?.to_owned();

    let (raw_path, raw_qs) = raw_target.split_once('?').unwrap_or((&raw_target, ""));
    let path = percent_decode(raw_path);
    let query = parse_query_string(raw_qs);

    let mut headers = BTreeMap::new();
    let mut header_bytes = request_line.len();
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        header_bytes += read;
        if header_bytes > MAX_HEADER_BYTES {
            return Err("请求头超出 64 KiB 限制".into());
        }
        let clean = line.trim_end_matches(['\r', '\n']);
        if clean.is_empty() {
            break;
        }
        if let Some((k, v)) = clean.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY_BYTES {
        return Err("请求体超出 4 MiB 限制".into());
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body).map_err(|e| format!("读取请求体失败：{e}"))?;
    }

    Ok(Some(HttpRequest {
        method,
        path,
        query,
        headers,
        body,
    }))
}

pub fn check_web_token(req: &HttpRequest, expected: Option<&str>) -> bool {
    let Some(secret) = expected.filter(|s| !s.is_empty()) else {
        return true;
    };
    if let Some(auth) = req.headers.get("authorization") {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            if tok.trim() == secret {
                return true;
            }
        }
    }
    if req.headers.get("x-cf-token").is_some_and(|v| v == secret) {
        return true;
    }
    if req.query.get("token").is_some_and(|v| v == secret) {
        return true;
    }
    if let Some(cookie) = req.headers.get("cookie") {
        for part in cookie.split(';') {
            if let Some((k, v)) = part.trim().split_once('=') {
                if k.trim() == "cf_token" && v.trim() == secret {
                    return true;
                }
            }
        }
    }
    false
}

pub fn write_http_response(
    stream: &mut TcpStream,
    status_code: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status_code} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Connection: close\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    Ok(())
}

pub fn write_json_response(stream: &mut TcpStream, status_code: u16, payload: &Value) -> std::io::Result<()> {
    let reason = match status_code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    let bytes = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    write_http_response(
        stream,
        status_code,
        reason,
        "application/json; charset=utf-8",
        &bytes,
        &[("Cache-Control", "no-store")],
    )
}

pub fn write_sse_headers(stream: &mut TcpStream) -> std::io::Result<()> {
    let head = "HTTP/1.1 200 OK\r\n\
                Content-Type: text/event-stream; charset=utf-8\r\n\
                Cache-Control: no-cache\r\n\
                Connection: keep-alive\r\n\
                X-Accel-Buffering: no\r\n\r\n\
                : connected\n\n";
    stream.write_all(head.as_bytes())?;
    stream.flush()
}

pub fn write_sse_event(stream: &mut TcpStream, event: &str, data: &Value) -> std::io::Result<()> {
    let json_line = serde_json::to_string(data).unwrap_or_else(|_| "{}".into());
    let frame = format!("event: {event}\ndata: {json_line}\n\n");
    stream.write_all(frame.as_bytes())?;
    stream.flush()
}

pub fn guess_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("ttf" | "ttc" | "otf") => "font/ttf",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("md" | "txt" | "srt" | "log") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        end_s.parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end).then_some((start, end))
}

/// 支持 HTTP Range 分片流式输出视频/图片/脚本，大视频内存占用恒定 64 KiB。
pub fn stream_file_response(
    stream: &mut TcpStream,
    file_path: &Path,
    range_header: Option<&str>,
    as_download: bool,
) -> std::io::Result<()> {
    stream_file_response_ext(stream, file_path, range_header, as_download, false, &[])
}

pub fn stream_file_response_ext(
    stream: &mut TcpStream,
    file_path: &Path,
    range_header: Option<&str>,
    as_download: bool,
    no_cache: bool,
    extra_headers: &[(&str, &str)],
) -> std::io::Result<()> {
    let mut file = File::open(file_path)?;
    let total = file.metadata()?.len();
    let ctype = guess_content_type(file_path);
    let fname = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(sanitize_header_token)
        .unwrap_or_else(|| "download.bin".into());
    let disp = if as_download {
        format!("attachment; filename=\"{}\"", fname.replace('"', "_"))
    } else {
        "inline".into()
    };

    let (status, reason, start, end) = if let Some(rh) = range_header {
        if let Some((s, e)) = parse_byte_range(rh, total) {
            (206u16, "Partial Content", s, e)
        } else {
            let head = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(head.as_bytes())?;
            return stream.flush();
        }
    } else {
        (200u16, "OK", 0, total.saturating_sub(1))
    };

    let len = if total == 0 { 0 } else { end - start + 1 };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {ctype}\r\n\
         Content-Length: {len}\r\n\
         Accept-Ranges: bytes\r\n\
         Content-Disposition: {disp}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n"
    );
    if no_cache {
        head.push_str("Cache-Control: no-store, no-cache, must-revalidate\r\nPragma: no-cache\r\n");
    }
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if status == 206 {
        head.push_str(&format!("Content-Range: bytes {start}-{end}/{total}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;

    if len > 0 {
        file.seek(SeekFrom::Start(start))?;
        let mut remaining = len;
        let mut buf = [0u8; STREAM_CHUNK_BYTES];
        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            let n = file.read(&mut buf[..to_read])?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n])?;
            remaining -= n as u64;
        }
    }
    stream.flush()?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    Ok(())
}

// ==================== 成片库枚举与磁盘统计 ====================

fn classify_media_kind(ext: &str) -> Option<&'static str> {
    match ext {
        "mp4" | "webm" | "mov" => Some("video"),
        "png" | "jpg" | "jpeg" | "webp" => Some("image"),
        "mp3" | "wav" | "m4a" => Some("audio"),
        "md" | "txt" | "srt" | "json" => Some("text"),
        _ => None,
    }
}

pub fn list_media_files(media_dir: &Path, is_safe_rel: &dyn Fn(&str) -> bool) -> Value {
    let mut items: Vec<MediaItem> = Vec::new();
    let mut episodes: Vec<Value> = Vec::new();
    let mut total_bytes = 0u64;
    if media_dir.is_dir() {
        walk_media_dir(
            media_dir,
            media_dir,
            0,
            is_safe_rel,
            &mut items,
            &mut episodes,
            &mut total_bytes,
        );
    }
    items.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch).then_with(|| a.rel_path.cmp(&b.rel_path)));
    episodes.sort_by(|a, b| {
        let ta = a["created_epoch"].as_u64().unwrap_or(0);
        let tb = b["created_epoch"].as_u64().unwrap_or(0);
        tb.cmp(&ta)
    });
    let disk = query_disk_space(media_dir);
    json!({
        "media_dir": media_dir.to_string_lossy(),
        "count": items.len(),
        "artifact_count": episodes.len(),
        "episode_count": episodes.len(),
        "total_bytes": total_bytes,
        "disk": disk,
        "artifacts": episodes,
        "episodes": episodes,
        "items": items,
    })
}

/// 根据已装载卡带的公开声明（如数据库输出、采集字段或 `attached_vaults` 中的 `datastore` 声明），
/// 动态识别需要挂载扩展数据面板的卡带列表，避免运行台顶栏写死任何特定业务页面。
pub fn detect_mounted_extensions(
    cards: &[Value],
    news_db_path: &Path,
    card_flows: &BTreeMap<String, Value>,
) -> Vec<Value> {
    let datastore_cards: Vec<String> = cards
        .iter()
        .filter_map(|c| {
            let id = c["id"].as_str()?;
            let has_db_out = c["outputs"].as_array().is_some_and(|outs| {
                outs.iter().any(|o| {
                    let ptr = o["pointer"].as_str().unwrap_or("");
                    let lbl = o["label"].as_str().unwrap_or("");
                    ptr.ends_with("/db_path")
                        || ptr.ends_with("/sqlite_path")
                        || lbl.contains("数据库")
                })
            });
            let has_datastore_inputs = c["inputs"].as_array().is_some_and(|inps| {
                inps.iter().any(|i| {
                    matches!(
                        i["key"].as_str().unwrap_or(""),
                        "focus_keywords" | "capture_screenshots" | "deep_top_k"
                    )
                })
            });
            let has_datastore_vault = card_flows
                .get(id)
                .and_then(|f| f["attached_vaults"].as_array())
                .is_some_and(|vs| vs.iter().any(|v| v["kind"].as_str() == Some("datastore")));
            if has_db_out || has_datastore_inputs || has_datastore_vault {
                Some(id.to_owned())
            } else {
                None
            }
        })
        .collect();

    if datastore_cards.is_empty() {
        return Vec::new();
    }

    vec![json!({
        "id": "cartridge-datastore",
        "card_ids": datastore_cards,
        "label": "卡带数据面板",
        "kind": "faceted_records",
        "query_endpoint": "/api/news",
        "flag_endpoint": "/api/news/flag",
        "asset_prefix": "/api/evidence/file/",
        "db_exists": news_db_path.is_file(),
    })]
}

// ==================== 通用无生命周期外挂仓（Attached Vaults）发现、托管与状态持久化 ====================

pub fn is_safe_vault_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && !s.starts_with('_')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// 从 `runtime.json` 中解析所有已装载卡带的物理目录（仅读取卡带公开结构文件 `card.json` 与 `slots.json`）。
pub fn load_card_dirs_from_config(config_path: &Path) -> BTreeMap<String, PathBuf> {
    let mut dirs = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(config_path) else {
        return dirs;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return dirs;
    };
    let cfg_parent = config_path.parent().unwrap_or_else(|| Path::new("."));
    let cards_root = doc["cards_root"]
        .as_str()
        .map(|s| {
            let p = PathBuf::from(s);
            if p.is_absolute() { p } else { cfg_parent.join(p) }
        })
        .unwrap_or_else(|| cfg_parent.to_path_buf());

    if let Some(cards) = doc["cards"].as_array() {
        for c in cards {
            let Some(cid) = c["id"].as_str() else { continue };
            let Some(rel) = c["path"].as_str() else { continue };
            let card_json = {
                let p = PathBuf::from(rel);
                if p.is_absolute() { p } else { cards_root.join(p) }
            };
            if let Some(dir) = card_json.parent() {
                dirs.insert(cid.to_owned(), dir.to_path_buf());
            }
        }
    }
    dirs
}

fn vault_state_file_path(data_dir: &Path, card_id: &str, vault_id: &str) -> Result<PathBuf, String> {
    if !is_safe_vault_slug(card_id) || !is_safe_vault_slug(vault_id) {
        return Err("外挂仓标识不合法".into());
    }
    Ok(data_dir
        .join("vaults")
        .join(format!("{card_id}__{vault_id}.json")))
}

pub fn read_vault_state(data_dir: &Path, card_id: &str, vault_id: &str) -> Result<Value, String> {
    let path = vault_state_file_path(data_dir, card_id, vault_id)?;
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
            if !doc["items"].is_object() {
                doc["items"] = json!({});
            }
            return Ok(doc);
        }
    }
    Ok(json!({
        "schema": "relay.vault-state/1",
        "card_id": card_id,
        "vault_id": vault_id,
        "updated_at": 0,
        "items": {}
    }))
}

pub fn write_vault_state(
    data_dir: &Path,
    card_id: &str,
    vault_id: &str,
    patch: &Value,
) -> Result<Value, String> {
    let path = vault_state_file_path(data_dir, card_id, vault_id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建外挂仓状态目录失败：{e}"))?;
    }
    let mut doc = read_vault_state(data_dir, card_id, vault_id)?;
    let now = now_epoch_secs();
    if !doc["items"].is_object() {
        doc["items"] = json!({});
    }
    let items_map = doc["items"]
        .as_object_mut()
        .ok_or_else(|| "外挂仓状态格式损坏".to_owned())?;

    if let Some(item_id) = patch["id"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() <= 128) {
        let status = patch["status"].as_str().unwrap_or("pending").trim();
        let note = patch["note"].as_str().unwrap_or("").trim();
        let mut rec = json!({
            "status": status,
            "note": note,
            "updated_at": now,
        });
        if let Some(extra) = patch.get("meta").filter(|v| v.is_object()) {
            rec["meta"] = extra.clone();
        }
        items_map.insert(item_id.to_owned(), rec);
    } else if let Some(bulk) = patch["items"].as_object() {
        for (k, v) in bulk {
            if !k.is_empty() && k.len() <= 128 {
                items_map.insert(k.clone(), v.clone());
            }
        }
    } else {
        return Err("缺少可写入的 id 或 items 字段".into());
    }

    doc["schema"] = json!("relay.vault-state/1");
    doc["card_id"] = json!(card_id);
    doc["vault_id"] = json!(vault_id);
    doc["updated_at"] = json!(now);

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.tmp.{}.{seq}", std::process::id()));
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(&tmp, &bytes).map_err(|e| format!("写入外挂仓临时状态失败：{e}"))?;
    if fs::rename(&tmp, &path).is_err() {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(&path);
            if let Err(err) = fs::rename(&tmp, &path) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("持久化外挂仓状态失败：{err}"));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = fs::remove_file(&tmp);
            return Err("持久化外挂仓状态失败".into());
        }
    }
    Ok(doc)
}

pub fn summarize_vault_state(state_doc: &Value) -> Value {
    let mut approved = 0u64;
    let mut needs_tweak = 0u64;
    let mut total_tracked = 0u64;
    if let Some(map) = state_doc["items"].as_object() {
        for val in map.values() {
            total_tracked += 1;
            match val["status"].as_str().unwrap_or("") {
                "approved" => approved += 1,
                "needs_tweak" => needs_tweak += 1,
                _ => {}
            }
        }
    }
    json!({
        "approved": approved,
        "needs_tweak": needs_tweak,
        "total_tracked": total_tracked,
        "updated_at": state_doc["updated_at"].as_u64().unwrap_or(0)
    })
}

fn strip_asset_dir_prefix<'a>(entry: &'a str, asset_dir: &str) -> &'a str {
    let clean_entry = entry.trim().trim_start_matches("./").trim_start_matches('/');
    let clean_dir = asset_dir.trim().trim_start_matches("./").trim_matches('/');
    if !clean_dir.is_empty() {
        if let Some(rest) = clean_entry.strip_prefix(clean_dir) {
            return rest.trim_start_matches('/');
        }
    }
    clean_entry
}

/// 扫描每个已装载卡带的实线主流程（`card.json.steps` + `slots.json.steps`）
/// 以及挂在步骤下的虚线无生命周期松管外挂仓（`slots.json.attached_vaults`）。
pub fn discover_card_flows(
    card_dirs: &BTreeMap<String, PathBuf>,
    data_dir: &Path,
) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for (card_id, card_dir) in card_dirs {
        let card_doc: Value = fs::read_to_string(card_dir.join("card.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);
        let slots_doc: Value = fs::read_to_string(card_dir.join("slots.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);

        let slot_steps = slots_doc["steps"].as_object();
        let steps: Vec<Value> = card_doc["steps"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .map(|(idx, st)| {
                        let sid = st["id"].as_str().unwrap_or("");
                        let slot_info = slot_steps.and_then(|m| m.get(sid));
                        let freedom = slot_info
                            .and_then(|x| x["freedom"].as_str())
                            .unwrap_or("locked");
                        let desc = st["description"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| slot_info.and_then(|x| x["description"].as_str()))
                            .unwrap_or("");
                        json!({
                            "index": idx + 1,
                            "id": sid,
                            "tool": st["tool"],
                            "timeout_ms": st["timeout_ms"],
                            "freedom": freedom,
                            "description": desc,
                            "editable_fields": slot_info.and_then(|x| x.get("editable_fields")).cloned().unwrap_or_else(|| json!([])),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut attached_vaults = Vec::new();
        if let Some(arr) = slots_doc["attached_vaults"].as_array() {
            for v in arr {
                let Some(vid) = v["id"].as_str().filter(|s| is_safe_vault_slug(s)) else {
                    continue;
                };
                let kind = v["kind"].as_str().unwrap_or("workbench");
                let mut item = json!({
                    "id": vid,
                    "attached_to_step": v["attached_to_step"].as_str().unwrap_or(""),
                    "title": v["title"].as_str().unwrap_or(vid),
                    "kind": kind,
                    "lifecycle": v["lifecycle"].as_str().unwrap_or("stateless"),
                    "governance": v["governance"].as_str().unwrap_or("loose"),
                    "description": v["description"].as_str().unwrap_or(""),
                    "capabilities": v.get("capabilities").cloned().unwrap_or_else(|| json!([])),
                });
                if kind == "workbench" {
                    let asset_dir = v["asset_dir"].as_str().unwrap_or("");
                    let entry = v["entry"].as_str().unwrap_or("");
                    if !asset_dir.is_empty() && !entry.is_empty() {
                        let entry_rel = strip_asset_dir_prefix(entry, asset_dir);
                        item["asset_dir"] = json!(asset_dir);
                        item["entry"] = json!(entry);
                        item["workbench_url"] =
                            json!(format!("/api/vault/{card_id}/{vid}/assets/{entry_rel}"));
                        item["state_url"] = json!(format!("/api/vault/{card_id}/{vid}/state"));
                        if let Ok(st_doc) = read_vault_state(data_dir, card_id, vid) {
                            item["state_summary"] = summarize_vault_state(&st_doc);
                        }
                    }
                } else if kind == "datastore" {
                    item["extension_id"] = json!("cartridge-datastore");
                }
                attached_vaults.push(item);
            }
        }

        out.insert(
            card_id.clone(),
            json!({
                "card_id": card_id,
                "title": card_doc["title"].as_str().unwrap_or(card_id),
                "steps": steps,
                "attached_vaults": attached_vaults,
            }),
        );
    }
    out
}

pub fn find_declared_workbench_vault(
    card_dirs: &BTreeMap<String, PathBuf>,
    card_id: &str,
    vault_id: &str,
) -> Result<(PathBuf, String), String> {
    if !is_safe_vault_slug(card_id) || !is_safe_vault_slug(vault_id) {
        return Err("外挂仓标识不合法".into());
    }
    let card_dir = card_dirs
        .get(card_id)
        .ok_or_else(|| "未找到对应卡带".to_owned())?;
    let slots_raw = fs::read_to_string(card_dir.join("slots.json"))
        .map_err(|_| "该卡带未声明外挂仓".to_owned())?;
    let slots_doc: Value =
        serde_json::from_str(&slots_raw).map_err(|_| "slots.json 格式无效".to_owned())?;
    let arr = slots_doc["attached_vaults"]
        .as_array()
        .ok_or_else(|| "该卡带未声明外挂仓".to_owned())?;
    for v in arr {
        if v["id"].as_str() == Some(vault_id) && v["kind"].as_str() == Some("workbench") {
            let asset_dir = v["asset_dir"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "外挂仓缺少 asset_dir 声明".to_owned())?;
            return Ok((card_dir.clone(), asset_dir.to_owned()));
        }
    }
    Err("未找到声明的 workbench 外挂仓".into())
}

pub fn resolve_vault_asset(
    card_dirs: &BTreeMap<String, PathBuf>,
    card_id: &str,
    vault_id: &str,
    rel_path: &str,
    is_safe_rel: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    let (card_dir, asset_dir) = find_declared_workbench_vault(card_dirs, card_id, vault_id)?;
    if !is_safe_rel(&asset_dir) {
        return Err("外挂仓资源目录声明不安全".into());
    }
    let vault_root = card_dir.join(&asset_dir);
    let clean_rel = strip_asset_dir_prefix(rel_path, &asset_dir);
    resolve_safe_media_file(&vault_root, clean_rel, is_safe_rel)
}

/// 受限只读数据目录桥接：供声明过的 workbench 外挂仓读取 `data_dir` 下的证据/素材/剧本文件，
/// 严禁越出目录或读取 `vaults/` 与隐藏文件。
pub fn resolve_vault_data_file(
    card_dirs: &BTreeMap<String, PathBuf>,
    data_dir: &Path,
    card_id: &str,
    vault_id: &str,
    rel_path: &str,
    is_safe_rel: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    let _ = find_declared_workbench_vault(card_dirs, card_id, vault_id)?;
    let clean = rel_path.trim_start_matches('/');
    if clean.is_empty()
        || clean.starts_with('.')
        || clean.starts_with("vaults/")
        || clean == "vaults"
        || clean.ends_with(".env")
        || clean.contains("/.")
    {
        return Err("拒绝访问受保护的数据文件".into());
    }
    resolve_safe_media_file(data_dir, clean, is_safe_rel)
}

/// 受限系统字体白名单：供外挂仓工作台离线加载高清中英文字体，杜绝任意系统路径读取。
pub fn resolve_system_font(font_key: &str) -> Option<PathBuf> {
    let candidates: &[&str] = match font_key {
        "noto" => &[
            r"C:\Windows\Fonts\NotoSansSC-VF.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Bold.ttc",
        ],
        "bahn" => &[
            r"C:\Windows\Fonts\bahnschrift.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ],
        "mono" => &[
            r"C:\Windows\Fonts\consolab.ttf",
            r"C:\Windows\Fonts\lucon.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ],
        _ => return None,
    };
    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

fn walk_media_dir(
    root: &Path,
    cur: &Path,
    depth: usize,
    is_safe_rel: &dyn Fn(&str) -> bool,
    out: &mut Vec<MediaItem>,
    episodes: &mut Vec<Value>,
    total_bytes: &mut u64,
) {
    if depth > 3 || out.len() >= 300 {
        return;
    }
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if meta.is_dir() {
            walk_media_dir(root, &path, depth + 1, is_safe_rel, out, episodes, total_bytes);
        } else if meta.is_file() {
            if name.ends_with(".meta.json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
                        if matches!(
                            doc["schema"].as_str(),
                            Some("relay.episode-provenance/1" | "relay.artifact-provenance/1")
                        ) {
                            // Enrich primary artifact file size if present
                            if let Some(vname) = doc["files"]["video"]
                                .as_str()
                                .or_else(|| doc["files"]["primary"].as_str())
                            {
                                if let Ok(vm) = fs::metadata(root.join(vname)) {
                                    doc["video_size_bytes"] = json!(vm.len());
                                }
                            }
                            episodes.push(doc);
                        }
                    }
                }
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let Some(kind) = classify_media_kind(&ext) else {
                continue;
            };
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel_posix = rel.to_string_lossy().replace('\\', "/");
            if !is_safe_rel(&rel_posix) {
                continue;
            }
            let modified_epoch = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            *total_bytes = total_bytes.saturating_add(meta.len());
            out.push(MediaItem {
                rel_path: rel_posix,
                name,
                size_bytes: meta.len(),
                modified_epoch,
                kind: kind.to_owned(),
                ext,
            });
        }
    }
}

pub fn resolve_safe_media_file(
    media_dir: &Path,
    rel_path: &str,
    is_safe_rel: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_rel(rel_path) {
        return Err("媒体路径不合法".into());
    }
    let root_canon = media_dir
        .canonicalize()
        .map_err(|_| "媒体目录不可用".to_owned())?;
    let target = media_dir.join(rel_path);
    let sym_meta = fs::symlink_metadata(&target).map_err(|_| "文件不存在".to_owned())?;
    if sym_meta.file_type().is_symlink() || !sym_meta.is_file() {
        return Err("目标不是普通文件".into());
    }
    let canon = target.canonicalize().map_err(|_| "文件不可读取".to_owned())?;
    if !canon.starts_with(&root_canon) {
        return Err("拒绝越出媒体目录的文件访问".into());
    }
    Ok(canon)
}

fn query_disk_space(path: &Path) -> Value {
    #[cfg(unix)]
    {
        if let Ok(out) = Command::new("df")
            .args(["-Pk", &path.to_string_lossy()])
            .output()
        {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = txt.lines().nth(1) {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 5 {
                        let total_kb = cols[1].parse::<u64>().unwrap_or(0);
                        let used_kb = cols[2].parse::<u64>().unwrap_or(0);
                        let avail_kb = cols[3].parse::<u64>().unwrap_or(0);
                        return json!({
                            "total_bytes": total_kb * 1024,
                            "used_bytes": used_kb * 1024,
                            "available_bytes": avail_kb * 1024,
                            "use_percent": cols[4]
                        });
                    }
                }
            }
        }
    }
    let _ = path;
    Value::Null
}

// ==================== SQLite 专属新闻库桥接（零 Rust 依赖，复用 Python 3 sqlite3） ====================

const NEWS_BRIDGE_PY: &str = r#"
import json, sqlite3, sys, time
from pathlib import Path

req = json.loads((sys.stdin.buffer.read().decode("utf-8") or "{}"))
db_path = Path(req["db_path"]).expanduser()
db_path.parent.mkdir(parents=True, exist_ok=True)
conn = None
last_err = None
for _attempt in range(4):
    try:
        conn = sqlite3.connect(str(db_path), timeout=15.0)
        break
    except sqlite3.OperationalError as e:
        last_err = e
        time.sleep(0.25)
if conn is None:
    raise last_err
conn.row_factory = sqlite3.Row
conn.execute("PRAGMA busy_timeout=10000;")

action = req.get("action", "query")

def ensure_tables():
    conn.execute("PRAGMA journal_mode=WAL;")
    conn.execute("""
    CREATE TABLE IF NOT EXISTS news_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        url_hash TEXT UNIQUE NOT NULL,
        url TEXT NOT NULL,
        title TEXT NOT NULL,
        source TEXT NOT NULL,
        category TEXT DEFAULT 'general',
        summary TEXT DEFAULT '',
        content TEXT DEFAULT '',
        published_at INTEGER DEFAULT 0,
        fetched_at INTEGER NOT NULL,
        score REAL DEFAULT 0.0,
        editorial_flag TEXT DEFAULT 'normal',
        used_in_video TEXT DEFAULT ''
    )
    """)
    existing_cols = {r[1] for r in conn.execute("PRAGMA table_info(news_items)").fetchall()}
    for col, ddl in (
        ("canonical_url", "TEXT DEFAULT ''"),
        ("cluster_id", "TEXT DEFAULT ''"),
        ("zh_title", "TEXT DEFAULT ''"),
        ("key_takeaway", "TEXT DEFAULT ''"),
        ("tags_json", "TEXT DEFAULT '[]'"),
        ("primary_source_url", "TEXT DEFAULT ''"),
        ("primary_source_type", "TEXT DEFAULT ''"),
    ):
        if col not in existing_cols:
            conn.execute(f"ALTER TABLE news_items ADD COLUMN {col} {ddl}")

    conn.execute("""
    CREATE TABLE IF NOT EXISTS story_clusters (
        cluster_id TEXT PRIMARY KEY,
        headline TEXT NOT NULL,
        zh_headline TEXT DEFAULT '',
        summary TEXT DEFAULT '',
        key_takeaway TEXT DEFAULT '',
        primary_source_url TEXT NOT NULL,
        primary_source_type TEXT DEFAULT 'article',
        primary_source_name TEXT DEFAULT '',
        category TEXT DEFAULT 'ai',
        tags_json TEXT DEFAULT '[]',
        mention_count INTEGER DEFAULT 1,
        community_score REAL DEFAULT 0.0,
        heat_score REAL DEFAULT 0.0,
        sources_json TEXT DEFAULT '[]',
        entity_tokens_json TEXT DEFAULT '[]',
        hn_id TEXT DEFAULT '',
        evidence_status TEXT DEFAULT 'pending',
        enrich_status TEXT DEFAULT 'pending',
        editorial_flag TEXT DEFAULT 'normal',
        used_in_video TEXT DEFAULT '',
        first_seen_at INTEGER NOT NULL,
        last_seen_at INTEGER NOT NULL
    )
    """)
    conn.execute("""
    CREATE TABLE IF NOT EXISTS evidence_quotes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        cluster_id TEXT NOT NULL,
        quote_hash TEXT UNIQUE NOT NULL,
        speaker TEXT NOT NULL,
        role_or_channel TEXT DEFAULT '',
        quote_text TEXT NOT NULL,
        zh_translation TEXT DEFAULT '',
        permalink TEXT DEFAULT '',
        score INTEGER DEFAULT 0,
        created_at INTEGER NOT NULL
    )
    """)
    conn.execute("""
    CREATE TABLE IF NOT EXISTS evidence_assets (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        cluster_id TEXT NOT NULL,
        asset_hash TEXT UNIQUE NOT NULL,
        asset_type TEXT NOT NULL,
        local_rel_path TEXT NOT NULL,
        width INTEGER DEFAULT 0,
        height INTEGER DEFAULT 0,
        caption TEXT DEFAULT '',
        source_url TEXT DEFAULT '',
        created_at INTEGER NOT NULL
    )
    """)
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_fetched ON news_items(fetched_at DESC)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_flag ON news_items(editorial_flag)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_used ON news_items(used_in_video)")
    conn.commit()

existing_tables = {
    r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()
}
if action != "query" or not {"news_items", "story_clusters", "evidence_quotes", "evidence_assets"}.issubset(existing_tables):
    ensure_tables()
else:
    cols_now = {r[1] for r in conn.execute("PRAGMA table_info(news_items)").fetchall()}
    if not {"zh_title", "cluster_id", "primary_source_url", "key_takeaway"}.issubset(cols_now):
        ensure_tables()
if action == "query":
    q = (req.get("q") or "").strip()
    source = (req.get("source") or "").strip()
    flag = (req.get("flag") or "").strip()
    origin_type = (req.get("origin_type") or "").strip()
    evidence = (req.get("evidence") or "").strip()
    used_filter = (req.get("used") or "").strip()
    sort_by = (req.get("sort") or "heat").strip()
    unused_only = bool(req.get("unused_only", False))
    limit = max(1, min(int(req.get("limit", 80)), 200))
    where, params = [], []
    if q:
        like = f"%{q}%"
        where.append("(n.title LIKE ? OR n.zh_title LIKE ? OR n.summary LIKE ? OR n.key_takeaway LIKE ? OR n.source LIKE ? OR n.category LIKE ?)")
        params.extend([like, like, like, like, like, like])
    if source:
        where.append("n.source = ?")
        params.append(source)
    if flag in ("normal", "pinned", "ignored"):
        where.append("n.editorial_flag = ?")
        params.append(flag)
    if origin_type:
        where.append("COALESCE(NULLIF(c.primary_source_type, ''), NULLIF(n.primary_source_type, ''), 'article') = ?")
        params.append(origin_type)
    if evidence == "full":
        where.append("c.evidence_status IN ('done', 'partial_gated')")
    elif evidence == "with_quotes":
        where.append("EXISTS (SELECT 1 FROM evidence_quotes eq WHERE eq.cluster_id = n.cluster_id)")
    elif evidence == "with_assets":
        where.append("EXISTS (SELECT 1 FROM evidence_assets ea WHERE ea.cluster_id = n.cluster_id)")
    if unused_only or used_filter == "unused":
        where.append("(n.used_in_video IS NULL OR n.used_in_video = '')")
    elif used_filter == "used":
        where.append("(n.used_in_video IS NOT NULL AND n.used_in_video != '')")

    order_clauses = {
        "latest": "n.fetched_at DESC, n.id DESC",
        "quotes": "quote_cnt DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "assets": "asset_cnt DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "mentions": "COALESCE(c.mention_count, 1) DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "heat": "CASE n.editorial_flag WHEN 'pinned' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, CASE WHEN c.evidence_status IN ('done', 'partial_gated') THEN 0 ELSE 1 END, COALESCE(c.heat_score, n.score) DESC, n.fetched_at DESC, n.id DESC",
    }
    order_sql = order_clauses.get(sort_by, order_clauses["heat"])
    sql_where = (" WHERE " + " AND ".join(where)) if where else ""
    rows = conn.execute(
        f"""SELECT n.id, n.url_hash, n.url, n.title, n.zh_title, n.source, n.category,
                   n.summary, n.key_takeaway, n.published_at, n.fetched_at, n.score,
                   n.editorial_flag, n.used_in_video, n.cluster_id,
                   COALESCE(NULLIF(c.primary_source_url, ''), NULLIF(n.primary_source_url, ''), n.url) AS primary_source_url,
                   COALESCE(NULLIF(c.primary_source_type, ''), NULLIF(n.primary_source_type, ''), 'article') AS primary_source_type,
                   COALESCE(c.mention_count, 1) AS mention_count,
                   COALESCE(c.heat_score, n.score) AS heat_score,
                   COALESCE(c.evidence_status, 'none') AS evidence_status,
                   COALESCE(c.sources_json, '[]') AS cluster_sources_json,
                   (SELECT COUNT(*) FROM evidence_quotes eq WHERE eq.cluster_id = n.cluster_id) AS quote_cnt,
                   (SELECT COUNT(*) FROM evidence_assets ea WHERE ea.cluster_id = n.cluster_id) AS asset_cnt
            FROM news_items n
            LEFT JOIN story_clusters c ON c.cluster_id = n.cluster_id
            {sql_where}
            GROUP BY CASE WHEN n.cluster_id IS NOT NULL AND n.cluster_id != '' THEN n.cluster_id ELSE 'item-' || n.id END
            ORDER BY {order_sql}
            LIMIT ?""",
        params + [limit]
    ).fetchall()

    items_out = []
    cids = list({r["cluster_id"] for r in rows if r["cluster_id"]})
    quotes_by_cid = {}
    assets_by_cid = {}
    if cids:
        ph = ",".join("?" for _ in cids)
        for qr in conn.execute(
            f"SELECT id, cluster_id, speaker, role_or_channel, quote_text, zh_translation, permalink, score FROM evidence_quotes WHERE cluster_id IN ({ph}) ORDER BY score DESC, id ASC",
            cids,
        ).fetchall():
            quotes_by_cid.setdefault(qr["cluster_id"], []).append(dict(qr))
        for ar in conn.execute(
            f"SELECT id, cluster_id, asset_type, local_rel_path, width, height, caption, source_url FROM evidence_assets WHERE cluster_id IN ({ph}) ORDER BY CASE asset_type WHEN 'screenshot' THEN 0 WHEN 'figure' THEN 1 ELSE 2 END, id ASC",
            cids,
        ).fetchall():
            assets_by_cid.setdefault(ar["cluster_id"], []).append(dict(ar))

    for r in rows:
        d = dict(r)
        cid = d.get("cluster_id") or ""
        try:
            d["cluster_sources"] = json.loads(d.pop("cluster_sources_json", "[]") or "[]")
        except Exception:
            d["cluster_sources"] = []
        d["quotes"] = quotes_by_cid.get(cid, [])[:5]
        d["assets"] = assets_by_cid.get(cid, [])[:4]
        items_out.append(d)

    total = conn.execute("SELECT COUNT(*) FROM news_items").fetchone()[0]
    pinned = conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='pinned'").fetchone()[0]
    ignored = conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='ignored'").fetchone()[0]
    unused = conn.execute("SELECT COUNT(*) FROM news_items WHERE (used_in_video IS NULL OR used_in_video='') AND editorial_flag!='ignored'").fetchone()[0]
    used_cnt = conn.execute("SELECT COUNT(*) FROM news_items WHERE (used_in_video IS NOT NULL AND used_in_video!='')").fetchone()[0]
    clusters_total = conn.execute("SELECT COUNT(*) FROM story_clusters").fetchone()[0]
    quotes_total = conn.execute("SELECT COUNT(*) FROM evidence_quotes").fetchone()[0]
    assets_total = conn.execute("SELECT COUNT(*) FROM evidence_assets").fetchone()[0]
    ev_full = conn.execute("SELECT COUNT(*) FROM story_clusters WHERE evidence_status IN ('done','partial_gated')").fetchone()[0]
    ev_quotes = conn.execute("SELECT COUNT(DISTINCT cluster_id) FROM evidence_quotes").fetchone()[0]
    ev_assets = conn.execute("SELECT COUNT(DISTINCT cluster_id) FROM evidence_assets").fetchone()[0]
    by_origin = [
        {"key": r[0] or "article", "count": r[1]}
        for r in conn.execute("""
            SELECT COALESCE(NULLIF(c.primary_source_type,''), NULLIF(n.primary_source_type,''), 'article') AS otype,
                   COUNT(DISTINCT CASE WHEN n.cluster_id!='' THEN n.cluster_id ELSE 'item-'||n.id END) AS cnt
            FROM news_items n LEFT JOIN story_clusters c ON c.cluster_id = n.cluster_id
            GROUP BY otype ORDER BY cnt DESC
        """).fetchall()
    ]
    by_source = [
        {"key": r[0], "count": r[1]}
        for r in conn.execute("""
            SELECT source, COUNT(DISTINCT CASE WHEN cluster_id!='' THEN cluster_id ELSE 'item-'||id END) AS cnt
            FROM news_items GROUP BY source ORDER BY cnt DESC, source ASC
        """).fetchall()
    ]
    sources = [r["key"] for r in by_source]
    out = {
        "ok": True,
        "db_path": str(db_path),
        "total": total,
        "pinned_count": pinned,
        "unused_count": unused,
        "clusters_total": clusters_total,
        "quotes_total": quotes_total,
        "assets_total": assets_total,
        "sources": sources,
        "facets": {
            "by_flag": {
                "all": clusters_total or total,
                "pinned": pinned,
                "unused": unused,
                "used": used_cnt,
                "ignored": ignored,
            },
            "by_evidence": {
                "full": ev_full,
                "with_quotes": ev_quotes,
                "with_assets": ev_assets,
            },
            "by_origin": by_origin,
            "by_source": by_source,
        },
        "items": items_out,
    }
elif action == "flag":
    item_id = int(req["id"])
    new_flag = req.get("flag", "normal")
    if new_flag not in ("normal", "pinned", "ignored"):
        raise ValueError("flag 仅允许 normal / pinned / ignored")
    row = conn.execute("SELECT cluster_id FROM news_items WHERE id = ?", (item_id,)).fetchone()
    cur = conn.execute("UPDATE news_items SET editorial_flag = ? WHERE id = ?", (new_flag, item_id))
    if row and row["cluster_id"]:
        conn.execute("UPDATE story_clusters SET editorial_flag = ? WHERE cluster_id = ?", (new_flag, row["cluster_id"]))
    conn.commit()
    out = {"ok": cur.rowcount > 0, "id": item_id, "flag": new_flag}
elif action == "upsert":
    import hashlib
    items = req.get("items") or []
    inserted = 0
    now_ts = int(time.time())
    for it in items:
        url = (it.get("url") or "").strip()
        title = (it.get("title") or "").strip()
        source = (it.get("source") or "unknown").strip()
        if not url or not title:
            continue
        url_hash = hashlib.sha256(url.encode("utf-8")).hexdigest()
        cur = conn.execute(
            """INSERT OR IGNORE INTO news_items
               (url_hash, url, title, source, category, summary, content, published_at, fetched_at, score)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                url_hash, url, title, source,
                (it.get("category") or "general").strip(),
                (it.get("summary") or "").strip(),
                (it.get("content") or "").strip(),
                int(it.get("published_at") or now_ts),
                now_ts,
                float(it.get("score") or 0.0),
            )
        )
        if cur.rowcount > 0:
            inserted += 1
    conn.commit()
    total = conn.execute("SELECT COUNT(*) FROM news_items").fetchone()[0]
    out = {"ok": True, "inserted": inserted, "total": total}
else:
    out = {"ok": False, "error": f"unknown action {action}"}

sys.stdout.buffer.write(json.dumps(out, ensure_ascii=False).encode("utf-8"))
sys.stdout.buffer.flush()
"#;

fn find_python_bin() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

pub fn run_news_bridge(payload: &Value) -> Result<Value, String> {
    let py = env::var("CF_PYTHON_BIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| find_python_bin().to_owned());
    let mut cmd = Command::new(&py);
    cmd.args(["-B", "-c", NEWS_BRIDGE_PY])
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 Python ({py}) 访问新闻库失败：{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let _ = stdin.write_all(&bytes);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("等待新闻库响应失败：{e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("新闻库脚本执行失败：{}", err.trim()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("解析新闻库响应 JSON 失败：{e}"))
}

// ==================== 纯命令行 ctl 客户端（零额外依赖 HTTP/1.1） ====================

pub fn parse_http_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "ctl 仅直连本机/内网 http:// 地址（如 http://127.0.0.1:18420）".to_owned())?;
    let (host_port, base_path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (
            h.to_owned(),
            p.parse::<u16>().map_err(|_| "无效端口号".to_owned())?,
        ),
        None => (host_port.to_owned(), 80),
    };
    let prefix = if base_path.is_empty() {
        String::new()
    } else {
        format!("/{}", base_path.trim_end_matches('/'))
    };
    Ok((host, port, prefix))
}

pub fn http_client_json(
    base_url: &str,
    method: &str,
    path_and_query: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<(u16, Value), String> {
    let (host, port, prefix) = parse_http_url(base_url)?;
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("解析服务地址失败：{e}"))?
        .next()
        .ok_or_else(|| "无法解析服务地址".to_owned())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .map_err(|e| format!("无法连接 CF-Relay 无头服务（{base_url}）：{e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));

    let payload = body
        .map(|v| serde_json::to_vec(v).unwrap_or_default())
        .unwrap_or_default();
    let mut req = format!(
        "{method} {prefix}{path_and_query} HTTP/1.1\r\n\
         Host: {host}:{port}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n",
        payload.len()
    );
    if let Some(tok) = token.filter(|t| !t.is_empty()) {
        req.push_str(&format!("Authorization: Bearer {}\r\n", sanitize_header_token(tok)));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(&payload))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("发送请求失败：{e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("读取响应失败：{e}"))?;
    let text = String::from_utf8_lossy(&raw);
    let (head, resp_body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "收到非法的 HTTP 响应".to_owned())?;
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(500);
    let val = serde_json::from_str::<Value>(resp_body)
        .unwrap_or_else(|_| json!({"raw": resp_body.trim()}));
    Ok((status, val))
}

pub fn format_instances_table(list_resp: &Value) -> String {
    let Some(arr) = list_resp["instances"].as_array() else {
        return "（无法读取实例列表）".into();
    };
    if arr.is_empty() {
        return "当前暂无长期运行实例。".into();
    }
    let mut lines = vec![format!(
        "{:<24} {:<16} {:<14} {:>6} {:>6}  {}",
        "INSTANCE_ID", "NAME", "STATUS", "ROUNDS", "MEM", "TRIGGER / NOTICE"
    )];
    lines.push("-".repeat(96));
    for inst in arr {
        let id = inst["id"].as_str().unwrap_or("-");
        let name = inst["name"].as_str().unwrap_or("-");
        let status = inst["status"].as_str().unwrap_or("-");
        let rounds = inst["total_rounds"].as_u64().unwrap_or(0);
        let mem = inst["memory_count"].as_u64().unwrap_or(0);
        let trig = if inst["trigger"]["kind"].as_str() == Some("interval") {
            format!("每{}s", inst["trigger"]["interval_secs"].as_u64().unwrap_or(0))
        } else {
            "手动".into()
        };
        let hot = if inst["has_pending_hot_update"].as_bool() == Some(true) {
            " [待热更新]"
        } else {
            ""
        };
        let notice = inst["notice"].as_str().unwrap_or("");
        lines.push(format!(
            "{:<24} {:<16} {:<14} {:>6} {:>6}  {}{}{}",
            id,
            name.chars().take(14).collect::<String>(),
            status,
            rounds,
            mem,
            trig,
            hot,
            if notice.is_empty() {
                String::new()
            } else {
                format!(" | {}", notice.chars().take(36).collect::<String>())
            }
        ));
    }
    lines.join("\n")
}

/// 零外部依赖 Base64 解码器（供远程 `/api/deploy-release` 接收二进制或 UTF-8 卡带文件包）。
pub fn decode_base64_std(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("非法 Base64 字符".into()),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn format_usage_summary_text(resp: &Value) -> String {
    let u = resp.get("usage").unwrap_or(resp);
    let today = &u["today"];
    let d7 = &u["last_7d"];
    let fb = &u["fleet_budget"];
    let mut lines = vec![
        format!(
            "=== 资源燃料消耗概览（全局状态：{} · 预算占用 {:.1}%） ===",
            u["fleet_alert_level"].as_str().unwrap_or("ok"),
            u["fleet_pct_used"].as_f64().unwrap_or(0.0)
        ),
        format!(
            "今日：{} tokens（入 {} / 出 {}）· ${:.4} · {} 轮 · {} 次调用",
            today["total_tokens"].as_u64().unwrap_or(0),
            today["input_tokens"].as_u64().unwrap_or(0),
            today["output_tokens"].as_u64().unwrap_or(0),
            today["est_cost_usd"].as_f64().unwrap_or(0.0),
            today["rounds"].as_u64().unwrap_or(0),
            today["calls"].as_u64().unwrap_or(0),
        ),
        format!(
            "近7日：{} tokens · ${:.4} · {} 轮",
            d7["total_tokens"].as_u64().unwrap_or(0),
            d7["est_cost_usd"].as_f64().unwrap_or(0.0),
            d7["rounds"].as_u64().unwrap_or(0),
        ),
        format!(
            "全局日预算：Token上限={} | 费用上限={} | 黄线={}% | 超限软停={}",
            fb["daily_token_limit"]
                .as_u64()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "不限".into()),
            fb["daily_cost_limit_usd"]
                .as_f64()
                .map(|v| format!("${v:.2}"))
                .unwrap_or_else(|| "不限".into()),
            fb["warn_pct"].as_u64().unwrap_or(70),
            if fb["pause_all_on_limit"].as_bool().unwrap_or(true) { "开" } else { "关" },
        ),
    ];
    if let Some(arr) = u["by_instance"].as_array()
        && !arr.is_empty()
    {
        lines.push(String::new());
        lines.push(format!("{:<24} {:<16} {:>10} {:>9} {:>7} {}", "INSTANCE", "CARD", "TODAY_TOK", "TODAY_USD", "USED%", "LEVEL"));
        lines.push("-".repeat(80));
        for row in arr {
            lines.push(format!(
                "{:<24} {:<16} {:>10} {:>9.4} {:>6.1}% {}",
                row["instance_id"].as_str().unwrap_or("-"),
                row["card_id"].as_str().unwrap_or("-"),
                row["today_tokens"].as_u64().unwrap_or(0),
                row["today_cost_usd"].as_f64().unwrap_or(0.0),
                row["pct_used"].as_f64().unwrap_or(0.0),
                row["alert_level"].as_str().unwrap_or("ok"),
            ));
        }
    }
    lines.join("\n")
}

pub fn format_releases_table(resp: &Value) -> String {
    let Some(arr) = resp["releases"].as_array() else {
        return "（无法读取版本槽状态）".into();
    };
    if arr.is_empty() {
        return "当前无已注册卡带。".into();
    }
    let mut lines = vec![format!(
        "{:<24} {:<24} {:<22} {:<12} {}",
        "CARD_ID", "CURRENT_REV", "PREVIOUS_REV", "CANARY", "PENDING"
    )];
    lines.push("-".repeat(98));
    for r in arr {
        lines.push(format!(
            "{:<24} {:<24} {:<22} {:<12} {}",
            r["card_id"].as_str().unwrap_or("-"),
            r["current_rev"].as_str().unwrap_or("(未建槽)"),
            r["previous_rev"].as_str().unwrap_or("-"),
            r["canary_status"].as_str().unwrap_or("legacy"),
            r["pending_release"]["target_rev"].as_str().unwrap_or("-"),
        ));
    }
    lines.join("\n")
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
