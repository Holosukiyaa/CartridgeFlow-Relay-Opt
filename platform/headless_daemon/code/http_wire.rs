//! B6 无头运行服务与通知 · HTTP/1.1 协议解析、SSE 推流、Range 流媒体响应与 ctl 客户端。

use super::config_smtp::sanitize_header_token;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    time::Duration,
};

const MAX_HEADER_BYTES: usize = 65_536;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const STREAM_CHUNK_BYTES: usize = 65_536;

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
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
    let n = (&mut reader)
        .take((MAX_HEADER_BYTES + 1) as u64)
        .read_line(&mut request_line)
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    if n > MAX_HEADER_BYTES {
        return Err("请求头超出 64 KiB 限制".into());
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
        let remaining = MAX_HEADER_BYTES.saturating_sub(header_bytes);
        let mut line = String::new();
        let read = (&mut reader)
            .take((remaining + 1) as u64)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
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
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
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
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let reason = match status_code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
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
        Some("mov") => "video/quicktime",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a") => "audio/mp4",
        Some("md" | "txt" | "srt" | "vtt" | "log") => "text/plain; charset=utf-8",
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
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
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
        let trig = match inst["trigger"]["kind"].as_str() {
            Some("interval") => format!("每{}s", inst["trigger"]["interval_secs"].as_u64().unwrap_or(0)),
            Some("daily_at") => format!("每日{}", inst["trigger"]["daily_time"].as_str().unwrap_or("08:00")),
            _ => "手动".into(),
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
