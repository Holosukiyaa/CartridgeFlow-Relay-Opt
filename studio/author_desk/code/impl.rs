//! C3 作者开发台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义作者桌面窗口标识、导航白名单规则、界面元数据，以及面向设计台本机回环的
//! 轻量松管外挂仓（attached_vaults）与真实试跑音视频（Range 206）预览桥接服务。

use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const WINDOW_LABEL: &str = "author";

static MEDIA_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn is_allowed_author_path(path: &str) -> bool {
    matches!(path, "/author.html" | "/runtime.html")
}

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}

pub fn is_safe_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && !s.starts_with('_')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn is_safe_rel_path(s: &str) -> bool {
    if s.is_empty() || s.len() > 240 || s.starts_with('/') || s.starts_with('\\') || s.contains('\0') {
        return false;
    }
    for part in s.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return false;
        }
    }
    true
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn guess_mime(path: &Path) -> &'static str {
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
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a") => "audio/mp4",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("txt" | "md" | "srt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn resolve_font(font_key: &str) -> Option<PathBuf> {
    let cands: &[&str] = match font_key {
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
    cands.iter().map(PathBuf::from).find(|p| p.is_file())
}

fn strip_prefix_dir<'a>(entry: &'a str, asset_dir: &str) -> &'a str {
    let ce = entry.trim().trim_start_matches("./").trim_start_matches('/');
    let cd = asset_dir.trim().trim_start_matches("./").trim_matches('/');
    if !cd.is_empty() {
        if let Some(rest) = ce.strip_prefix(cd) {
            return rest.trim_start_matches('/');
        }
    }
    ce
}

fn resolve_under_root(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let decoded = percent_decode(rel.trim_start_matches('/'));
    if !is_safe_rel_path(&decoded) {
        return Err("非法相对路径".into());
    }
    let canon_root = root.canonicalize().map_err(|_| "目录不存在".to_owned())?;
    let target = root.join(&decoded);
    let canon_target = target.canonicalize().map_err(|_| "文件不存在".to_owned())?;
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return Err("拒绝越界访问".into());
    }
    Ok(canon_target)
}

fn resolve_card_dir(cards_root: &Path, card_id: &str) -> Option<PathBuf> {
    let sub = cards_root.join(card_id);
    if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        return Some(sub);
    }
    if cards_root.join("slots.json").is_file() || cards_root.join("card.json").is_file() {
        return Some(cards_root.to_path_buf());
    }
    None
}

fn find_vault_spec(cards_root: &Path, card_id: &str, vault_id: &str) -> Result<(PathBuf, Value), String> {
    if !is_safe_slug(card_id) || !is_safe_slug(vault_id) {
        return Err("外挂仓标识不合法".into());
    }
    let card_dir = resolve_card_dir(cards_root, card_id).ok_or_else(|| "未找到卡带目录".to_owned())?;
    let raw = fs::read_to_string(card_dir.join("slots.json"))
        .map_err(|_| "该卡带未声明 slots.json".to_owned())?;
    let doc: Value = serde_json::from_str(&raw).map_err(|_| "slots.json 无效".to_owned())?;
    let arr = doc["attached_vaults"]
        .as_array()
        .ok_or_else(|| "该卡带未声明 attached_vaults".to_owned())?;
    for v in arr {
        if v["id"].as_str() == Some(vault_id) {
            return Ok((card_dir, v.clone()));
        }
    }
    Err("未找到对应外挂仓声明".into())
}

fn read_vault_state(vaults_dir: &Path, card_id: &str, vault_id: &str) -> Value {
    let path = vaults_dir.join(format!("{card_id}__{vault_id}.json"));
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
            if !doc["items"].is_object() {
                doc["items"] = json!({});
            }
            return doc;
        }
    }
    json!({
        "schema": "relay.vault-state/1",
        "card_id": card_id,
        "vault_id": vault_id,
        "updated_at": 0,
        "items": {}
    })
}

fn write_vault_state(vaults_dir: &Path, card_id: &str, vault_id: &str, patch: &Value) -> Result<Value, String> {
    fs::create_dir_all(vaults_dir).map_err(|e| format!("创建外挂仓状态目录失败：{e}"))?;
    let path = vaults_dir.join(format!("{card_id}__{vault_id}.json"));
    let mut doc = read_vault_state(vaults_dir, card_id, vault_id);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let items_map = doc["items"].as_object_mut().ok_or("状态文件损坏")?;
    if let Some(id) = patch["id"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() <= 128) {
        let mut rec = json!({
            "status": patch["status"].as_str().unwrap_or("pending").trim(),
            "note": patch["note"].as_str().unwrap_or("").trim(),
            "updated_at": now,
        });
        if let Some(m) = patch.get("meta").filter(|v| v.is_object()) {
            rec["meta"] = m.clone();
        }
        items_map.insert(id.to_owned(), rec);
    } else if let Some(bulk) = patch["items"].as_object() {
        for (k, v) in bulk {
            if !k.is_empty() && k.len() <= 128 {
                items_map.insert(k.clone(), v.clone());
            }
        }
    } else {
        return Err("缺少 id 或 items".into());
    }
    doc["updated_at"] = json!(now);
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.tmp.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed)));
    fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
    }
    Ok(doc)
}

fn summarize_state(doc: &Value) -> Value {
    let mut approved = 0u64;
    let mut needs_tweak = 0u64;
    let mut total_tracked = 0u64;
    if let Some(map) = doc["items"].as_object() {
        for v in map.values() {
            total_tracked += 1;
            match v["status"].as_str().unwrap_or("") {
                "approved" => approved += 1,
                "needs_tweak" => needs_tweak += 1,
                _ => {}
            }
        }
    }
    json!({"approved": approved, "needs_tweak": needs_tweak, "total_tracked": total_tracked})
}

