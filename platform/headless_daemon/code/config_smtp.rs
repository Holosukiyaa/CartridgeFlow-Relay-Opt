//! B6 无头运行服务与通知 · 环境变量、运行目录、Base64 与 QQ 邮箱 SMTPS 通知。

use serde_json::Value;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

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
    pub runs_root: PathBuf,
    pub data_dir: PathBuf,
    pub media_dir: PathBuf,
    pub evidence_dir: PathBuf,
    pub news_db: PathBuf,
    pub public_url: String,
    pub web_token: Option<String>,
    pub web_dist_dir: Option<PathBuf>,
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

    let web_dist_dir = env::var_os("CF_WEB_DIST_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|d| d.join("runtime.html").is_file());

    let _ = fs::create_dir_all(&data_dir);
    let _ = fs::create_dir_all(&media_dir);
    let _ = fs::create_dir_all(&evidence_dir);

    RuntimePaths {
        runs_root: runs_root.to_path_buf(),
        data_dir,
        media_dir,
        evidence_dir,
        news_db,
        public_url,
        web_token,
        web_dist_dir,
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
            | "hot_update_staged"
            | "budget_updated"
            | "watchdog_updated"
            | "release_activated"
            | "paused"
            | "resumed"
            | "reflection"
            | "deleted"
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

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
