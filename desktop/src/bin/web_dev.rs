//! 免打包本地开发桥接服务（仅监听 127.0.0.1）：
//! - 100% 进程内直连 `cartridgeflow-relay` 的 `AuthorDesk` 与 `ClientDesk`，直接读取本机实盘卡带配置
//! - 为 `desktop/web`（Vite 热更新浏览器预览）提供 HTTP JSON、SSE 实时事件流与 Range 206 本地媒体流
//! - 零新增依赖、不改动 Tauri 正式打包协议，彻底免去开发期 WebView2/打包等待

use cartridgeflow_relay::{
    author_desk::AuthorDesk,
    client_desk::ClientDesk,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc as std_mpsc},
    thread,
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Author,
    Runtime,
}

enum BridgeCommand {
    Request {
        role: Role,
        body: Value,
        reply: oneshot::Sender<Result<Value, Value>>,
    },
}

struct SharedState {
    cmd_tx: mpsc::UnboundedSender<BridgeCommand>,
    has_author: bool,
    has_runtime: bool,
    author_sse: Arc<Mutex<Vec<std_mpsc::SyncSender<(String, String)>>>>,
    runtime_sse: Arc<Mutex<Vec<std_mpsc::SyncSender<(String, String)>>>>,
}

struct HttpReq {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn load_env_file_if_exists(env_file: &Path) {
    let Ok(content) = std::fs::read_to_string(env_file) else {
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
        if !key.is_empty() && !val.is_empty() && std::env::var_os(key).is_none() {
            // SAFETY: 进程启动最早期单线程阶段加载，早于任何子线程。
            unsafe { std::env::set_var(key, val) };
        }
    }
}

fn load_local_env() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            load_env_file_if_exists(&dir.join("local.env"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        load_env_file_if_exists(&PathBuf::from(local).join("CartridgeFlow").join("local.env"));
    }
}

fn percent_decode(input: &str) -> String {
    fn hex_val(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(&prefix))
        .map(percent_decode)
        .filter(|s| !s.is_empty())
}

fn media_mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "m4a" => Some("audio/mp4"),
        "srt" | "vtt" => Some("text/plain; charset=utf-8"),
        _ => None,
    }
}

fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpReq>, String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    let n = reader.read_line(&mut request_line).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    let parts: Vec<&str> = request_line.trim().split_whitespace().collect();
    if parts.len() < 2 {
        return Err("invalid request line".into());
    }
    let method = parts[0].to_ascii_uppercase();
    let target = parts[1];
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_owned(), q.to_owned()),
        None => (target.to_owned(), String::new()),
    };

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_len > 16 * 1024 * 1024 {
        return Err("request body too large".into());
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    }

    Ok(Some(HttpReq {
        method,
        path,
        query,
        headers,
        body,
    }))
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    extra_headers: &[(&str, String)],
    body: &[u8],
) {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Connection: close\r\n",
        body.len()
    );
    for (k, v) in extra_headers {
        head.push_str(k);
        head.push_str(": ");
        head.push_str(v);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn write_json(stream: &mut TcpStream, status: u16, val: &Value) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let bytes = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    write_response(
        stream,
        status,
        reason,
        "application/json; charset=utf-8",
        &[("Cache-Control", "no-store".into())],
        &bytes,
    );
}

fn is_forbidden_secret_file(path: &Path) -> bool {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if fname.is_empty() {
        return true;
    }
    fname == ".env"
        || fname.ends_with(".env")
        || fname.starts_with(".env.")
        || fname == "local.env"
        || fname == "bindings.json"
        || fname == "secrets.json"
        || fname.ends_with(".pem")
        || fname.ends_with(".key")
        || fname.ends_with("_ed25519")
        || fname.ends_with("_ed25519.pub")
        || fname.contains("id_ed25519")
}