fn write_json(stream: &mut TcpStream, code: u16, payload: &Value) {
    let reason = if code == 200 { "OK" } else if code == 400 { "Bad Request" } else { "Not Found" };
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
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

fn stream_file(stream: &mut TcpStream, path: &Path, range_hdr: Option<&str>, head_only: bool) {
    let Ok(mut file) = File::open(path) else {
        write_json(stream, 404, &json!({"error": "not_found"}));
        return;
    };
    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mime = guess_mime(path);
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

struct BridgeShared {
    cards_root: PathBuf,
    vaults_dir: PathBuf,
    data_dir: PathBuf,
    workspace_root: PathBuf,
    media_files: Mutex<BTreeMap<String, PathBuf>>,
    chat_media_files: Mutex<BTreeMap<String, PathBuf>>,
    chat_media_reverse: Mutex<BTreeMap<String, String>>,
    relay_media_files: Mutex<BTreeMap<String, PathBuf>>,
    relay_media_reverse: Mutex<BTreeMap<String, String>>,
}

/// 设计台内置回环静态预览与外挂仓服务（仅绑定 127.0.0.1:0，无任何新增外部依赖）。
pub struct AuthorLocalServer {
    port: u16,
    shared: Arc<BridgeShared>,
    stop: Arc<AtomicBool>,
}

impl AuthorLocalServer {
    pub fn start(cards_root: PathBuf, runs_root: PathBuf) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("绑定设计台本地预览端口失败：{e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let base_parent = runs_root.parent().unwrap_or(&runs_root);
        let vaults_dir = base_parent.join("vaults");
        let data_dir = base_parent.join("data");
        let workspace_root = resolve_workspace_root(&cards_root, base_parent);
        let shared = Arc::new(BridgeShared {
            cards_root,
            vaults_dir,
            data_dir,
            workspace_root,
            media_files: Mutex::new(BTreeMap::new()),
            chat_media_files: Mutex::new(BTreeMap::new()),
            chat_media_reverse: Mutex::new(BTreeMap::new()),
            relay_media_files: Mutex::new(BTreeMap::new()),
            relay_media_reverse: Mutex::new(BTreeMap::new()),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let sh = shared.clone();
        let st = stop.clone();
        thread::spawn(move || {
            while !st.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let sh2 = sh.clone();
                        thread::spawn(move || handle_conn(stream, &sh2));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self { port, shared, stop })
    }

    pub fn open_vault_url(&self, card_id: &str, vault_id: &str) -> Result<Value, String> {
        let (_card_dir, vault) = find_vault_spec(&self.shared.cards_root, card_id, vault_id)?;
        let kind = vault["kind"].as_str().unwrap_or("workbench");
        let asset_dir = vault["asset_dir"].as_str().unwrap_or("");
        let entry = vault["entry"].as_str().unwrap_or("");
        let st_doc = read_vault_state(&self.shared.vaults_dir, card_id, vault_id);
        let summary = summarize_state(&st_doc);
        if kind == "workbench" && !asset_dir.is_empty() && !entry.is_empty() {
            let entry_rel = strip_prefix_dir(entry, asset_dir);
            let url = format!("http://127.0.0.1:{}/api/vault/{card_id}/{vault_id}/assets/{entry_rel}", self.port);
            Ok(json!({
                "ok": true,
                "url": url,
                "vault": vault,
                "state_summary": summary,
            }))
        } else if kind == "media_vault" {
            let runs_parent = self.shared.vaults_dir.parent().unwrap_or(&self.shared.vaults_dir);
            let vdir = resolve_media_vault_dir(&self.shared.cards_root, runs_parent, Some(card_id), vault_id)?;
            Ok(json!({
                "ok": true,
                "url": Value::Null,
                "vault": vault,
                "state_summary": summary,
                "media_vault_meta": {
                    "vault_id": vault_id,
                    "vault_dir": strip_win_verbatim(&vdir).to_string_lossy(),
                    "exists": vdir.join("manifest.json").is_file(),
                },
            }))
        } else if kind == "docs_vault" {
            let meta = docs_vault_list(&self.shared.cards_root, card_id, vault_id)?;
            Ok(json!({
                "ok": true,
                "url": Value::Null,
                "vault": vault,
                "state_summary": summary,
                "docs_vault_meta": meta,
            }))
        } else {
            let runs_parent = self.shared.vaults_dir.parent().unwrap_or(&self.shared.vaults_dir);
            let ds_meta = resolve_datastore_binding(&self.shared.cards_root, runs_parent, card_id, vault_id)
                .ok()
                .map(|b| b.to_meta_json());
            Ok(json!({
                "ok": true,
                "url": Value::Null,
                "vault": vault,
                "state_summary": summary,
                "datastore_meta": ds_meta,
            }))
        }
    }

    /// 扫描真实试跑输出中的本机音视频路径（.mp4/.webm/.mp3/.wav/.m4a），注册为一次性回环流媒体 URL。
    pub fn register_trial_media(&self, output_val: &Value, search_dirs: &[PathBuf]) -> Vec<Value> {
        let mut raw_paths: Vec<(String, String)> = Vec::new();
        collect_media_paths(output_val, "", &mut raw_paths);
        let mut links = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut map = self.shared.media_files.lock().unwrap_or_else(|e| e.into_inner());
        for (lbl, raw) in raw_paths {
            let p = PathBuf::from(&raw);
            let resolved = if p.is_absolute() && p.is_file() {
                Some(p)
            } else if !p.is_absolute() && !raw.contains("..") {
                search_dirs.iter().map(|d| d.join(&p)).find(|c| c.is_file())
            } else {
                None
            };
            let Some(file_path) = resolved else { continue };
            let canon = file_path.canonicalize().unwrap_or(file_path);
            let key_str = canon.to_string_lossy().into_owned();
            if !seen.insert(key_str.clone()) {
                continue;
            }
            let ext = canon
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let kind = match ext.as_str() {
                "mp4" | "mov" | "webm" => "video",
                "mp3" | "wav" | "m4a" => "audio",
                _ => continue,
            };
            let tok = format!("m{}.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed), ext);
            map.insert(tok.clone(), canon.clone());
            // 保留最近 64 条防内存增长
            while map.len() > 64 {
                if let Some(first) = map.keys().next().cloned() {
                    map.remove(&first);
                } else {
                    break;
                }
            }
            links.push(json!({
                "label": if lbl.is_empty() { kind } else { &lbl },
                "kind": kind,
                "path": key_str.trim_start_matches(r"\\?\"),
                "url": format!("http://127.0.0.1:{}/api/trial-media/{tok}", self.port),
            }));
        }
        links
    }

    /// 批量将 AI 会话中提到的本机图片/音视频路径安全映射为本机回环预览 URL（严格后缀白名单 + 允许根目录限制）。
    pub fn resolve_chat_media_batch(&self, card_id: Option<&str>, raw_paths: &[String]) -> Value {
        let mut items = serde_json::Map::new();
        let mut files_map = self
            .shared
            .chat_media_files
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut rev_map = self
            .shared
            .chat_media_reverse
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        for raw in raw_paths.iter().take(48) {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.len() > 1024 {
                continue;
            }
            let Some(canon) = resolve_allowed_local_file(
                &self.shared.cards_root,
                &self.shared.workspace_root,
                card_id,
                trimmed,
            ) else {
                items.insert(raw.clone(), json!({"ok": false, "error": "not_found_or_denied"}));
                continue;
            };
            let ext = canon
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let kind = match ext.as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "image",
                "mp4" | "webm" => "video",
                "mp3" | "wav" | "m4a" => "audio",
                _ => {
                    items.insert(raw.clone(), json!({"ok": false, "error": "unsupported_media_type"}));
                    continue;
                }
            };
            let size_bytes = canon.metadata().map(|m| m.len()).unwrap_or(0);
            if size_bytes > 64 * 1024 * 1024 {
                items.insert(raw.clone(), json!({"ok": false, "error": "file_too_large"}));
                continue;
            }
            let clean_path = strip_win_verbatim(&canon);
            let clean_str = clean_path.to_string_lossy().into_owned();
            let tok = if let Some(existing) = rev_map.get(&clean_str) {
                existing.clone()
            } else {
                let t = format!("c{}.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed), ext);
                files_map.insert(t.clone(), canon.clone());
                rev_map.insert(clean_str.clone(), t.clone());
                while files_map.len() > 256 {
                    if let Some(first_tok) = files_map.keys().next().cloned() {
                        if let Some(old_p) = files_map.remove(&first_tok) {
                            let old_k = strip_win_verbatim(&old_p).to_string_lossy().into_owned();
                            rev_map.remove(&old_k);
                        }
                    } else {
                        break;
                    }
                }
                t
            };
            let name = clean_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "media".to_owned());
            items.insert(
                raw.clone(),
                json!({
                    "ok": true,
                    "kind": kind,
                    "url": format!("http://127.0.0.1:{}/api/chat-media/{tok}", self.port),
                    "path": clean_str,
                    "name": name,
                    "size_bytes": size_bytes,
                }),
            );
        }
        json!({ "ok": true, "items": Value::Object(items) })
    }

    /// 注册单条人工接力/共享媒体资产仓/下载目录媒体文件为回环流媒体 URL（Range 206 支持视频拖动）。
    pub fn register_relay_media_file(&self, path: &Path) -> Option<String> {
        let canon = path.canonicalize().ok()?;
        if !canon.is_file() {
            return None;
        }
        let ext = canon
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(
            ext.as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "mp4" | "mov" | "webm" | "mp3" | "wav" | "m4a"
        ) {
            return None;
        }
        let clean = strip_win_verbatim(&canon).to_string_lossy().into_owned();
        let mut files_map = self
            .shared
            .relay_media_files
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut rev_map = self
            .shared
            .relay_media_reverse
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let tok = if let Some(existing) = rev_map.get(&clean) {
            existing.clone()
        } else {
            let t = format!("r{}.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed), ext);
            files_map.insert(t.clone(), canon);
            rev_map.insert(clean, t.clone());
            while files_map.len() > 512 {
                if let Some(first_tok) = files_map.keys().next().cloned() {
                    if let Some(old_p) = files_map.remove(&first_tok) {
                        let old_k = strip_win_verbatim(&old_p).to_string_lossy().into_owned();
                        rev_map.remove(&old_k);
                    }
                } else {
                    break;
                }
            }
            t
        };
        Some(format!("http://127.0.0.1:{}/api/relay-media/{tok}", self.port))
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn collect_media_paths(val: &Value, hint: &str, out: &mut Vec<(String, String)>) {
    match val {
        Value::String(s) => {
            let t = s.trim();
            let lo = t.to_ascii_lowercase();
            if lo.ends_with(".mp4") || lo.ends_with(".mov") || lo.ends_with(".webm") || lo.ends_with(".mp3") || lo.ends_with(".wav") || lo.ends_with(".m4a") {
                out.push((hint.to_owned(), t.to_owned()));
            }
        }
        Value::Array(arr) => {
            for item in arr.iter().take(16) {
                collect_media_paths(item, hint, out);
            }
        }
        Value::Object(m) => {
            for (k, v) in m {
                let next = if hint.is_empty() { k.clone() } else { format!("{hint}.{k}") };
                collect_media_paths(v, &next, out);
            }
        }
        _ => {}
    }
}

fn handle_conn(mut stream: TcpStream, shared: &BridgeShared) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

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
    let raw_target = parts.next().unwrap_or("/");
    let path = raw_target.split('?').next().unwrap_or("/");

    let mut headers = BTreeMap::new();
    let mut content_len: usize = 0;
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
            let kl = k.trim().to_ascii_lowercase();
            let val = v.trim().to_owned();
            if kl == "content-length" {
                content_len = val.parse().unwrap_or(0).min(1024 * 1024);
            }
            headers.insert(kl, val);
        }
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        let _ = reader.read_exact(&mut body);
    }

    if method == "OPTIONS" {
        let head = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Range\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.flush();
        return;
    }

    if matches!(method, "GET" | "HEAD") && path.starts_with("/api/trial-media/") {
        let tok = path.trim_start_matches("/api/trial-media/");
        let found = shared
            .media_files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(tok)
            .cloned();
        if let Some(p) = found {
            stream_file(&mut stream, &p, headers.get("range").map(String::as_str), method == "HEAD");
        } else {
            write_json(&mut stream, 404, &json!({"error": "media_not_found"}));
        }
        return;
    }

    if matches!(method, "GET" | "HEAD") && path.starts_with("/api/chat-media/") {
        let tok = path.trim_start_matches("/api/chat-media/");
        let found = shared
            .chat_media_files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(tok)
            .cloned();
        if let Some(p) = found {
            stream_file(&mut stream, &p, headers.get("range").map(String::as_str), method == "HEAD");
        } else {
            write_json(&mut stream, 404, &json!({"error": "chat_media_not_found"}));
        }
        return;
    }

    if matches!(method, "GET" | "HEAD") && path.starts_with("/api/relay-media/") {
        let tok = path.trim_start_matches("/api/relay-media/");
        let found = shared
            .relay_media_files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(tok)
            .cloned();
        if let Some(p) = found {
            stream_file(&mut stream, &p, headers.get("range").map(String::as_str), method == "HEAD");
        } else {
            write_json(&mut stream, 404, &json!({"error": "relay_media_not_found"}));
        }
        return;
    }

    if let Some(rest_all) = path.strip_prefix("/api/vault/") {
        let mut sp = rest_all.splitn(3, '/');
        let (Some(card_id), Some(vault_id), Some(rest)) = (sp.next(), sp.next(), sp.next()) else {
            write_json(&mut stream, 404, &json!({"error": "vault_route_invalid"}));
            return;
        };
        let Ok((card_dir, vault)) = find_vault_spec(&shared.cards_root, card_id, vault_id) else {
            write_json(&mut stream, 404, &json!({"error": "vault_not_found"}));
            return;
        };
        if rest == "state" {
            if method == "GET" {
                let doc = read_vault_state(&shared.vaults_dir, card_id, vault_id);
                let summary = summarize_state(&doc);
                write_json(&mut stream, 200, &json!({"ok": true, "state": doc, "summary": summary}));
                return;
            } else if method == "POST" {
                let Ok(patch) = serde_json::from_slice::<Value>(&body) else {
                    write_json(&mut stream, 400, &json!({"ok": false, "error": "invalid_json"}));
                    return;
                };
                match write_vault_state(&shared.vaults_dir, card_id, vault_id, &patch) {
                    Ok(doc) => {
                        let summary = summarize_state(&doc);
                        write_json(&mut stream, 200, &json!({"ok": true, "state": doc, "summary": summary}));
                    }
                    Err(msg) => write_json(&mut stream, 400, &json!({"ok": false, "error": msg})),
                }
                return;
            }
        }
        if matches!(method, "GET" | "HEAD") {
            let head_only = method == "HEAD";
            if let Some(fk) = rest.strip_prefix("fonts/") {
                if let Some(fp) = resolve_font(fk) {
                    stream_file(&mut stream, &fp, headers.get("range").map(String::as_str), head_only);
                } else {
                    write_json(&mut stream, 404, &json!({"error": "font_not_found"}));
                }
                return;
            }
            if let Some(data_rel) = rest.strip_prefix("data/") {
                if !data_rel.starts_with("vaults/") && !data_rel.starts_with('.') {
                    if let Ok(fp) = resolve_under_root(&shared.data_dir, data_rel) {
                        stream_file(&mut stream, &fp, headers.get("range").map(String::as_str), head_only);
                        return;
                    }
                }
                write_json(&mut stream, 404, &json!({"error": "data_not_found"}));
                return;
            }
            let asset_dir = vault["asset_dir"].as_str().unwrap_or("");
            if !asset_dir.is_empty() && is_safe_rel_path(asset_dir) {
                let asset_rel = strip_prefix_dir(rest.strip_prefix("assets/").unwrap_or(rest), asset_dir);
                if let Ok(fp) = resolve_under_root(&card_dir.join(asset_dir), asset_rel) {
                    stream_file(&mut stream, &fp, headers.get("range").map(String::as_str), head_only);
                    return;
                }
            }
        }
    }

    write_json(&mut stream, 404, &json!({"error": "not_found"}));
}

// ==================== 通用只读/可控 SQLite 数据仓与信源配置桥接（零新增 Cargo 依赖） ====================

#[derive(Clone, Debug)]
pub struct DatastoreBinding {
    pub vault: Value,
    pub db_path: Option<PathBuf>,
    pub sources_file: Option<PathBuf>,
    pub producer_card: Option<String>,
    pub producer_step: Option<String>,
}

impl DatastoreBinding {
    pub fn to_meta_json(&self) -> Value {
        let db_str = self
            .db_path
            .as_ref()
            .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned());
        let src_str = self
            .sources_file
            .as_ref()
            .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned());
        json!({
            "db_path": db_str,
            "db_exists": self.db_path.as_ref().is_some_and(|p| p.is_file()),
            "sources_file": src_str,
            "sources_exists": self.sources_file.as_ref().is_some_and(|p| p.is_file()),
            "producer_card": self.producer_card,
            "producer_step": self.producer_step,
        })
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn strip_win_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

fn resolve_workspace_root(cards_root: &Path, workspace_hint: &Path) -> PathBuf {
    let c_cards = cards_root.canonicalize().unwrap_or_else(|_| cards_root.to_path_buf());
    let c_hint = workspace_hint.canonicalize().unwrap_or_else(|_| workspace_hint.to_path_buf());
    if c_cards.starts_with(&c_hint) {
        return strip_win_verbatim(&c_hint);
    }
    if let Some(parent) = c_cards.parent() {
        return strip_win_verbatim(parent);
    }
    strip_win_verbatim(&c_cards)
}

fn resolve_jailed_rel_path(base_dir: &Path, rel: &str, jail_root: &Path) -> Result<PathBuf, String> {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.len() > 260 || trimmed.contains('\0') {
        return Err("路径配置不合法".into());
    }
    let raw_p = Path::new(trimmed);
    if raw_p.is_absolute() || trimmed.contains(':') {
        return Err("外挂数据仓仅允许工作区内的相对路径".into());
    }
    let canon_base = strip_win_verbatim(&base_dir.canonicalize().unwrap_or_else(|_| base_dir.to_path_buf()));
    let canon_jail = strip_win_verbatim(&jail_root.canonicalize().unwrap_or_else(|_| jail_root.to_path_buf()));
    let candidate = normalize_lexical(&canon_base.join(raw_p));
    // Verify canonicalized nearest existing ancestor stays inside jail_root
    let mut probe = candidate.as_path();
    let mut suffix_parts = Vec::new();
    while !probe.exists() {
        let Some(name) = probe.file_name() else {
            return Err("路径超出工作区范围".into());
        };
        suffix_parts.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return Err("路径超出工作区范围".into());
        };
        probe = parent;
    }
    let canon_existing = strip_win_verbatim(&probe.canonicalize().map_err(|_| "路径解析失败".to_owned())?);
    if !canon_existing.starts_with(&canon_jail) {
        return Err("拒绝越界访问工作区外文件".into());
    }
    let mut rebuilt = canon_existing;
    for part in suffix_parts.into_iter().rev() {
        rebuilt.push(part);
    }
    if !rebuilt.starts_with(&canon_jail) {
        return Err("拒绝越界访问工作区外文件".into());
    }
    Ok(rebuilt)
}

pub fn resolve_datastore_binding(
    cards_root: &Path,
    workspace_hint: &Path,
    card_id: &str,
    vault_id: &str,
) -> Result<DatastoreBinding, String> {
    let (card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let workspace_root = resolve_workspace_root(cards_root, workspace_hint);

    let db_path = if let Some(rel) = vault["db_path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(resolve_jailed_rel_path(&card_dir, rel, &workspace_root)?)
    } else {
        let cands = [
            card_dir.join("news.db"),
            workspace_root.join("news-data").join("news.db"),
            workspace_root.join("data").join("news.db"),
        ];
        cands
            .into_iter()
            .find(|p| p.is_file())
            .or_else(|| Some(workspace_root.join("news-data").join("news.db")))
    };

    let sources_file = if let Some(rel) = vault["sources_file"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(resolve_jailed_rel_path(&card_dir, rel, &workspace_root)?)
    } else {
        let cands = [
            card_dir.join("sources.json"),
            cards_root.join("news-harvester").join("sources.json"),
        ];
        cands.into_iter().find(|p| p.is_file())
    };

    let producer_card = vault["producer_card"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && is_safe_slug(s))
        .map(str::to_owned);
    let producer_step = vault["producer_step"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && is_safe_slug(s))
        .map(str::to_owned);

    Ok(DatastoreBinding {
        vault,
        db_path,
        sources_file,
        producer_card,
        producer_step,
    })
}

const DATASTORE_BRIDGE_PY: &str = r#"
import json, os, sqlite3, sys
from pathlib import Path

req = json.loads((sys.stdin.buffer.read().decode("utf-8") or "{}"))
action = str(req.get("action") or "query")
db_raw = str(req.get("db_path") or "").strip()
db_path = Path(db_raw) if db_raw else None

if not db_path or not db_path.is_file():
    out = {
        "ok": True,
        "db_exists": False,
        "db_size_bytes": 0,
        "db_mtime_epoch": 0,
        "tables": [],
        "active_table": "",
        "mode": "empty",
        "columns": [],
        "total_rows": 0,
        "matched_rows": 0,
        "items": [],
        "sources_facets": [],
        "flag_counts": {"all": 0, "pinned": 0, "ignored": 0},
        "source_states": [],
    }
    sys.stdout.buffer.write(json.dumps(out, ensure_ascii=False).encode("utf-8"))
    sys.stdout.buffer.flush()
    raise SystemExit(0)

st = db_path.stat()
conn = sqlite3.connect(str(db_path), timeout=12.0)
conn.row_factory = sqlite3.Row
conn.execute("PRAGMA busy_timeout=8000;")

def q_ident(name: str) -> str:
    return '"' + str(name).replace('"', '""') + '"'

tables_raw = [
    r[0] for r in conn.execute(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name ASC"
    ).fetchall()
]

if action == "set_flag":
    flag = str(req.get("flag") or "normal").strip()
    if flag not in ("normal", "pinned", "ignored"):
        raise ValueError(f"非法标记值: {flag}")
    updated = 0
    row_id = req.get("id")
    cluster_id = str(req.get("cluster_id") or "").strip()
    if "news_items" in tables_raw and row_id is not None:
        cur = conn.execute("UPDATE news_items SET editorial_flag = ? WHERE id = ?", (flag, int(row_id)))
        updated += cur.rowcount
        if not cluster_id:
            r = conn.execute("SELECT cluster_id FROM news_items WHERE id = ?", (int(row_id),)).fetchone()
            if r and r[0]:
                cluster_id = str(r[0])
    if "story_clusters" in tables_raw and cluster_id:
        cur = conn.execute("UPDATE story_clusters SET editorial_flag = ? WHERE cluster_id = ?", (flag, cluster_id))
        updated += cur.rowcount
        if "news_items" in tables_raw and row_id is None:
            conn.execute("UPDATE news_items SET editorial_flag = ? WHERE cluster_id = ?", (flag, cluster_id))
    conn.commit()
    out = {"ok": True, "updated": updated, "flag": flag}
    sys.stdout.buffer.write(json.dumps(out, ensure_ascii=False).encode("utf-8"))
    sys.stdout.buffer.flush()
    raise SystemExit(0)

tables_info = []
row_counts = {}
for t in tables_raw:
    try:
        cnt = int(conn.execute(f"SELECT COUNT(*) FROM {q_ident(t)}").fetchone()[0])
    except Exception:
        cnt = 0
    row_counts[t] = cnt
    tables_info.append({"name": t, "rows": cnt})

# Prefer meaningful default table: non-empty story_clusters -> news_items -> first non-empty -> first
req_table = str(req.get("table") or "").strip()
if req_table and req_table in tables_raw:
    active_table = req_table
elif "story_clusters" in tables_raw and row_counts.get("story_clusters", 0) > 0:
    active_table = "story_clusters"
elif "news_items" in tables_raw:
    active_table = "news_items"
else:
    active_table = next((t for t in tables_raw if row_counts.get(t, 0) > 0), tables_raw[0] if tables_raw else "")

source_states = []
if "source_states" in tables_raw:
    try:
        source_states = [dict(r) for r in conn.execute("SELECT * FROM source_states ORDER BY name ASC").fetchall()]
    except Exception:
        source_states = []

q = str(req.get("q") or "").strip()
source_filter = str(req.get("source") or "").strip()
flag_filter = str(req.get("flag") or "").strip()
limit = max(1, min(int(req.get("limit") or 60), 200))
offset = max(0, int(req.get("offset") or 0))

sources_facets = []
flag_counts = {"all": row_counts.get(active_table, 0), "pinned": 0, "ignored": 0}
columns = []
items = []
matched_rows = 0
mode = "generic_table"

if active_table == "news_items":
    mode = "news_rich"
    cols_set = {r[1] for r in conn.execute("PRAGMA table_info(news_items)").fetchall()}
    columns = list(cols_set)
    where, params = [], []
    if q:
        like = f"%{q}%"
        search_cols = [c for c in ("title", "zh_title", "source", "category", "summary", "key_takeaway", "url", "primary_source_url") if c in cols_set]
        if search_cols:
            where.append("(" + " OR ".join(f"COALESCE({q_ident(c)},'') LIKE ?" for c in search_cols) + ")")
            params.extend([like] * len(search_cols))
    if source_filter and "source" in cols_set:
        where.append("source = ?")
        params.append(source_filter)
    if flag_filter in ("normal", "pinned", "ignored") and "editorial_flag" in cols_set:
        where.append("editorial_flag = ?")
        params.append(flag_filter)
    w_sql = (" WHERE " + " AND ".join(where)) if where else ""
    matched_rows = int(conn.execute(f"SELECT COUNT(*) FROM news_items{w_sql}", params).fetchone()[0])
    order_sql = (
        "CASE editorial_flag WHEN 'pinned' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, score DESC, fetched_at DESC, id DESC"
        if {"editorial_flag", "score", "fetched_at"}.issubset(cols_set)
        else "id DESC"
    )
    rows = conn.execute(f"SELECT * FROM news_items{w_sql} ORDER BY {order_sql} LIMIT ? OFFSET ?", params + [limit, offset]).fetchall()
    cids = list({str(r["cluster_id"]) for r in rows if "cluster_id" in cols_set and r["cluster_id"]})
    quotes_by_cid, assets_by_cid = {}, {}
    if cids and "evidence_quotes" in tables_raw:
        ph = ",".join("?" for _ in cids)
        for qr in conn.execute(f"SELECT * FROM evidence_quotes WHERE cluster_id IN ({ph}) ORDER BY score DESC, id ASC", cids).fetchall():
            quotes_by_cid.setdefault(str(qr["cluster_id"]), []).append(dict(qr))
    if cids and "evidence_assets" in tables_raw:
        ph = ",".join("?" for _ in cids)
        for ar in conn.execute(f"SELECT * FROM evidence_assets WHERE cluster_id IN ({ph}) ORDER BY id ASC", cids).fetchall():
            assets_by_cid.setdefault(str(ar["cluster_id"]), []).append(dict(ar))
    for r in rows:
        d = dict(r)
        if isinstance(d.get("content"), str) and len(d["content"]) > 1200:
            d["content"] = d["content"][:1200] + "…"
        cid = str(d.get("cluster_id") or "")
        d["quotes"] = quotes_by_cid.get(cid, [])[:5]
        d["assets"] = assets_by_cid.get(cid, [])[:4]
        items.append(d)
    if "source" in cols_set:
        sources_facets = [
            {"name": str(r[0] or "未分类"), "count": int(r[1])}
            for r in conn.execute("SELECT source, COUNT(*) AS cnt FROM news_items GROUP BY source ORDER BY cnt DESC, source ASC").fetchall()
        ]
    if "editorial_flag" in cols_set:
        flag_counts = {
            "all": row_counts.get("news_items", 0),
            "pinned": int(conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='pinned'").fetchone()[0]),
            "ignored": int(conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='ignored'").fetchone()[0]),
        }
elif active_table == "story_clusters":
    mode = "news_rich"
    cols_set = {r[1] for r in conn.execute("PRAGMA table_info(story_clusters)").fetchall()}
    columns = list(cols_set)
    where, params = [], []
    if q:
        like = f"%{q}%"
        search_cols = [c for c in ("headline", "zh_headline", "summary", "key_takeaway", "primary_source_name", "primary_source_url", "category") if c in cols_set]
        if search_cols:
            where.append("(" + " OR ".join(f"COALESCE({q_ident(c)},'') LIKE ?" for c in search_cols) + ")")
            params.extend([like] * len(search_cols))
    if source_filter and "primary_source_name" in cols_set:
        where.append("primary_source_name = ?")
        params.append(source_filter)
    if flag_filter in ("normal", "pinned", "ignored") and "editorial_flag" in cols_set:
        where.append("editorial_flag = ?")
        params.append(flag_filter)
    w_sql = (" WHERE " + " AND ".join(where)) if where else ""
    matched_rows = int(conn.execute(f"SELECT COUNT(*) FROM story_clusters{w_sql}", params).fetchone()[0])
    rows = conn.execute(
        f"SELECT * FROM story_clusters{w_sql} ORDER BY CASE editorial_flag WHEN 'pinned' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, heat_score DESC, last_seen_at DESC LIMIT ? OFFSET ?",
        params + [limit, offset],
    ).fetchall()
    for r in rows:
        d = dict(r)
        d["title"] = d.get("zh_headline") or d.get("headline") or ""
        d["source"] = d.get("primary_source_name") or ""
        d["url"] = d.get("primary_source_url") or ""
        d["score"] = d.get("heat_score") or 0
        d["fetched_at"] = d.get("last_seen_at") or 0
        items.append(d)
    if "primary_source_name" in cols_set:
        sources_facets = [
            {"name": str(r[0] or "未分类"), "count": int(r[1])}
            for r in conn.execute("SELECT primary_source_name, COUNT(*) AS cnt FROM story_clusters GROUP BY primary_source_name ORDER BY cnt DESC").fetchall()
        ]
    if "editorial_flag" in cols_set:
        flag_counts = {
            "all": row_counts.get("story_clusters", 0),
            "pinned": int(conn.execute("SELECT COUNT(*) FROM story_clusters WHERE editorial_flag='pinned'").fetchone()[0]),
            "ignored": int(conn.execute("SELECT COUNT(*) FROM story_clusters WHERE editorial_flag='ignored'").fetchone()[0]),
        }
elif active_table:
    mode = "generic_table"
    col_rows = conn.execute(f"PRAGMA table_info({q_ident(active_table)})").fetchall()
    columns = [r[1] for r in col_rows]
    where, params = [], []
    if q and columns:
        like = f"%{q}%"
        where.append("(" + " OR ".join(f"CAST(COALESCE({q_ident(c)},'') AS TEXT) LIKE ?" for c in columns[:10]) + ")")
        params.extend([like] * min(len(columns), 10))
    w_sql = (" WHERE " + " AND ".join(where)) if where else ""
    matched_rows = int(conn.execute(f"SELECT COUNT(*) FROM {q_ident(active_table)}{w_sql}", params).fetchone()[0])
    rows = conn.execute(f"SELECT * FROM {q_ident(active_table)}{w_sql} LIMIT ? OFFSET ?", params + [limit, offset]).fetchall()
    for r in rows:
        d = {}
        for k in r.keys():
            v = r[k]
            if isinstance(v, bytes):
                d[k] = f"<blob {len(v)}B>"
            elif isinstance(v, str) and len(v) > 600:
                d[k] = v[:600] + "…"
            else:
                d[k] = v
        items.append(d)

out = {
    "ok": True,
    "db_exists": True,
    "db_size_bytes": int(st.st_size),
    "db_mtime_epoch": int(st.st_mtime),
    "tables": tables_info,
    "active_table": active_table,
    "mode": mode,
    "columns": columns,
    "total_rows": row_counts.get(active_table, 0),
    "matched_rows": matched_rows,
    "items": items,
    "sources_facets": sources_facets,
    "flag_counts": flag_counts,
    "source_states": source_states,
}
sys.stdout.buffer.write(json.dumps(out, ensure_ascii=False).encode("utf-8"))
sys.stdout.buffer.flush()
"#;

fn find_python_bin() -> String {
    env::var("CF_PYTHON_BIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| if cfg!(windows) { "python".to_owned() } else { "python3".to_owned() })
}

fn run_datastore_python(payload: &Value) -> Result<Value, String> {
    let py = find_python_bin();
    let mut cmd = Command::new(&py);
    cmd.args(["-B", "-c", DATASTORE_BRIDGE_PY])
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
        .map_err(|e| format!("启动 Python ({py}) 访问数据仓失败：{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let _ = stdin.write_all(&bytes);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("读取数据仓响应失败：{e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("读取 SQLite 数据仓失败：{}", err.trim()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("解析数据仓结果失败：{e}"))
}

fn validate_and_normalize_sources_config(input: &Value, existing: Option<&Value>) -> Result<Value, String> {
    let raw_sources = input["sources"]
        .as_array()
        .ok_or_else(|| "信源配置缺少 sources 数组".to_owned())?;
    if raw_sources.len() > 80 {
        return Err("单次最多配置 80 条信源".into());
    }
    let mut seen_ids = std::collections::BTreeSet::new();
    let mut norm_sources = Vec::with_capacity(raw_sources.len());
    for (idx, item) in raw_sources.iter().enumerate() {
        let obj = item.as_object().ok_or_else(|| format!("第 {} 条信源格式无效", idx + 1))?;
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 120)
            .ok_or_else(|| format!("第 {} 条信源缺少名称", idx + 1))?;
        let url = obj
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| (s.starts_with("http://") || s.starts_with("https://")) && s.len() <= 512)
            .ok_or_else(|| format!("信源「{name}」的抓取地址必须以 http:// 或 https:// 开头"))?;
        let raw_id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let mut id = if is_safe_slug(raw_id) {
            raw_id.to_owned()
        } else {
            let slug: String = name
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .to_owned();
            if is_safe_slug(&slug) {
                slug
            } else {
                format!("src-{}", idx + 1)
            }
        };
        if !seen_ids.insert(id.clone()) {
            id = format!("{id}-{}", idx + 1);
            seen_ids.insert(id.clone());
        }
        let adapter = obj
            .get("adapter")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 32)
            .unwrap_or("rss");
        let category = obj
            .get("category")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 40)
            .unwrap_or("general");
        let tier = obj.get("tier").and_then(Value::as_u64).unwrap_or(2).clamp(1, 3);
        let weight = obj
            .get("weight")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .unwrap_or(2.0)
            .clamp(0.1, 10.0);
        let interval_mins = obj
            .get("interval_mins")
            .and_then(Value::as_u64)
            .unwrap_or(60)
            .clamp(5, 1440);
        let max_items = obj
            .get("max_items")
            .and_then(Value::as_u64)
            .unwrap_or(12)
            .clamp(1, 100);
        let require_ai_match = obj.get("require_ai_match").and_then(Value::as_bool).unwrap_or(false);

        let mut rec = json!({
            "id": id,
            "name": name,
            "adapter": adapter,
            "url": url,
            "tier": tier,
            "weight": weight,
            "category": category,
            "interval_mins": interval_mins,
            "max_items": max_items,
            "require_ai_match": require_ai_match,
        });
        if let Some(ms) = obj.get("min_score").and_then(Value::as_u64) {
            rec["min_score"] = json!(ms.min(10_000));
        }
        if let Some(en) = obj.get("enabled").and_then(Value::as_bool) {
            if !en {
                rec["enabled"] = json!(false);
            }
        }
        norm_sources.push(rec);
    }

    let mut out = existing
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    out.insert("sources".into(), Value::Array(norm_sources));

    for kw_key in ["ai_relevance_keywords", "noise_keywords"] {
        if let Some(arr) = input.get(kw_key).and_then(Value::as_array) {
            let cleaned: Vec<Value> = arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 80)
                .take(200)
                .map(|s| Value::String(s.to_owned()))
                .collect();
            out.insert(kw_key.into(), Value::Array(cleaned));
        }
    }
    Ok(Value::Object(out))
}

pub fn query_datastore(
    cards_root: &Path,
    runs_root: &Path,
    card_id: &str,
    vault_id: &str,
    params: &Value,
) -> Result<Value, String> {
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let binding = resolve_datastore_binding(cards_root, ws_hint, card_id, vault_id)?;
    let db_str = binding
        .db_path
        .as_ref()
        .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned())
        .unwrap_or_default();
    let py_req = json!({
        "action": "query",
        "db_path": db_str,
        "table": params["table"].as_str().unwrap_or(""),
        "q": params["q"].as_str().unwrap_or(""),
        "source": params["source"].as_str().unwrap_or(""),
        "flag": params["flag"].as_str().unwrap_or(""),
        "limit": params["limit"].as_u64().unwrap_or(60),
        "offset": params["offset"].as_u64().unwrap_or(0),
    });
    let mut res = run_datastore_python(&py_req)?;
    let src_cfg = binding
        .sources_file
        .as_ref()
        .filter(|p| p.is_file())
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    res["vault"] = binding.vault.clone();
    res["db_path"] = json!(db_str);
    res["sources_file"] = json!(binding
        .sources_file
        .as_ref()
        .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned())
        .unwrap_or_default());
    res["sources_exists"] = json!(binding.sources_file.as_ref().is_some_and(|p| p.is_file()));
    res["sources_config"] = src_cfg.unwrap_or(Value::Null);
    res["producer_card"] = json!(binding.producer_card);
    res["producer_step"] = json!(binding.producer_step);
    Ok(res)
}

pub fn mutate_datastore(
    cards_root: &Path,
    runs_root: &Path,
    card_id: &str,
    vault_id: &str,
    req: &Value,
) -> Result<Value, String> {
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let binding = resolve_datastore_binding(cards_root, ws_hint, card_id, vault_id)?;
    let action = req["action"].as_str().unwrap_or("").trim();
    match action {
        "set_flag" => {
            let db_path = binding
                .db_path
                .as_ref()
                .filter(|p| p.is_file())
                .ok_or_else(|| "数据仓 .db 文件尚未生成，请先执行一次数据采集".to_owned())?;
            let py_req = json!({
                "action": "set_flag",
                "db_path": db_path.to_string_lossy().trim_start_matches(r"\\?\"),
                "id": req.get("id").cloned().unwrap_or(Value::Null),
                "cluster_id": req["cluster_id"].as_str().unwrap_or(""),
                "flag": req["flag"].as_str().unwrap_or("normal"),
            });
            run_datastore_python(&py_req)
        }
        "save_sources" => {
            let sources_path = binding
                .sources_file
                .as_ref()
                .ok_or_else(|| "该数据仓未声明可编辑的信源配置文件（sources_file）".to_owned())?;
            let existing = fs::read_to_string(sources_path)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let payload = req
                .get("sources_config")
                .filter(|v| v.is_object())
                .ok_or_else(|| "缺少 sources_config 对象".to_owned())?;
            let normalized = validate_and_normalize_sources_config(payload, existing.as_ref())?;
            if let Some(parent) = sources_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建信源配置目录失败：{e}"))?;
            }
            let bytes = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
            let tmp = sources_path.with_extension(format!(
                "json.tmp.{}",
                MEDIA_SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::write(&tmp, &bytes).map_err(|e| format!("写入临时信源配置失败：{e}"))?;
            if fs::rename(&tmp, sources_path).is_err() {
                let _ = fs::remove_file(sources_path);
                fs::rename(&tmp, sources_path).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    format!("保存信源配置失败：{e}")
                })?;
            }
            Ok(json!({
                "ok": true,
                "sources_file": sources_path.to_string_lossy().trim_start_matches(r"\\?\"),
                "sources_config": normalized,
            }))
        }
        _ => Err(format!("不支持的数据仓操作：{action}")),
    }
}

// ==================== 会话本机媒体路径安全解析与系统打开（防越界、防可执行注入） ====================

fn parse_local_file_reference(raw: &str) -> Option<PathBuf> {
    let mut s = raw.trim();
    if s.is_empty() || s.contains('\0') {
        return None;
    }
    if let Some((head, _)) = s.split_once('#') {
        s = head;
    }
    if let Some((head, _)) = s.split_once('?') {
        s = head;
    }
    let decoded = if let Some(rest) = s
        .strip_prefix("file:///")
        .or_else(|| s.strip_prefix("FILE:///"))
    {
        let dec = percent_decode(rest);
        // Windows: file:///C:/foo -> C:/foo ; Unix: file:///home/foo -> /home/foo
        if dec.len() >= 2 && dec.as_bytes()[0].is_ascii_alphabetic() && dec.as_bytes()[1] == b':' {
            dec
        } else if cfg!(windows) {
            dec
        } else {
            format!("/{dec}")
        }
    } else if let Some(rest) = s
        .strip_prefix("file://")
        .or_else(|| s.strip_prefix("FILE://"))
    {
        percent_decode(rest)
    } else {
        s.to_owned()
    };
    let t = decoded.trim();
    if t.is_empty() {
        return None;
    }
    Some(PathBuf::from(t))
}

fn allowed_local_roots(cards_root: &Path, workspace_root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for p in [workspace_root.to_path_buf(), cards_root.to_path_buf(), env::temp_dir()] {
        if let Ok(c) = p.canonicalize() {
            roots.push(strip_win_verbatim(&c));
        }
    }
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from);
    if let Some(h) = home {
        for sub in [".gemini", ".claude", ".codex", "Downloads"] {
            let cand = h.join(sub);
            if let Ok(c) = cand.canonicalize() {
                roots.push(strip_win_verbatim(&c));
            }
        }
    }
    roots
}

fn resolve_allowed_local_file(
    cards_root: &Path,
    workspace_root: &Path,
    card_id: Option<&str>,
    raw: &str,
) -> Option<PathBuf> {
    let parsed = parse_local_file_reference(raw)?;
    let candidate = if parsed.is_absolute() {
        parsed
    } else {
        let rel = raw.trim().trim_start_matches("./").trim_start_matches('/');
        if !is_safe_rel_path(rel) {
            return None;
        }
        let mut tries = Vec::new();
        if let Some(cid) = card_id.filter(|c| is_safe_slug(c)) {
            if let Some(cdir) = resolve_card_dir(cards_root, cid) {
                tries.push(cdir.join(rel));
            }
        }
        tries.push(cards_root.join(rel));
        tries.push(workspace_root.join(rel));
        tries.into_iter().find(|p| p.is_file())?
    };
    let canon = candidate.canonicalize().ok()?;
    if !canon.is_file() {
        return None;
    }
    let clean = strip_win_verbatim(&canon);
    let roots = allowed_local_roots(cards_root, workspace_root);
    if roots.iter().any(|r| clean.starts_with(r)) {
        Some(canon)
    } else {
        None
    }
}

pub fn open_local_file_in_os(
    cards_root: &Path,
    runs_root: &Path,
    card_id: Option<&str>,
    raw_path: &str,
    reveal: bool,
) -> Result<Value, String> {
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let workspace_root = resolve_workspace_root(cards_root, ws_hint);
    let canon = resolve_allowed_local_file(cards_root, &workspace_root, card_id, raw_path)
        .ok_or_else(|| "文件不存在或不在允许打开的工作区/临时目录范围内".to_owned())?;
    let clean = strip_win_verbatim(&canon);

    if !reveal {
        let ext = clean
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(
            ext.as_str(),
            "exe" | "bat" | "cmd" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "msi"
                | "msp" | "com" | "scr" | "hta" | "cpl" | "pif" | "reg" | "sh" | "command" | "app"
        ) {
            return Err("安全限制：禁止通过聊天链接直接执行脚本或可执行文件（请使用「打开所在文件夹」查看）".into());
        }
    }

    #[cfg(windows)]
    {
        let mut cmd = Command::new("explorer.exe");
        if reveal {
            cmd.arg(format!("/select,{}", clean.display()));
        } else {
            cmd.arg(&clean);
        }
        cmd.spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        if reveal {
            cmd.arg("-R");
        }
        cmd.arg(&clean);
        cmd.spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let target = if reveal {
            clean.parent().unwrap_or(&clean).to_path_buf()
        } else {
            clean.clone()
        };
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }

    Ok(json!({
        "ok": true,
        "path": clean.to_string_lossy(),
        "reveal": reveal,
    }))
}

// ==================== 平台原生：跨卡带共享媒体资产仓（media_vault）与人工接力（human_relay） ====================

const MAX_RELAY_UPLOAD_BYTES: usize = 80 * 1024 * 1024;
const MAX_RELAY_COPY_BYTES: u64 = 500 * 1024 * 1024;

fn now_epoch_secs_local() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_safe_relay_item_id(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() <= 96
        && !t.starts_with('.')
        && !t.contains("..")
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn classify_media_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => Some("image"),
        "mp4" | "mov" | "webm" => Some("video"),
        "mp3" | "wav" | "m4a" => Some("audio"),
        _ => None,
    }
}

fn atomic_write_json_local(path: &Path, val: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| format!("序列化 JSON 失败：{e}"))?;
    let tmp = path.with_extension(format!("json.tmp.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed)));
    fs::write(&tmp, &bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            fs::write(path, &bytes).map_err(|e| format!("写入目标文件失败：{e}"))?;
        }
    }
    Ok(())
}

fn decode_base64_media(raw: &str) -> Result<Vec<u8>, String> {
    let payload = if let Some((_, after)) = raw.split_once(";base64,") {
        after
    } else {
        raw
    };
    fn b64_val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = payload
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Err("上传文件数据为空".into());
    }
    let approx = (clean.len() / 4) * 3;
    if approx > MAX_RELAY_UPLOAD_BYTES + 3 {
        return Err("浏览器直传单文件超过 80MB 上限，请改用「扫描下载目录」一键填入大文件".into());
    }
    let mut padded = clean;
    while padded.len() % 4 != 0 {
        padded.push(b'=');
    }
    let mut out = Vec::with_capacity(padded.len() / 4 * 3);
    for ch in padded.chunks_exact(4) {
        let a = b64_val(ch[0]).ok_or_else(|| "Base64 数据损坏".to_owned())?;
        let b = b64_val(ch[1]).ok_or_else(|| "Base64 数据损坏".to_owned())?;
        out.push((a << 2) | (b >> 4));
        if ch[2] != b'=' {
            let c = b64_val(ch[2]).ok_or_else(|| "Base64 数据损坏".to_owned())?;
            out.push((b << 4) | (c >> 2));
            if ch[3] != b'=' {
                let d = b64_val(ch[3]).ok_or_else(|| "Base64 数据损坏".to_owned())?;
                out.push((c << 6) | d);
            }
        }
        if out.len() > MAX_RELAY_UPLOAD_BYTES {
            return Err("浏览器直传单文件超过 80MB 上限，请改用「扫描下载目录」一键填入大文件".into());
        }
    }
    Ok(out)
}

pub fn user_downloads_dir() -> Option<PathBuf> {
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)?;
    let dl = home.join("Downloads");
    if dl.is_dir() {
        Some(dl)
    } else {
        None
    }
}

pub fn relay_store_root(runs_root: &Path) -> PathBuf {
    let name = runs_root
        .file_name()
        .map(|n| format!("{}-relays", n.to_string_lossy()))
        .unwrap_or_else(|| "relay-relays".to_owned());
    runs_root.parent().unwrap_or(runs_root).join(name)
}

pub fn relay_card_dir(runs_root: &Path, card_id: &str) -> Result<PathBuf, String> {
    if !is_safe_slug(card_id) {
        return Err("卡带标识不合法".into());
    }
    Ok(relay_store_root(runs_root).join(card_id))
}

fn validate_allowed_media_source(
    cards_root: &Path,
    runs_root: &Path,
    raw_source: &str,
) -> Result<(PathBuf, String, &'static str, u64), String> {
    let parsed = parse_local_file_reference(raw_source)
        .ok_or_else(|| "无效的源文件路径".to_owned())?;
    let meta_link = fs::symlink_metadata(&parsed)
        .map_err(|_| "源文件不存在或不可读取".to_owned())?;
    if meta_link.file_type().is_symlink() {
        return Err("安全限制：拒绝导入符号链接文件".into());
    }
    let canon = parsed
        .canonicalize()
        .map_err(|_| "源文件不存在".to_owned())?;
    if !canon.is_file() {
        return Err("源路径不是普通文件".into());
    }
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let workspace_root = resolve_workspace_root(cards_root, ws_hint);
    let mut allowed = allowed_local_roots(cards_root, &workspace_root);
    if let Ok(c) = ws_hint.canonicalize() {
        allowed.push(strip_win_verbatim(&c));
    }
    let clean = strip_win_verbatim(&canon);
    if !allowed.iter().any(|r| clean.starts_with(r)) {
        return Err("安全限制：仅允许从下载目录、工作区或临时目录导入媒体素材".into());
    }
    let ext = clean
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let media_kind = classify_media_ext(&ext)
        .ok_or_else(|| format!("不支持的媒体格式 `.{ext}`，仅允许图片/视频/音频文件"))?;
    let size = canon.metadata().map(|m| m.len()).unwrap_or(0);
    if size == 0 || size > MAX_RELAY_COPY_BYTES {
        return Err("媒体文件为空或超过 500MB 上限".into());
    }
    Ok((clean, ext, media_kind, size))
}

pub fn resolve_media_vault_dir(
    cards_root: &Path,
    workspace_hint: &Path,
    card_id: Option<&str>,
    vault_id: &str,
) -> Result<PathBuf, String> {
    if !is_safe_slug(vault_id) {
        return Err("共享媒体仓 ID 不合法（仅允许小写字母/数字/短横线/下划线）".into());
    }
    let workspace_root = resolve_workspace_root(cards_root, workspace_hint);
    if let Some(cid) = card_id.filter(|c| is_safe_slug(c)) {
        if let Ok((card_dir, vault)) = find_vault_spec(cards_root, cid, vault_id) {
            if let Some(rel) = vault["vault_path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                if let Ok(jailed) = resolve_jailed_rel_path(&card_dir, rel, &workspace_root) {
                    return Ok(jailed);
                }
            }
        }
    }
    Ok(workspace_root.join("vaults").join(vault_id))
}

fn read_media_vault_manifest(vault_dir: &Path, vault_id: &str) -> Value {
    let mpath = vault_dir.join("manifest.json");
    if let Ok(raw) = fs::read_to_string(&mpath) {
        if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
            if !doc["items"].is_array() {
                doc["items"] = json!([]);
            }
            return doc;
        }
    }
    json!({
        "schema": "relay.media-vault/1",
        "vault_id": vault_id,
        "updated_at_epoch": 0,
        "items": []
    })
}

