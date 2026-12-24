//! C3 作者开发台 · 设计台本机回环 HTTP 预览与外挂仓状态服务（Range 206 流媒体 / 静态资产 / 字体）。

use super::{
    common::{
        MEDIA_SEQ, find_vault_spec, is_safe_rel_path, resolve_allowed_local_file,
        resolve_under_root, resolve_workspace_root, strip_win_verbatim,
    },
    datastore::resolve_datastore_binding,
    docs_vault::docs_vault_list,
    media_vault::resolve_media_vault_dir,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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

/// 零起服打开非 HTTP 托管类外挂仓（`docs_vault` / `datastore` / `media_vault`）；
/// 仅当 `workbench` 确实需要本机回环 HTTP URL 时返回 `Ok(None)`，由调用方按需启动 `AuthorLocalServer`。
pub fn open_vault_without_server(
    cards_root: &Path,
    runs_root: &Path,
    card_id: &str,
    vault_id: &str,
) -> Result<Option<Value>, String> {
    let (_card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let kind = vault["kind"].as_str().unwrap_or("workbench");
    let asset_dir = vault["asset_dir"].as_str().unwrap_or("");
    let entry = vault["entry"].as_str().unwrap_or("");
    if kind == "workbench" && !asset_dir.is_empty() && !entry.is_empty() {
        return Ok(None);
    }
    let runs_parent = runs_root.parent().unwrap_or(runs_root);
    let vaults_dir = runs_parent.join("vaults");
    let st_doc = read_vault_state(&vaults_dir, card_id, vault_id);
    let summary = summarize_state(&st_doc);
    if kind == "media_vault" {
        let vdir = resolve_media_vault_dir(cards_root, runs_parent, Some(card_id), vault_id)?;
        Ok(Some(json!({
            "ok": true,
            "url": Value::Null,
            "vault": vault,
            "state_summary": summary,
            "media_vault_meta": {
                "vault_id": vault_id,
                "vault_dir": strip_win_verbatim(&vdir).to_string_lossy(),
                "exists": vdir.join("manifest.json").is_file(),
            },
        })))
    } else if kind == "docs_vault" {
        let meta = docs_vault_list(cards_root, card_id, vault_id)?;
        Ok(Some(json!({
            "ok": true,
            "url": Value::Null,
            "vault": vault,
            "state_summary": summary,
            "docs_vault_meta": meta,
        })))
    } else {
        let ds_meta = resolve_datastore_binding(cards_root, runs_parent, card_id, vault_id)
            .ok()
            .map(|b| b.to_meta_json());
        Ok(Some(json!({
            "ok": true,
            "url": Value::Null,
            "vault": vault,
            "state_summary": summary,
            "datastore_meta": ds_meta,
        })))
    }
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
