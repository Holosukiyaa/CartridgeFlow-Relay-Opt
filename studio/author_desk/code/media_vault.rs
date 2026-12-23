//! C3 作者开发台 · 跨卡带共享媒体资产仓（media_vault）与媒体素材安全校验。

use super::{
    common::{
        MEDIA_SEQ, allowed_local_roots, atomic_write_json_local, find_vault_spec, is_safe_rel_path,
        is_safe_slug, now_epoch_secs_local, parse_local_file_reference, resolve_jailed_rel_path,
        resolve_workspace_root, strip_win_verbatim,
    },
    local_server::AuthorLocalServer,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

// ==================== 平台原生：跨卡带共享媒体资产仓（media_vault）与人工接力（human_relay） ====================

const MAX_RELAY_UPLOAD_BYTES: usize = 80 * 1024 * 1024;
pub(super) const MAX_RELAY_COPY_BYTES: u64 = 500 * 1024 * 1024;

pub(super) fn classify_media_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => Some("image"),
        "mp4" | "mov" | "webm" => Some("video"),
        "mp3" | "wav" | "m4a" => Some("audio"),
        _ => None,
    }
}

pub(super) fn decode_base64_media(raw: &str) -> Result<Vec<u8>, String> {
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

pub(super) fn validate_allowed_media_source(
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