fn enrich_media_vault_item(srv: Option<&AuthorLocalServer>, vault_dir: &Path, item: &Value) -> Value {
    let mut obj = item.as_object().cloned().unwrap_or_default();
    let rel = obj.get("rel_file").and_then(Value::as_str).unwrap_or("");
    let full_path = if !rel.is_empty() && is_safe_rel_path(rel) {
        vault_dir.join(rel)
    } else if let Some(ap) = obj.get("abs_path").and_then(Value::as_str) {
        PathBuf::from(ap)
    } else {
        PathBuf::new()
    };
    let exists = full_path.is_file();
    let clean_path = if exists {
        strip_win_verbatim(&full_path.canonicalize().unwrap_or(full_path.clone()))
    } else {
        full_path
    };
    let url = if exists {
        srv.and_then(|s| s.register_relay_media_file(&clean_path))
    } else {
        None
    };
    obj.insert("exists".to_owned(), json!(exists));
    obj.insert("abs_path".to_owned(), json!(clean_path.to_string_lossy()));
    if let Some(u) = url {
        obj.insert("url".to_owned(), json!(u));
    }
    Value::Object(obj)
}

pub fn media_vault_list(
    srv: Option<&AuthorLocalServer>,
    cards_root: &Path,
    runs_root: &Path,
    card_id: Option<&str>,
    vault_id: &str,
    category: Option<&str>,
    locked_only: bool,
    q: Option<&str>,
) -> Result<Value, String> {
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let vdir = resolve_media_vault_dir(cards_root, ws_hint, card_id, vault_id)?;
    let doc = read_media_vault_manifest(&vdir, vault_id);
    let raw_items = doc["items"].as_array().cloned().unwrap_or_default();

    let cat_filter = category.map(str::trim).filter(|s| !s.is_empty() && *s != "all");
    let q_lower = q.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());

    let mut total_count = 0usize;
    let mut locked_count = 0usize;
    let mut cat_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut filtered = Vec::new();

    for it in &raw_items {
        let enriched = enrich_media_vault_item(srv, &vdir, it);
        if enriched["exists"].as_bool() != Some(true) {
            continue;
        }
        total_count += 1;
        let is_locked = enriched["locked_for_reuse"].as_bool().unwrap_or(false);
        if is_locked {
            locked_count += 1;
        }
        let cat = enriched["category"].as_str().unwrap_or("general").to_owned();
        *cat_counts.entry(cat.clone()).or_insert(0) += 1;

        if locked_only && !is_locked {
            continue;
        }
        if let Some(cf) = cat_filter {
            if cat != cf {
                continue;
            }
        }
        if let Some(ref ql) = q_lower {
            let hay = format!(
                "{} {} {} {}",
                enriched["name"].as_str().unwrap_or(""),
                enriched["prompt"].as_str().unwrap_or(""),
                enriched["category"].as_str().unwrap_or(""),
                enriched["tags"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default()
            )
            .to_ascii_lowercase();
            if !hay.contains(ql) {
                continue;
            }
        }
        filtered.push(enriched);
    }
    // 锁定优先，其次按更新时间倒序
    filtered.sort_by(|a, b| {
        let la = a["locked_for_reuse"].as_bool().unwrap_or(false);
        let lb = b["locked_for_reuse"].as_bool().unwrap_or(false);
        lb.cmp(&la).then_with(|| {
            let ta = a["updated_at_epoch"].as_u64().unwrap_or(0);
            let tb = b["updated_at_epoch"].as_u64().unwrap_or(0);
            tb.cmp(&ta)
        })
    });

    Ok(json!({
        "ok": true,
        "vault_id": vault_id,
        "vault_dir": strip_win_verbatim(&vdir).to_string_lossy(),
        "total_count": total_count,
        "locked_count": locked_count,
        "category_counts": cat_counts,
        "items": filtered,
    }))
}