fn handle_media(stream: &mut TcpStream, req: &HttpReq) {
    let Some(raw_path) = query_param(&req.query, "path") else {
        write_response(stream, 400, "Bad Request", "text/plain; charset=utf-8", &[], b"missing path");
        return;
    };
    let file_path = PathBuf::from(&raw_path);
    if !file_path.is_file() {
        write_response(stream, 404, "Not Found", "text/plain; charset=utf-8", &[], b"file not found");
        return;
    }
    let canon = file_path.canonicalize().unwrap_or_else(|_| file_path.clone());
    if is_forbidden_secret_file(&file_path) || is_forbidden_secret_file(&canon) {
        write_response(stream, 403, "Forbidden", "text/plain; charset=utf-8", &[], b"forbidden file");
        return;
    }
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let Some(mime) = media_mime_for_ext(&ext) else {
        write_response(stream, 403, "Forbidden", "text/plain; charset=utf-8", &[], b"unsupported media type");
        return;
    };
    let Ok(mut file) = File::open(&canon) else {
        write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], b"open failed");
        return;
    };
    let Ok(meta) = file.metadata() else {
        write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], b"stat failed");
        return;
    };
    let total = meta.len();

    if let Some(range_hdr) = req.headers.get("range") {
        if let Some(spec) = range_hdr.strip_prefix("bytes=") {
            let mut parts = spec.split('-');
            let start = parts
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            let mut end = parts
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or_else(|| total.saturating_sub(1));
            if start >= total {
                write_response(stream, 416, "Range Not Satisfiable", "text/plain; charset=utf-8", &[], b"range not satisfiable");
                return;
            }
            if end >= total {
                end = total.saturating_sub(1);
            }
            let max_chunk: u64 = 4 * 1024 * 1024;
            if end.saturating_sub(start) + 1 > max_chunk {
                end = start + max_chunk - 1;
            }
            let len = (end - start + 1) as usize;
            let mut buf = vec![0u8; len];
            if file.seek(SeekFrom::Start(start)).is_err() || file.read_exact(&mut buf).is_err() {
                write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], b"read range failed");
                return;
            }
            write_response(
                stream,
                206,
                "Partial Content",
                mime,
                &[
                    ("Accept-Ranges", "bytes".into()),
                    ("Content-Range", format!("bytes {start}-{end}/{total}")),
                ],
                &buf,
            );
            return;
        }
    }

    const MAX_NON_RANGE_BYTES: u64 = 32 * 1024 * 1024;
    if total > MAX_NON_RANGE_BYTES {
        write_response(
            stream,
            413,
            "Payload Too Large",
            "text/plain; charset=utf-8",
            &[("Accept-Ranges", "bytes".into())],
            b"file exceeds 32 MiB; please use HTTP Range request",
        );
        return;
    }

    let mut buf = Vec::with_capacity(total as usize);
    if file.take(MAX_NON_RANGE_BYTES).read_to_end(&mut buf).is_err() {
        write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], b"read failed");
        return;
    }
    write_response(
        stream,
        200,
        "OK",
        mime,
        &[
            ("Accept-Ranges", "bytes".into()),
            ("Cache-Control", "public, max-age=60".into()),
        ],
        &buf,
    );
}

