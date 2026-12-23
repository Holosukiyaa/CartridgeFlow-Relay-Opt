//! C3 作者开发台 · 人工接力（human_relay）状态读写、下载目录扫描与素材提交流程。

use super::{
    common::{
        MEDIA_SEQ, atomic_write_json_local, is_safe_slug, now_epoch_secs_local,
        resolve_allowed_local_file, resolve_workspace_root, strip_win_verbatim,
    },
    local_server::AuthorLocalServer,
    media_vault::{
        MAX_RELAY_COPY_BYTES, classify_media_ext, decode_base64_media, media_vault_list,
        media_vault_save, validate_allowed_media_source,
    },
};
use serde_json::{Value, json};
use std::{
    env,
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::UNIX_EPOCH,
};

fn is_safe_relay_item_id(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() <= 96
        && !t.starts_with('.')
        && !t.contains("..")
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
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
