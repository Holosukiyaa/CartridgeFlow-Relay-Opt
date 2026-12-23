//! R5 客户运行台 · 安全回环流媒体与产物呈现引擎（仅绑定 127.0.0.1:0）。

use super::vault::{clean_display_path, is_forbidden_runtime_filename};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

// ==================== R5 安全回环流媒体与产物呈现引擎（仅绑定 127.0.0.1:0） ====================

fn media_kind_and_mime(path: &Path) -> Option<(&'static str, &'static str)> {
    let name = path.file_name()?.to_str()?;
    if is_forbidden_runtime_filename(name) {
        return None;
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" => Some(("video", "video/mp4")),
        "webm" => Some(("video", "video/webm")),
        "mov" => Some(("video", "video/quicktime")),
        "png" => Some(("image", "image/png")),
        "jpg" | "jpeg" => Some(("image", "image/jpeg")),
        "webp" => Some(("image", "image/webp")),
        "gif" => Some(("image", "image/gif")),
        "svg" => Some(("image", "image/svg+xml")),
        "mp3" => Some(("audio", "audio/mpeg")),
        "wav" => Some(("audio", "audio/wav")),
        "m4a" => Some(("audio", "audio/mp4")),
        "ogg" => Some(("audio", "audio/ogg")),
        "srt" | "vtt" => Some(("subtitle", "text/plain; charset=utf-8")),
        "md" | "markdown" => Some(("markdown", "text/markdown; charset=utf-8")),
        "json" => Some(("json", "application/json; charset=utf-8")),
        "txt" => Some(("text", "text/plain; charset=utf-8")),
        _ => None,
    }
}

fn is_within_allowed_runtime_roots(canon: &Path, cards_root: &Path, runs_root: &Path) -> bool {
    let mut roots: Vec<PathBuf> = Vec::new();
    for cand in [
        Some(cards_root),
        cards_root.parent(),
        Some(runs_root),
        runs_root.parent(),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(c) = cand.canonicalize() {
            roots.push(c);
        }
    }
    roots.iter().any(|r| canon.starts_with(r))
}

fn write_http_json(stream: &mut TcpStream, code: u16, payload: &Value) {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

fn stream_media_file(
    stream: &mut TcpStream,
    path: &Path,
    mime: &str,
    range_hdr: Option<&str>,
    head_only: bool,
    as_download: bool,
) {
    let Ok(mut file) = File::open(path) else {
        write_http_json(stream, 404, &json!({"error": "not_found"}));
        return;
    };
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
    let (status, reason, start, end) = if let Some(rh) = range_hdr {
        if let Some(spec) = rh.trim().strip_prefix("bytes=").and_then(|s| s.split(',').next()) {
            if let Some((a, b)) = spec.trim().split_once('-') {
                let parsed = if a.is_empty() {
                    b.parse::<u64>()
                        .ok()
                        .filter(|&n| n > 0 && total > 0)
                        .map(|n| (total.saturating_sub(n), total.saturating_sub(1)))
                } else {
                    a.parse::<u64>().ok().map(|s| {
                        let e = if b.is_empty() {
                            total.saturating_sub(1)
                        } else {
                            b.parse::<u64>()
                                .unwrap_or(total.saturating_sub(1))
                                .min(total.saturating_sub(1))
                        };
                        (s, e)
                    })
                };
                match parsed {
                    Some((s, e)) if total > 0 && s <= e && s < total => (206u16, "Partial Content", s, e),
                    Some(_) if total > 0 => {
                        let head = format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\n\
                             Content-Range: bytes */{total}\r\n\
                             Access-Control-Allow-Origin: *\r\n\
                             Connection: close\r\n\r\n"
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.flush();
                        let _ = stream.shutdown(std::net::Shutdown::Write);
                        return;
                    }
                    _ => (200u16, "OK", 0, total.saturating_sub(1)),
                }
            } else {
                (200u16, "OK", 0, total.saturating_sub(1))
            }
        } else {
            (200u16, "OK", 0, total.saturating_sub(1))
        }
    } else {
        (200u16, "OK", 0, total.saturating_sub(1))
    };

    let len = if total == 0 { 0 } else { end - start + 1 };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {mime}\r\n\
         Content-Length: {len}\r\n\
         Accept-Ranges: bytes\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Expose-Headers: Content-Range, Accept-Ranges, Content-Length\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n"
    );
    if as_download {
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("artifact")
            .replace('"', "_");
        head.push_str(&format!("Content-Disposition: attachment; filename=\"{fname}\"\r\n"));
    }
    if status == 206 {
        head.push_str(&format!("Content-Range: bytes {start}-{end}/{total}\r\n"));
    }
    head.push_str("\r\n");
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    if !head_only && len > 0 && file.seek(SeekFrom::Start(start)).is_ok() {
        let mut rem = len;
        let mut buf = [0u8; 65536];
        while rem > 0 {
            let take = (rem as usize).min(buf.len());
            let Ok(n) = file.read(&mut buf[..take]) else { break };
            if n == 0 {
                break;
            }
            if stream.write_all(&buf[..n]).is_err() {
                break;
            }
            rem -= n as u64;
        }
    }
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

struct RuntimeMediaRegistry {
    tokens: Mutex<BTreeMap<String, (PathBuf, String)>>,
    reverse: Mutex<BTreeMap<String, String>>,
    seq: AtomicU64,
}

impl RuntimeMediaRegistry {
    fn new() -> Self {
        Self {
            tokens: Mutex::new(BTreeMap::new()),
            reverse: Mutex::new(BTreeMap::new()),
            seq: AtomicU64::new(1),
        }
    }

    fn register(&self, canon: PathBuf, mime: &str) -> String {
        let key = canon.to_string_lossy().into_owned();
        if let Ok(rev) = self.reverse.lock() {
            if let Some(existing) = rev.get(&key) {
                return existing.clone();
            }
        }
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let tok = format!("rm_{id:08x}");
        if let (Ok(mut map), Ok(mut rev)) = (self.tokens.lock(), self.reverse.lock()) {
            if map.len() > 2048 {
                map.clear();
                rev.clear();
            }
            map.insert(tok.clone(), (canon, mime.to_owned()));
            rev.insert(key, tok.clone());
        }
        tok
    }

    fn get(&self, token: &str) -> Option<(PathBuf, String)> {
        self.tokens.lock().ok()?.get(token).cloned()
    }
}

fn handle_media_conn(mut stream: TcpStream, registry: &RuntimeMediaRegistry) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");
    if method != "GET" && method != "HEAD" {
        write_http_json(&mut stream, 405, &json!({"error": "method_not_allowed"}));
        return;
    }
    let mut range_hdr: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let t = line.trim();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_hdr = Some(v.trim().to_owned());
            }
        }
    }
    let (path_only, query) = raw_target.split_once('?').unwrap_or((raw_target, ""));
    let as_download = query.split('&').any(|kv| kv == "download=1");
    let Some(token) = path_only.strip_prefix("/media/") else {
        write_http_json(&mut stream, 404, &json!({"error": "not_found"}));
        return;
    };
    let Some((path, mime)) = registry.get(token) else {
        write_http_json(&mut stream, 404, &json!({"error": "not_found"}));
        return;
    };
    stream_media_file(&mut stream, &path, &mime, range_hdr.as_deref(), method == "HEAD", as_download);
}