pub fn media_vault_save(
    srv: Option<&AuthorLocalServer>,
    cards_root: &Path,
    runs_root: &Path,
    req: &Value,
) -> Result<Value, String> {
    let vault_id = req["vault_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_slug(s))
        .ok_or_else(|| "缺少合法的 vault_id".to_owned())?;
    let card_id = req["card_id"].as_str().filter(|s| is_safe_slug(s));
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let vdir = resolve_media_vault_dir(cards_root, ws_hint, card_id, vault_id)?;
    let assets_dir = vdir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("创建共享媒体仓目录失败：{e}"))?;

    let now = now_epoch_secs_local();
    let seq = MEDIA_SEQ.fetch_add(1, Ordering::Relaxed);
    let asset_id = req["asset_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_slug(s))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("ast_{now}_{seq}"));

    let (ext, media_kind, orig_name, size_bytes, dst_path) =
        if let Some(src_raw) = req["source_path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            let (src_clean, ext, media_kind, size) =
                validate_allowed_media_source(cards_root, runs_root, src_raw)?;
            let orig = src_clean
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("{asset_id}.{ext}"));
            let dst = assets_dir.join(format!("{asset_id}.{ext}"));
            fs::copy(&src_clean, &dst).map_err(|e| format!("复制到共享资产仓失败：{e}"))?;
            (ext, media_kind, orig, size, dst)
        } else if let Some(b64) = req["data_base64"].as_str().filter(|s| !s.trim().is_empty()) {
            let fname = req["file_name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("asset.png");
            let ext = Path::new(fname)
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| "png".to_owned());
            let media_kind = classify_media_ext(&ext)
                .ok_or_else(|| format!("不支持的媒体格式 `.{ext}`"))?;
            let bytes = decode_base64_media(b64)?;
            let dst = assets_dir.join(format!("{asset_id}.{ext}"));
            fs::write(&dst, &bytes).map_err(|e| format!("写入共享资产文件失败：{e}"))?;
            (ext, media_kind, fname.to_owned(), bytes.len() as u64, dst)
        } else {
            return Err("请提供 source_path 或 data_base64 上传媒体文件".into());
        };

    let rel_file = format!("assets/{asset_id}.{ext}");
    let clean_dst = strip_win_verbatim(&dst_path.canonicalize().unwrap_or(dst_path));
    let raw_name = req["name"].as_str().map(str::trim).unwrap_or("");
    let name = if raw_name.is_empty() {
        Path::new(&orig_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&asset_id)
            .to_owned()
    } else {
        raw_name.chars().take(80).collect()
    };
    let category = req["category"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 32)
        .unwrap_or("character")
        .to_owned();
    let prompt = req["prompt"]
        .as_str()
        .map(|s| s.trim().chars().take(2000).collect::<String>())
        .unwrap_or_default();
    let tags: Vec<String> = req["tags"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(12)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let locked_for_reuse = req["locked_for_reuse"].as_bool().unwrap_or(true);

    let entry = json!({
        "id": asset_id,
        "name": name,
        "category": category,
        "tags": tags,
        "prompt": prompt,
        "media_kind": media_kind,
        "ext": ext,
        "orig_name": orig_name,
        "rel_file": rel_file,
        "abs_path": clean_dst.to_string_lossy(),
        "size_bytes": size_bytes,
        "locked_for_reuse": locked_for_reuse,
        "source_card_id": card_id.unwrap_or(""),
        "source_step_id": req["source_step_id"].as_str().unwrap_or(""),
        "source_item_id": req["source_item_id"].as_str().unwrap_or(""),
        "created_at_epoch": now,
        "updated_at_epoch": now,
    });

    let mut doc = read_media_vault_manifest(&vdir, vault_id);
    if let Some(arr) = doc["items"].as_array_mut() {
        if let Some(pos) = arr.iter().position(|x| x["id"].as_str() == Some(asset_id.as_str())) {
            arr[pos] = entry.clone();
        } else {
            arr.push(entry.clone());
        }
    }
    doc["updated_at_epoch"] = json!(now);
    atomic_write_json_local(&vdir.join("manifest.json"), &doc)?;

    let enriched = enrich_media_vault_item(srv, &vdir, &entry);
    let list_res = media_vault_list(srv, cards_root, runs_root, card_id, vault_id, None, false, None)?;
    Ok(json!({
        "ok": true,
        "vault_id": vault_id,
        "asset": enriched,
        "total_count": list_res["total_count"],
        "locked_count": list_res["locked_count"],
        "items": list_res["items"],
    }))
}

pub fn media_vault_mutate(
    srv: Option<&AuthorLocalServer>,
    cards_root: &Path,
    runs_root: &Path,
    req: &Value,
) -> Result<Value, String> {
    let vault_id = req["vault_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_slug(s))
        .ok_or_else(|| "缺少合法的 vault_id".to_owned())?;
    let card_id = req["card_id"].as_str().filter(|s| is_safe_slug(s));
    let asset_id = req["asset_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "缺少 asset_id".to_owned())?;
    let action = req["action"].as_str().unwrap_or("toggle_lock").trim();

    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let vdir = resolve_media_vault_dir(cards_root, ws_hint, card_id, vault_id)?;
    let mut doc = read_media_vault_manifest(&vdir, vault_id);
    let now = now_epoch_secs_local();

    let arr = doc["items"]
        .as_array_mut()
        .ok_or_else(|| "共享仓清单损坏".to_owned())?;
    let pos = arr
        .iter()
        .position(|x| x["id"].as_str() == Some(asset_id))
        .ok_or_else(|| format!("共享仓中未找到资产 `{asset_id}`"))?;

    match action {
        "toggle_lock" => {
            let cur = arr[pos]["locked_for_reuse"].as_bool().unwrap_or(false);
            let next = req["locked_for_reuse"].as_bool().unwrap_or(!cur);
            arr[pos]["locked_for_reuse"] = json!(next);
            arr[pos]["updated_at_epoch"] = json!(now);
        }
        "update" => {
            if let Some(n) = req["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                arr[pos]["name"] = json!(n.chars().take(80).collect::<String>());
            }
            if let Some(c) = req["category"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                arr[pos]["category"] = json!(c);
            }
            if let Some(p) = req["prompt"].as_str() {
                arr[pos]["prompt"] = json!(p.trim().chars().take(2000).collect::<String>());
            }
            if let Some(l) = req["locked_for_reuse"].as_bool() {
                arr[pos]["locked_for_reuse"] = json!(l);
            }
            if let Some(tags) = req["tags"].as_array() {
                arr[pos]["tags"] = Value::Array(tags.clone());
            }
            arr[pos]["updated_at_epoch"] = json!(now);
        }
        "delete" => {
            let removed = arr.remove(pos);
            if let Some(rel) = removed["rel_file"].as_str().filter(|s| is_safe_rel_path(s)) {
                let fp = vdir.join(rel);
                if fp.is_file() {
                    let _ = fs::remove_file(&fp);
                }
            }
        }
        _ => return Err(format!("不支持的共享仓操作：{action}")),
    }

    doc["updated_at_epoch"] = json!(now);
    atomic_write_json_local(&vdir.join("manifest.json"), &doc)?;
    media_vault_list(srv, cards_root, runs_root, card_id, vault_id, None, false, None)
}

fn read_relay_step_doc(runs_root: &Path, card_id: &str, step_id: &str) -> Result<Value, String> {
    if !is_safe_slug(step_id) {
        return Err("步骤标识不合法".into());
    }
    let dir = relay_card_dir(runs_root, card_id)?;
    let path = dir.join(format!("{step_id}.json"));
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
            if !doc["items"].is_object() {
                doc["items"] = json!({});
            }
            return Ok(doc);
        }
    }
    Ok(json!({
        "schema": "relay.human-relay-state/1",
        "card_id": card_id,
        "step_id": step_id,
        "updated_at_epoch": 0,
        "items": {}
    }))
}

pub fn relay_state_read(
    srv: Option<&AuthorLocalServer>,
    cards_root: &Path,
    runs_root: &Path,
    card_id: &str,
    step_id: &str,
    vault_id: Option<&str>,
    ref_paths: &[String],
) -> Result<Value, String> {
    let doc = read_relay_step_doc(runs_root, card_id, step_id)?;
    let mut enriched_items = serde_json::Map::new();
    let mut filled_count = 0usize;
    let mut approved_count = 0usize;
    let mut needs_tweak_count = 0usize;

    if let Some(map) = doc["items"].as_object() {
        for (item_id, rec) in map {
            let mut obj = rec.as_object().cloned().unwrap_or_default();
            let fp_str = obj.get("file_path").and_then(Value::as_str).unwrap_or("");
            let fp = PathBuf::from(fp_str);
            let exists = !fp_str.is_empty() && fp.is_file();
            if exists {
                filled_count += 1;
                if let Some(u) = srv.and_then(|s| s.register_relay_media_file(&fp)) {
                    obj.insert("url".to_owned(), json!(u));
                }
            }
            obj.insert("exists".to_owned(), json!(exists));
            match obj.get("status").and_then(Value::as_str).unwrap_or("pending") {
                "approved" if exists => approved_count += 1,
                "needs_tweak" => needs_tweak_count += 1,
                _ => {}
            }
            enriched_items.insert(item_id.clone(), Value::Object(obj));
        }
    }

    // 同时解析参考图缩略预览 URL
    let mut ref_urls = serde_json::Map::new();
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let workspace_root = resolve_workspace_root(cards_root, ws_hint);
    for raw in ref_paths.iter().take(48) {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(canon) = resolve_allowed_local_file(cards_root, &workspace_root, Some(card_id), t) {
            if let Some(u) = srv.and_then(|s| s.register_relay_media_file(&canon)) {
                let clean = strip_win_verbatim(&canon);
                ref_urls.insert(
                    raw.clone(),
                    json!({
                        "ok": true,
                        "url": u,
                        "path": clean.to_string_lossy(),
                        "name": clean.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    }),
                );
            }
        }
    }

    let locked_vault_assets = if let Some(vid) = vault_id.filter(|s| is_safe_slug(s)) {
        media_vault_list(srv, cards_root, runs_root, Some(card_id), vid, None, true, None)
            .ok()
            .and_then(|v| v.get("items").cloned())
            .unwrap_or_else(|| json!([]))
    } else {
        json!([])
    };

    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "step_id": step_id,
        "updated_at_epoch": doc["updated_at_epoch"],
        "summary": {
            "filled_count": filled_count,
            "approved_count": approved_count,
            "needs_tweak_count": needs_tweak_count,
        },
        "items": Value::Object(enriched_items),
        "ref_urls": Value::Object(ref_urls),
        "locked_vault_assets": locked_vault_assets,
    }))
}

