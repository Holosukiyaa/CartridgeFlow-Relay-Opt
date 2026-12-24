//! B6 无头运行服务与通知 · 成片库枚举、磁盘统计、动态扩展识别与无生命周期外挂仓（Attached Vaults）。

use super::config_smtp::now_epoch_secs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};

static VAULT_STATE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub rel_path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified_epoch: u64,
    pub kind: String,
    pub ext: String,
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
    atomic_write: &dyn Fn(&Path, &[u8]) -> Result<(), String>,
) -> Result<Value, String> {
    let _lock = VAULT_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

    let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
    atomic_write(&path, &bytes).map_err(|e| format!("持久化外挂仓状态失败：{e}"))?;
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

/// 从外部编译好的 Calm Studio 前端目录（`CF_WEB_DIST_DIR`）安全解析静态资源，拒绝符号链接与路径穿越。
/// 返回 `(物理文件路径, 是否为可长缓存哈希资源)`。
pub fn resolve_safe_web_dist_asset(
    dist_dir: &Path,
    req_path: &str,
    is_safe_rel: &dyn Fn(&str) -> bool,
) -> Option<(PathBuf, bool)> {
    let dist_canon = dist_dir.canonicalize().ok()?;
    let rel = if req_path == "/" || req_path == "/runtime.html" {
        "runtime.html"
    } else {
        req_path.trim_start_matches('/')
    };
    if !is_safe_rel(rel) {
        return None;
    }
    let target = dist_dir.join(rel);
    let sym_meta = fs::symlink_metadata(&target).ok()?;
    if sym_meta.file_type().is_symlink() || !sym_meta.is_file() {
        return None;
    }
    let canon = target.canonicalize().ok()?;
    if !canon.starts_with(&dist_canon) {
        return None;
    }
    let is_immutable = rel.starts_with("assets/");
    Some((canon, is_immutable))
}

/// 面向远程无头运行台的受限按路径媒体代理：严格限制在受控运行目录与已装载卡带目录内，
/// 禁止读取凭证/源码/卡带清单文件，仅放行安全媒体与可读文本后缀。
pub fn resolve_safe_by_path_media(
    raw_path: &str,
    media_dir: &Path,
    evidence_dir: &Path,
    data_dir: &Path,
    runs_root: &Path,
    card_dirs: &BTreeMap<String, PathBuf>,
    path_is_within: &dyn Fn(&Path, &Path) -> bool,
) -> Result<PathBuf, (u16, String)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.contains('\0') {
        return Err((400, "缺少有效的 path 参数".into()));
    }
    let mut allowed_roots = vec![
        media_dir.to_path_buf(),
        evidence_dir.to_path_buf(),
        data_dir.to_path_buf(),
        runs_root.to_path_buf(),
    ];
    if let Some(base_name) = runs_root.file_name().and_then(|n| n.to_str()) {
        allowed_roots.push(runs_root.with_file_name(format!("{base_name}-instance-records")));
        allowed_roots.push(runs_root.with_file_name(format!("{base_name}-instances")));
    }
    for dir in card_dirs.values() {
        allowed_roots.push(dir.clone());
    }

    let raw_candidate = PathBuf::from(trimmed);
    let candidate = if raw_candidate.is_absolute() {
        raw_candidate
    } else {
        // 兼容实例存证返回的相对路径（如 `runs/<hash>/record.json`），仅在受控根目录内依次解析
        if trimmed.contains("..") || trimmed.starts_with('/') || trimmed.starts_with('\\') {
            return Err((403, "拒绝越出受控运行目录的文件访问".into()));
        }
        allowed_roots
            .iter()
            .map(|r| r.join(trimmed))
            .find(|p| p.is_file())
            .unwrap_or(raw_candidate)
    };
    let sym_meta = fs::symlink_metadata(&candidate).map_err(|_| (404, "文件不存在".to_owned()))?;
    if sym_meta.file_type().is_symlink() || !sym_meta.is_file() {
        return Err((403, "目标不是普通文件".into()));
    }
    let canon = candidate
        .canonicalize()
        .map_err(|_| (404, "文件不可读取".to_owned()))?;

    let fname_low = canon
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext_low = canon
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let forbidden = fname_low.is_empty()
        || fname_low == ".env"
        || fname_low.ends_with(".env")
        || fname_low.starts_with(".env.")
        || matches!(
            fname_low.as_str(),
            "bindings.json"
                | "card.json"
                | "manifest.json"
                | "runtime.json"
                | "secrets.json"
                | "local.env"
        )
        || fname_low.ends_with("_ed25519")
        || fname_low.ends_with("_ed25519.pub")
        || fname_low.contains("id_ed25519")
        || matches!(ext_low.as_str(), "py" | "rs" | "pem" | "key" | "env");
    if forbidden {
        return Err((403, "安全策略拒绝读取敏感或受保护文件".into()));
    }
    if !matches!(
        ext_low.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "svg"
            | "mp4"
            | "webm"
            | "mov"
            | "mp3"
            | "wav"
            | "m4a"
            | "srt"
            | "vtt"
            | "md"
            | "txt"
            | "json"
            | "jsonl"
            | "csv"
            | "yaml"
            | "yml"
            | "toml"
            | "log"
    ) {
        return Err((403, "不支持的媒体或文本文件类型".into()));
    }

    let in_bounds = allowed_roots
        .into_iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|root_canon| path_is_within(&canon, &root_canon));
    if !in_bounds {
        return Err((403, "拒绝越出受控运行目录的文件访问".into()));
    }
    Ok(canon)
}

fn query_disk_space(path: &Path) -> Value {
    #[cfg(unix)]
    {
        if let Ok(out) = std::process::Command::new("df")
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