/// R5 运行台安全回环媒体流服务（仅监听 127.0.0.1:0，仅放行已登记的非源码产物与共享媒体，支持 HTTP 206 拖拽播放）。
pub struct RuntimeMediaServer {
    port: u16,
    registry: Arc<RuntimeMediaRegistry>,
    stop: Arc<AtomicBool>,
}

impl RuntimeMediaServer {
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("绑定运行台本地媒体流端口失败：{e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let registry = Arc::new(RuntimeMediaRegistry::new());
        let stop = Arc::new(AtomicBool::new(false));
        let reg = registry.clone();
        let st = stop.clone();
        thread::spawn(move || {
            while !st.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let reg2 = reg.clone();
                        thread::spawn(move || handle_media_conn(stream, &reg2));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            port,
            registry,
            stop,
        })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }

    pub fn register_if_allowed(
        &self,
        raw_path: &str,
        cards_root: &Path,
        runs_root: &Path,
    ) -> Option<Value> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return None;
        }
        let p = PathBuf::from(trimmed);
        if !p.is_file() {
            return None;
        }
        let canon = p.canonicalize().ok()?;
        if !is_within_allowed_runtime_roots(&canon, cards_root, runs_root) {
            return None;
        }
        let (kind, mime) = media_kind_and_mime(&canon)?;
        let size_bytes = fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
        let name = canon
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("artifact")
            .to_owned();
        let token = self.registry.register(canon.clone(), mime);
        let url = format!("http://127.0.0.1:{}/media/{token}", self.port);
        let download_url = format!("{url}?download=1");
        let text_preview = if matches!(kind, "subtitle" | "markdown" | "text" | "json")
            && size_bytes <= 64 * 1024
        {
            fs::read_to_string(&canon).ok()
        } else {
            None
        };
        Some(json!({
            "kind": kind,
            "mime": mime,
            "token": token,
            "url": url,
            "download_url": download_url,
            "name": name,
            "size_bytes": size_bytes,
            "display_path": clean_display_path(&canon),
            "text_preview": text_preview,
        }))
    }

    pub fn resolve_outputs(
        &self,
        cards_root: &Path,
        runs_root: &Path,
        outputs: &[Value],
    ) -> Value {
        let mut items = Vec::with_capacity(outputs.len());
        for entry in outputs {
            let label = entry["label"].as_str().unwrap_or("输出").to_owned();
            let raw_val = &entry["value"];
            if let Some(s) = raw_val.as_str() {
                if let Some(mut media) = self.register_if_allowed(s, cards_root, runs_root) {
                    if let Some(obj) = media.as_object_mut() {
                        obj.insert("label".into(), Value::String(label));
                        obj.insert("raw_value".into(), raw_val.clone());
                    }
                    items.push(media);
                    continue;
                }
            }
            items.push(json!({
                "label": label,
                "raw_value": raw_val,
                "kind": "scalar",
            }));
        }
        json!({
            "ok": true,
            "port": self.port,
            "items": items,
        })
    }

    pub fn reveal_token(&self, token: &str) -> Result<Value, String> {
        let Some((canon, _)) = self.registry.get(token.trim()) else {
            return Err("未找到已授权的产物句柄".to_owned());
        };
        if !canon.is_file() {
            return Err("目标产物文件已不存在".to_owned());
        }
        let clean = clean_display_path(&canon);
        #[cfg(windows)]
        {
            Command::new("explorer.exe")
                .arg(format!("/select,{clean}"))
                .spawn()
                .map_err(|e| format!("打开资源管理器失败：{e}"))?;
        }
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .args(["-R", &clean])
                .spawn()
                .map_err(|e| format!("打开 Finder 失败：{e}"))?;
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Some(parent) = Path::new(&clean).parent() {
                let _ = Command::new("xdg-open").arg(parent).spawn();
            }
        }
        Ok(json!({ "ok": true, "path": clean }))
    }
}

impl Drop for RuntimeMediaServer {
    fn drop(&mut self) {
        self.stop();
    }
}