pub fn relay_scan_downloads_in_dir(
    srv: Option<&AuthorLocalServer>,
    dir: &Path,
    media_kind_filter: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    if !dir.is_dir() {
        return Err(format!("下载目录不存在：{}", dir.display()));
    }
    let filter_kind = media_kind_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all" && *s != "mixed");
    let cap = limit.clamp(1, 36);
    let mut found: Vec<(u64, Value)> = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("读取下载目录失败：{e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(lmeta) = fs::symlink_metadata(&p) else { continue };
        if lmeta.file_type().is_symlink() || !lmeta.is_file() {
            continue;
        }
        let Some(name_os) = p.file_name() else { continue };
        let name = name_os.to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let Some(mk) = classify_media_ext(&ext) else { continue };
        if let Some(fk) = filter_kind {
            if mk != fk {
                continue;
            }
        }
        let size = lmeta.len();
        if size == 0 || size > MAX_RELAY_COPY_BYTES {
            continue;
        }
        let mtime = lmeta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let clean = strip_win_verbatim(&p.canonicalize().unwrap_or(p));
        let url = srv.and_then(|s| s.register_relay_media_file(&clean));
        found.push((
            mtime,
            json!({
                "name": name,
                "path": clean.to_string_lossy(),
                "ext": ext,
                "media_kind": mk,
                "size_bytes": size,
                "modified_epoch": mtime,
                "url": url,
            }),
        ));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.truncate(cap);
    let items: Vec<Value> = found.into_iter().map(|(_, v)| v).collect();
    Ok(json!({
        "ok": true,
        "downloads_dir": strip_win_verbatim(dir).to_string_lossy(),
        "count": items.len(),
        "items": items,
    }))
}

pub fn relay_scan_downloads(
    srv: Option<&AuthorLocalServer>,
    media_kind_filter: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let dir = user_downloads_dir().ok_or_else(|| "未找到当前用户的 Downloads 下载目录".to_owned())?;
    relay_scan_downloads_in_dir(srv, &dir, media_kind_filter, limit)
}

pub fn relay_submit_item(
    srv: Option<&AuthorLocalServer>,
    cards_root: &Path,
    runs_root: &Path,
    req: &Value,
) -> Result<Value, String> {
    let card_id = req["card_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_slug(s))
        .ok_or_else(|| "缺少合法的 card_id".to_owned())?;
    let step_id = req["step_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_slug(s))
        .ok_or_else(|| "缺少合法的 step_id".to_owned())?;
    let item_id = req["item_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| is_safe_relay_item_id(s))
        .ok_or_else(|| "缺少合法的 item_id".to_owned())?;

    let cdir = relay_card_dir(runs_root, card_id)?;
    let assets_dir = cdir.join("assets");
    fs::create_dir_all(&assets_dir).map_err(|e| format!("创建人工接力目录失败：{e}"))?;

    let mut doc = read_relay_step_doc(runs_root, card_id, step_id)?;
    let now = now_epoch_secs_local();
    let action = req["action"].as_str().unwrap_or("submit").trim();

    if action == "clear" {
        if let Some(map) = doc["items"].as_object_mut() {
            map.remove(item_id);
        }
        doc["updated_at_epoch"] = json!(now);
        atomic_write_json_local(&cdir.join(format!("{step_id}.json")), &doc)?;
        return relay_state_read(
            srv,
            cards_root,
            runs_root,
            card_id,
            step_id,
            req["vault_id"].as_str(),
            &[],
        );
    }

    let mut entry = doc["items"]
        .get(item_id)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let seq = MEDIA_SEQ.fetch_add(1, Ordering::Relaxed);
    let safe_file_id: String = item_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();

    // 若传入新文件（从 Downloads / 共享仓 / 拖拽上传），安全拷贝至本卡带接力资产目录
    if let Some(src_raw) = req["source_path"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        let (src_clean, ext, media_kind, size) =
            validate_allowed_media_source(cards_root, runs_root, src_raw)?;
        let orig = src_clean
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{safe_file_id}.{ext}"));
        let dst = assets_dir.join(format!("{step_id}__{safe_file_id}__{seq}.{ext}"));
        fs::copy(&src_clean, &dst).map_err(|e| format!("拷贝接力素材失败：{e}"))?;
        let clean_dst = strip_win_verbatim(&dst.canonicalize().unwrap_or(dst));
        entry.insert("file_path".to_owned(), json!(clean_dst.to_string_lossy()));
        entry.insert("orig_name".to_owned(), json!(orig));
        entry.insert("ext".to_owned(), json!(ext));
        entry.insert("media_kind".to_owned(), json!(media_kind));
        entry.insert("size_bytes".to_owned(), json!(size));
        if req["status"].as_str().is_none() {
            // 传入新素材默认进入 approved（若是复用共享仓资产）或 pending（刚上传待确认，也可由前端默认 approved）
            let def_st = if req["vault_asset_id"].as_str().is_some_and(|s| !s.is_empty()) {
                "approved"
            } else {
                "pending"
            };
            entry.insert("status".to_owned(), json!(def_st));
        }
    } else if let Some(b64) = req["data_base64"].as_str().filter(|s| !s.trim().is_empty()) {
        let fname = req["file_name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("upload.png");
        let ext = Path::new(fname)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "png".to_owned());
        let media_kind = classify_media_ext(&ext)
            .ok_or_else(|| format!("不支持的媒体格式 `.{ext}`"))?;
        let bytes = decode_base64_media(b64)?;
        let dst = assets_dir.join(format!("{step_id}__{safe_file_id}__{seq}.{ext}"));
        fs::write(&dst, &bytes).map_err(|e| format!("保存上传素材失败：{e}"))?;
        let clean_dst = strip_win_verbatim(&dst.canonicalize().unwrap_or(dst));
        entry.insert("file_path".to_owned(), json!(clean_dst.to_string_lossy()));
        entry.insert("orig_name".to_owned(), json!(fname));
        entry.insert("ext".to_owned(), json!(ext));
        entry.insert("media_kind".to_owned(), json!(media_kind));
        entry.insert("size_bytes".to_owned(), json!(bytes.len()));
        if req["status"].as_str().is_none() {
            entry.insert("status".to_owned(), json!("pending"));
        }
    }

    if let Some(st) = req["status"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        if matches!(st, "pending" | "approved" | "needs_tweak") {
            entry.insert("status".to_owned(), json!(st));
        }
    }
    if let Some(note) = req["feedback_note"].as_str() {
        entry.insert("feedback_note".to_owned(), json!(note.trim().chars().take(1000).collect::<String>()));
    }
    if let Some(vaid) = req["vault_asset_id"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        entry.insert("vault_asset_id".to_owned(), json!(vaid));
    }
    entry.insert("updated_at_epoch".to_owned(), json!(now));

    // 可选：同步保存到跨卡带共享媒体资产仓（⭐ 存入共享仓复用）
    let mut saved_vault_asset = Value::Null;
    if let Some(save_vid) = req["save_to_vault_id"].as_str().map(str::trim).filter(|s| is_safe_slug(s)) {
        if let Some(fp) = entry.get("file_path").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            let save_req = json!({
                "card_id": card_id,
                "vault_id": save_vid,
                "source_path": fp,
                "name": req["asset_name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(item_id),
                "category": req["asset_category"].as_str().unwrap_or("character"),
                "prompt": req["asset_prompt"].as_str().unwrap_or(""),
                "tags": req.get("asset_tags").cloned().unwrap_or_else(|| json!([])),
                "locked_for_reuse": true,
                "source_step_id": step_id,
                "source_item_id": item_id,
            });
            let vres = media_vault_save(srv, cards_root, runs_root, &save_req)?;
            if let Some(aid) = vres["asset"]["id"].as_str() {
                entry.insert("vault_asset_id".to_owned(), json!(aid));
            }
            saved_vault_asset = vres["asset"].clone();
        }
    }

    if let Some(map) = doc["items"].as_object_mut() {
        map.insert(item_id.to_owned(), Value::Object(entry));
    }
    doc["updated_at_epoch"] = json!(now);
    atomic_write_json_local(&cdir.join(format!("{step_id}.json")), &doc)?;

    let mut state = relay_state_read(
        srv,
        cards_root,
        runs_root,
        card_id,
        step_id,
        req["vault_id"].as_str().or_else(|| req["save_to_vault_id"].as_str()),
        &[],
    )?;
    if !saved_vault_asset.is_null() {
        state["saved_vault_asset"] = saved_vault_asset;
    }
    Ok(state)
}

/* ============================================================================
 * 平台原生文档/规则资产仓（kind: "docs_vault"）：
 * 零 HTML 手写，安全扫描卡带内指定目录（如 skill/、docs/、prompts/），
 * 自动生成仓内资产清单与 Markdown/JSON 原生富文本预览。
 * ============================================================================ */

const DOCS_VAULT_MAX_FILES: usize = 100;
const DOCS_VAULT_MAX_BYTES: u64 = 512 * 1024;

fn is_safe_docs_rel_path(rel: &str) -> bool {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return false;
    }
    for part in trimmed.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        let upper = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL"
                | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
                | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
        ) {
            return false;
        }
    }
    true
}

fn docs_file_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" => Some("markdown"),
        "json" => Some("json"),
        "txt" | "yaml" | "yml" => Some("text"),
        _ => None,
    }
}