fn handle_local_text(stream: &mut TcpStream, req: &HttpReq, state: &SharedState) {
    let Some(raw_path) = query_param(&req.query, "path") else {
        write_response(stream, 400, "Bad Request", "text/plain; charset=utf-8", &[], b"missing path");
        return;
    };
    let p = PathBuf::from(raw_path.trim());
    if !p.is_file() {
        write_response(stream, 404, "Not Found", "text/plain; charset=utf-8", &[], "目标文件不存在".as_bytes());
        return;
    }
    let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
    if is_forbidden_secret_file(&p) || is_forbidden_secret_file(&canon) {
        write_response(stream, 403, "Forbidden", "text/plain; charset=utf-8", &[], "安全策略拒绝读取敏感凭证文件".as_bytes());
        return;
    }
    let runtime_only = (!state.has_author && state.has_runtime)
        || query_param(&req.query, "role").as_deref() == Some("runtime");
    if runtime_only {
        let fname = canon
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(fname.as_str(), "card.json" | "manifest.json") {
            write_response(stream, 403, "Forbidden", "text/plain; charset=utf-8", &[], "运行台隔离策略禁止读取卡带定义文件".as_bytes());
            return;
        }
    }
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let allowed_ext = if runtime_only {
        matches!(
            ext.as_str(),
            "md" | "txt" | "json" | "jsonl" | "srt" | "vtt" | "csv" | "yaml" | "yml" | "toml" | "log"
        )
    } else {
        matches!(
            ext.as_str(),
            "md" | "txt" | "json" | "jsonl" | "srt" | "vtt" | "csv" | "yaml" | "yml" | "toml" | "log" | "py" | "rs" | "ts" | "tsx"
        )
    };
    if !allowed_ext {
        write_response(stream, 403, "Forbidden", "text/plain; charset=utf-8", &[], "不支持的文本文件类型".as_bytes());
        return;
    }
    let Ok(meta) = std::fs::metadata(&canon) else {
        write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], b"stat failed");
        return;
    };
    if meta.len() > 4 * 1024 * 1024 {
        write_response(stream, 413, "Payload Too Large", "text/plain; charset=utf-8", &[], "文件超过 4MB 预览上限".as_bytes());
        return;
    }
    match std::fs::read_to_string(&canon) {
        Ok(text) => write_response(
            stream,
            200,
            "OK",
            "text/plain; charset=utf-8",
            &[("Cache-Control", "no-store".into())],
            text.as_bytes(),
        ),
        Err(e) => write_response(stream, 500, "Internal Server Error", "text/plain; charset=utf-8", &[], e.to_string().as_bytes()),
    }
}

fn handle_sse(
    mut stream: TcpStream,
    subs: &Arc<Mutex<Vec<std_mpsc::SyncSender<(String, String)>>>>,
) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let head = "HTTP/1.1 200 OK\r\n\
                Content-Type: text/event-stream; charset=utf-8\r\n\
                Cache-Control: no-cache\r\n\
                Connection: keep-alive\r\n\
                Access-Control-Allow-Origin: *\r\n\
                X-Accel-Buffering: no\r\n\r\n\
                : connected\n\n";
    if stream.write_all(head.as_bytes()).is_err() || stream.flush().is_err() {
        return;
    }
    let (tx, rx) = std_mpsc::sync_channel::<(String, String)>(256);
    if let Ok(mut list) = subs.lock() {
        list.push(tx);
    }
    loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok((ev_name, payload)) => {
                let frame = format!("event: {ev_name}\ndata: {payload}\n\n");
                if stream.write_all(frame.as_bytes()).is_err() || stream.flush().is_err() {
                    break;
                }
            }
            Err(std_mpsc::RecvTimeoutError::Timeout) => {
                if stream.write_all(b": ping\n\n").is_err() || stream.flush().is_err() {
                    break;
                }
            }
            Err(std_mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn broadcast_sse(
    subs: &Arc<Mutex<Vec<std_mpsc::SyncSender<(String, String)>>>>,
    ev_name: &str,
    payload_json: String,
) {
    if let Ok(mut list) = subs.lock() {
        list.retain(|tx| match tx.try_send((ev_name.to_owned(), payload_json.clone())) {
            Ok(()) | Err(std_mpsc::TrySendError::Full(_)) => true,
            Err(std_mpsc::TrySendError::Disconnected(_)) => false,
        });
    }
}

fn handle_connection(mut stream: TcpStream, state: Arc<SharedState>) {
    let req = match read_http_request(&mut stream) {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(msg) => {
            write_json(&mut stream, 400, &json!({ "error": msg }));
            return;
        }
    };

    if req.method == "OPTIONS" {
        write_response(&mut stream, 204, "No Content", "text/plain", &[], b"");
        return;
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/health") => {
            write_json(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "mode": "web-dev",
                    "author": state.has_author,
                    "runtime": state.has_runtime,
                }),
            );
        }
        ("GET", "/cfmedia/file") => handle_media(&mut stream, &req),
        ("GET", "/api/local-text") => handle_local_text(&mut stream, &req, &state),
        ("POST", "/api/open-path") => {
            let body: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let p = body.get("path").and_then(Value::as_str).unwrap_or("").trim();
            if p.is_empty() {
                write_json(&mut stream, 400, &json!({ "ok": false, "message": "路径为空" }));
                return;
            }
            match relay_desktop::win_shell::open_path_in_os(Path::new(p)) {
                Ok(()) => write_json(&mut stream, 200, &json!({ "ok": true })),
                Err(e) => write_json(&mut stream, 400, &json!({ "ok": false, "message": e })),
            }
        }
        ("GET", "/api/author/events") => handle_sse(stream, &state.author_sse),
        ("GET", "/api/runtime/events") => handle_sse(stream, &state.runtime_sse),
        ("POST", "/api/author/request") | ("POST", "/api/runtime/request") => {
            let role = if req.path == "/api/author/request" {
                Role::Author
            } else {
                Role::Runtime
            };
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    write_json(&mut stream, 400, &json!({ "code": "input.invalid", "message": "无效的 JSON 请求体" }));
                    return;
                }
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .cmd_tx
                .send(BridgeCommand::Request {
                    role,
                    body,
                    reply: reply_tx,
                })
                .is_err()
            {
                write_json(&mut stream, 503, &json!({ "code": "run.unavailable", "message": "桥接服务不可用" }));
                return;
            }
            match reply_rx.blocking_recv() {
                Ok(Ok(val)) => write_json(&mut stream, 200, &val),
                Ok(Err(err_val)) => write_json(&mut stream, 400, &err_val),
                Err(_) => write_json(&mut stream, 503, &json!({ "code": "run.unavailable", "message": "后端响应通道已关闭" })),
            }
        }
        _ => {
            write_json(&mut stream, 404, &json!({ "error": "not_found", "path": req.path }));
        }
    }
}