fn resolve_docs_vault_root(card_dir: &Path, vault: &Value) -> Result<(PathBuf, String), String> {
    let raw_dir = vault["dir"]
        .as_str()
        .or_else(|| vault["asset_dir"].as_str())
        .unwrap_or(".")
        .trim()
        .trim_end_matches(['/', '\\']);
    let card_canon = card_dir
        .canonicalize()
        .map_err(|e| format!("无法定位卡带目录：{e}"))?;
    let target = if raw_dir.is_empty() || raw_dir == "." {
        card_canon.clone()
    } else {
        if !is_safe_docs_rel_path(raw_dir) {
            return Err(format!("非法文档仓目录路径：{raw_dir}"));
        }
        let joined = card_dir.join(raw_dir);
        let canon = joined
            .canonicalize()
            .map_err(|_| format!("文档仓目录不存在：{raw_dir}"))?;
        if !canon.starts_with(&card_canon) {
            return Err("文档仓目录越界，已拒绝访问".to_owned());
        }
        canon
    };
    if !target.is_dir() {
        return Err(format!("文档仓目标不是目录：{raw_dir}"));
    }
    let display_dir = if raw_dir.is_empty() || raw_dir == "." {
        ".".to_owned()
    } else {
        raw_dir.replace('\\', "/")
    };
    Ok((target, display_dir))
}

fn collect_docs_files_recursive(
    base: &Path,
    cur: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf, &'static str)>,
) {
    if depth > 4 || out.len() >= DOCS_VAULT_MAX_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(cur) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= DOCS_VAULT_MAX_FILES {
            break;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if matches!(name, "node_modules" | "__pycache__" | "out" | "target" | ".git") {
                continue;
            }
            collect_docs_files_recursive(base, &p, depth + 1, out);
        } else if p.is_file() {
            if let Some(kind) = docs_file_kind(&p) {
                if let Ok(rel) = p.strip_prefix(base) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    out.push((rel_str, p, kind));
                }
            }
        }
    }
}

fn extract_doc_title_and_excerpt(kind: &str, name: &str, content: &str, note_override: Option<&str>) -> (String, String) {
    let mut title = String::new();
    let mut excerpt = String::new();
    if kind == "markdown" {
        let mut body = content;
        if let Some(rest) = content.strip_prefix("---\n") {
            if let Some(end) = rest.find("\n---") {
                body = &rest[end + 4..];
            }
        } else if let Some(rest) = content.strip_prefix("---\r\n") {
            if let Some(end) = rest.find("\r\n---") {
                body = &rest[end + 5..];
            }
        }
        for line in body.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with("```") || t == "---" {
                continue;
            }
            if title.is_empty() && t.starts_with("# ") {
                title = t.trim_start_matches('#').trim().to_owned();
                continue;
            }
            if excerpt.is_empty() && !t.starts_with('#') && !t.starts_with('|') {
                excerpt = t
                    .trim_start_matches(['>', '-', '*', ' '])
                    .chars()
                    .take(88)
                    .collect();
                if !title.is_empty() {
                    break;
                }
            }
        }
    } else if kind == "json" {
        if let Ok(v) = serde_json::from_str::<Value>(content) {
            if let Some(t) = v.get("title").or_else(|| v.get("name")).and_then(Value::as_str) {
                title = t.trim().to_owned();
            }
            if let Some(d) = v.get("description").or_else(|| v.get("summary")).and_then(Value::as_str) {
                excerpt = d.trim().chars().take(88).collect();
            }
        }
    }
    if let Some(ov) = note_override.filter(|s| !s.trim().is_empty()) {
        if title.is_empty() {
            title = ov.trim().to_owned();
        } else if excerpt.is_empty() {
            excerpt = ov.trim().to_owned();
        }
    }
    if title.is_empty() {
        title = name.to_owned();
    }
    (title, excerpt)
}