fn parse_args() -> (String, Option<PathBuf>, Option<PathBuf>) {
    let mut listen = "127.0.0.1:18421".to_owned();
    let mut author_cfg = None;
    let mut runtime_cfg = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--listen" {
            if let Some(v) = args.next() {
                listen = v.to_string_lossy().into_owned();
            }
        } else if arg == "--author-config" {
            if let Some(v) = args.next() {
                author_cfg = Some(PathBuf::from(v));
            }
        } else if arg == "--runtime-config" {
            if let Some(v) = args.next() {
                runtime_cfg = Some(PathBuf::from(v));
            }
        }
    }
    (listen, author_cfg, runtime_cfg)
}

fn main() -> std::process::ExitCode {
    load_local_env();
    let (listen, author_cfg, runtime_cfg) = parse_args();

    let author_desk = match author_cfg {
        Some(p) => match AuthorDesk::open(&p) {
            Ok(d) => {
                eprintln!("[cf-web-dev] 已挂载作者设计台配置：{}", p.display());
                Some(Arc::new(d))
            }
            Err(e) => {
                eprintln!("[cf-web-dev] 加载作者设计台失败（{}）：{e}", p.display());
                return std::process::ExitCode::from(1);
            }
        },
        None => None,
    };

    let runtime_desk = match runtime_cfg {
        Some(p) => match ClientDesk::open(&p) {
            Ok(d) => {
                eprintln!("[cf-web-dev] 已挂载客户运行台配置：{}", p.display());
                Some(Arc::new(d))
            }
            Err(e) => {
                eprintln!("[cf-web-dev] 加载客户运行台失败（{}）：{e}", p.display());
                return std::process::ExitCode::from(1);
            }
        },
        None => None,
    };

    if author_desk.is_none() && runtime_desk.is_none() {
        eprintln!("用法：cf-web-dev [--listen 127.0.0.1:18421] [--author-config <author.json>] [--runtime-config <runtime.json>]");
        return std::process::ExitCode::from(2);
    }

    let listener = match TcpListener::bind(&listen) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[cf-web-dev] 监听 {listen} 失败：{e}");
            return std::process::ExitCode::from(1);
        }
    };
    eprintln!("[cf-web-dev] 本地开发桥接已就绪：http://{listen}（搭配 Vite：http://127.0.0.1:5178/author.html 与 /runtime.html）");

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<BridgeCommand>();
    let author_sse = Arc::new(Mutex::new(Vec::new()));
    let runtime_sse = Arc::new(Mutex::new(Vec::new()));

    let state = Arc::new(SharedState {
        cmd_tx,
        has_author: author_desk.is_some(),
        has_runtime: runtime_desk.is_some(),
        author_sse: author_sse.clone(),
        runtime_sse: runtime_sse.clone(),
    });

    let accept_state = state.clone();
    thread::spawn(move || {
        for incoming in listener.incoming() {
            match incoming {
                Ok(stream) => {
                    let s = accept_state.clone();
                    thread::spawn(move || handle_connection(stream, s));
                }
                Err(e) => {
                    eprintln!("[cf-web-dev] accept error: {e}");
                }
            }
        }
    });

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[cf-web-dev] 创建 Tokio 运行时失败：{e}");
            return std::process::ExitCode::from(1);
        }
    };

    rt.block_on(async move {
        if let Some(ref ad) = author_desk {
            ad.start_scheduler();
            let mut ev_rx = ad.subscribe_events();
            let subs = author_sse.clone();
            tokio::spawn(async move {
                loop {
                    match ev_rx.recv().await {
                        Ok(ev) => {
                            if let Ok(s) = serde_json::to_string(&ev) {
                                broadcast_sse(&subs, "relay:event", s);
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            let mut ag_rx = ad.subscribe_agent_events();
            let ag_subs = author_sse.clone();
            tokio::spawn(async move {
                loop {
                    match ag_rx.recv().await {
                        Ok(ev) => {
                            if let Ok(s) = serde_json::to_string(&ev) {
                                broadcast_sse(&ag_subs, "relay:agent_event", s);
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }
        if let Some(ref rd) = runtime_desk {
            rd.start_scheduler();
            let mut ev_rx = rd.subscribe_events();
            let subs = runtime_sse.clone();
            tokio::spawn(async move {
                loop {
                    match ev_rx.recv().await {
                        Ok(ev) => {
                            if let Ok(s) = serde_json::to_string(&ev) {
                                broadcast_sse(&subs, "relay:event", s);
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                BridgeCommand::Request { role, body, reply } => match role {
                    Role::Author => {
                        let Some(ad) = author_desk.clone() else {
                            let _ = reply.send(Err(json!({ "code": "role.unmounted", "message": "未挂载作者设计台配置" })));
                            continue;
                        };
                        tokio::spawn(async move {
                            let res = match ad.handle_request("author", body).await {
                                Ok(v) => Ok(v),
                                Err(err) => Err(serde_json::to_value(&err).unwrap_or_else(|_| json!({ "message": "author request failed" }))),
                            };
                            let _ = reply.send(res);
                        });
                    }
                    Role::Runtime => {
                        let Some(rd) = runtime_desk.clone() else {
                            let _ = reply.send(Err(json!({ "code": "role.unmounted", "message": "未挂载客户运行台配置" })));
                            continue;
                        };
                        tokio::spawn(async move {
                            let res = match rd.handle_request("runtime", body).await {
                                Ok(v) => Ok(v),
                                Err(err) => Err(serde_json::to_value(&err).unwrap_or_else(|_| json!({ "message": "runtime request failed" }))),
                            };
                            let _ = reply.send(res);
                        });
                    }
                },
            }
        }
    });

    std::process::ExitCode::SUCCESS
}