fn docs_sort_priority(rel: &str, kind: &str) -> (u8, usize, String) {
    let lower = rel.to_ascii_lowercase();
    let rank = if lower == "skill.md" || lower.ends_with("/skill.md") {
        0
    } else if lower == "readme.md" || lower.ends_with("/readme.md") {
        1
    } else if kind == "markdown" {
        2
    } else if kind == "json" {
        3
    } else {
        4
    };
    let depth = rel.matches('/').count();
    (rank, depth, lower)
}

pub fn docs_vault_list(cards_root: &Path, card_id: &str, vault_id: &str) -> Result<Value, String> {
    let (card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let (root_dir, display_dir) = resolve_docs_vault_root(&card_dir, &vault)?;
    let file_notes = vault.get("file_notes").and_then(Value::as_object);

    let mut found = Vec::new();
    collect_docs_files_recursive(&root_dir, &root_dir, 0, &mut found);
    found.sort_by_key(|(rel, _, kind)| docs_sort_priority(rel, kind));

    let mut files_json = Vec::new();
    let mut first_active: Option<Value> = None;

    for (rel, abs_path, kind) in found {
        let meta = match fs::metadata(&abs_path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.len() > DOCS_VAULT_MAX_BYTES {
            continue;
        }
        let content = fs::read_to_string(&abs_path).unwrap_or_default();
        let name = abs_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel)
            .to_owned();
        let note_override = file_notes
            .and_then(|m| m.get(&rel).or_else(|| m.get(&name)))
            .and_then(Value::as_str);
        let (title, excerpt) = extract_doc_title_and_excerpt(kind, &name, &content, note_override);
        let char_count = content.chars().filter(|c| !c.is_whitespace()).count();

        if first_active.is_none() {
            first_active = Some(json!({
                "rel_path": rel,
                "name": name,
                "kind": kind,
                "title": title,
                "content": content,
                "char_count": char_count,
                "size_bytes": meta.len(),
            }));
        }
        files_json.push(json!({
            "rel_path": rel,
            "name": name,
            "kind": kind,
            "title": title,
            "note": note_override.unwrap_or(&excerpt),
            "char_count": char_count,
            "size_bytes": meta.len(),
        }));
    }

    Ok(json!({
        "vault_id": vault_id,
        "dir": display_dir,
        "total_files": files_json.len(),
        "files": files_json,
        "active_file": first_active,
    }))
}

pub fn docs_vault_read(
    cards_root: &Path,
    card_id: &str,
    vault_id: &str,
    rel_path: &str,
) -> Result<Value, String> {
    if !is_safe_docs_rel_path(rel_path) {
        return Err("非法文档路径，拒绝读取".to_owned());
    }
    let (card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let (root_dir, display_dir) = resolve_docs_vault_root(&card_dir, &vault)?;
    let target = root_dir.join(rel_path.trim());
    let canon = target
        .canonicalize()
        .map_err(|_| format!("文档不存在：{rel_path}"))?;
    if !canon.starts_with(&root_dir) || !canon.is_file() {
        return Err("目标路径越界或不是可读文件".to_owned());
    }
    let Some(kind) = docs_file_kind(&canon) else {
        return Err("仅支持读取 Markdown / JSON / 纯文本文档".to_owned());
    };
    let meta = fs::metadata(&canon).map_err(|e| format!("读取文件属性失败：{e}"))?;
    if meta.len() > DOCS_VAULT_MAX_BYTES {
        return Err(format!("文档体积超过 {} KB 预览上限", DOCS_VAULT_MAX_BYTES / 1024));
    }
    let content = fs::read_to_string(&canon).map_err(|e| format!("读取文档内容失败：{e}"))?;
    let name = canon
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_path)
        .to_owned();
    let norm_rel = rel_path.trim().replace('\\', "/");
    let note_override = vault
        .get("file_notes")
        .and_then(Value::as_object)
        .and_then(|m| m.get(&norm_rel).or_else(|| m.get(&name)))
        .and_then(Value::as_str);
    let (title, _) = extract_doc_title_and_excerpt(kind, &name, &content, note_override);
    let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
    Ok(json!({
        "ok": true,
        "vault_id": vault_id,
        "dir": display_dir,
        "rel_path": norm_rel,
        "name": name,
        "kind": kind,
        "title": title,
        "content": content,
        "char_count": char_count,
        "size_bytes": meta.len(),
    }))
}

/// 当作者、AI 管家或检查点回溯合法修改了卡带 `card.json` 后，同步刷新 `author.json` 中的该卡带摘要，
/// 防止重启开发台时误报 `card.changed` 导致画布空白。
pub fn sync_card_digest_in_config(config_path: &Path, card_id: &str, new_digest: &str) -> bool {
    if card_id.trim().is_empty() || new_digest.trim().is_empty() {
        return false;
    }
    let Ok(raw) = fs::read_to_string(config_path) else {
        return false;
    };
    let Ok(mut doc) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    let mut changed = false;
    if let Some(arr) = doc.get_mut("cards").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if item["id"].as_str() == Some(card_id) {
                if item["digest"].as_str() != Some(new_digest) {
                    item["digest"] = Value::String(new_digest.to_owned());
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec_pretty(&doc) else {
        return false;
    };
    let tmp = config_path.with_extension(format!("json.tmp.{}", std::process::id()));
    if fs::write(&tmp, &bytes).is_ok() {
        if fs::rename(&tmp, config_path).is_err() {
            let _ = fs::remove_file(&tmp);
            return fs::write(config_path, &bytes).is_ok();
        }
        return true;
    }
    false
}
