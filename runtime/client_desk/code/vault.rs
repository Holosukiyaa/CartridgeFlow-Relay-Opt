//! R5 客户运行台 · 导航白名单、路径安全沙箱与只读原料/下挂仓预览。

use super::datastore::probe_sqlite_readonly;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub const WINDOW_LABEL: &str = "runtime";
const MAX_PREVIEW_BYTES: u64 = 512 * 1024;
const MAX_SCAN_FILES: usize = 80;

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}

pub(super) fn is_forbidden_runtime_filename(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "card.json"
            | "bindings.json"
            | "author.json"
            | "runtime.json"
            | "api_config.json"
            | "secrets.json"
            | "local.env"
            | ".env"
            | "manifest.json"
            | "slots.json"
            | "presets.json"
    ) || lower.ends_with(".env")
        || lower.starts_with(".env.")
}

fn is_safe_windows_component(seg: &str) -> bool {
    let stem = seg.split('.').next().unwrap_or(seg).to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn is_safe_rel_path(rel: &str) -> bool {
    let clean = rel.trim().replace('\\', "/");
    if clean.is_empty() || clean.len() > 240 || clean.starts_with('/') || clean.contains('\0') {
        return false;
    }
    let p = Path::new(&clean);
    let mut has_normal = false;
    for comp in p.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_string_lossy();
                if s.is_empty() || s.starts_with('.') || !is_safe_windows_component(&s) {
                    return false;
                }
                has_normal = true;
            }
            _ => return false,
        }
    }
    has_normal
}

pub(super) fn clean_display_path(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned()
}

fn preview_file_kind(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    if is_forbidden_runtime_filename(name) {
        return None;
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" => Some("markdown"),
        "json" => Some("json"),
        "txt" => Some("text"),
        _ => None,
    }
}

pub(super) fn resolve_card_dir(cards_root: &Path, card_id: &str) -> Result<PathBuf, String> {
    if !is_safe_rel_path(card_id) || card_id.contains('/') {
        return Err("非法卡带标识".to_owned());
    }
    let sub = cards_root.join(card_id);
    if sub.is_dir() {
        return sub.canonicalize().map_err(|_| "卡带目录不存在".to_owned());
    }
    if cards_root.join("card.json").is_file() {
        return cards_root
            .canonicalize()
            .map_err(|_| "卡带目录不存在".to_owned());
    }
    Err(format!("未找到卡带目录：{card_id}"))
}

pub(super) fn load_slots_doc(card_dir: &Path) -> Option<Value> {
    let raw = fs::read_to_string(card_dir.join("slots.json")).ok()?;
    serde_json::from_str::<Value>(&raw).ok()
}

fn extract_title_and_excerpt(kind: &str, name: &str, content: &str) -> (String, String) {
    let mut title = String::new();
    let mut excerpt = String::new();
    if kind == "markdown" {
        let mut body = content;
        if let Some(rest) = content.strip_prefix("---\n").or_else(|| content.strip_prefix("---\r\n"))
        {
            if let Some(end) = rest.find("\n---") {
                body = &rest[end + 4..];
            }
        }
        for line in body.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if title.is_empty() && t.starts_with("# ") {
                title = t.trim_start_matches('#').trim().to_owned();
                continue;
            }
            if excerpt.is_empty()
                && !t.starts_with('#')
                && !t.starts_with("```")
                && !t.starts_with('|')
                && !t.starts_with("---")
            {
                excerpt = t.trim_start_matches(['>', '-', '*', ' ']).chars().take(90).collect();
                if !title.is_empty() {
                    break;
                }
            }
        }
    } else if kind == "json" {
        if let Ok(v) = serde_json::from_str::<Value>(content) {
            if let Some(t) = v["title"]
                .as_str()
                .or_else(|| v["display_name"].as_str())
                .or_else(|| v["name"].as_str())
                .or_else(|| v["date"].as_str())
            {
                title = t.trim().to_owned();
            }
            if let Some(d) = v["description"]
                .as_str()
                .or_else(|| v["summary"].as_str())
                .or_else(|| v["subtitle"].as_str())
                .or_else(|| v["headline"].as_str())
            {
                excerpt = d.trim().chars().take(90).collect();
            } else if let Some(items) = v["items"].as_array().or_else(|| v["articles"].as_array()) {
                excerpt = format!("包含 {} 条结构化内容条目", items.len());
            }
        }
    }
    if title.is_empty() {
        title = name.to_owned();
    }
    (title, excerpt)
}

fn collect_safe_files(
    base: &Path,
    cur: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf, &'static str)>,
) {
    if depth > 4 || out.len() >= MAX_SCAN_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(cur) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() >= MAX_SCAN_FILES {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || matches!(name.as_str(), "__pycache__" | "out" | "node_modules" | "rooms") {
            continue;
        }
        if path.is_dir() {
            collect_safe_files(base, &path, depth + 1, out);
        } else if path.is_file() {
            if let Some(kind) = preview_file_kind(&path) {
                if let Ok(rel) = path.strip_prefix(base) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    out.push((rel_str, path, kind));
                }
            }
        }
    }
}

fn sort_priority(rel: &str, kind: &str) -> (u8, usize, String) {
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
    (rank, rel.matches('/').count(), lower)
}

pub(super) fn resolve_datastore_db_path(
    cards_root: &Path,
    card_dir: &Path,
    db_rel: &str,
) -> Option<PathBuf> {
    let trimmed = db_rel.trim();
    if let Some(env_db) = std::env::var_os("CF_NEWS_DB").filter(|v| !v.is_empty()) {
        let env_path = PathBuf::from(env_db);
        let req_name = Path::new(trimmed)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let env_name = env_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if !req_name.is_empty()
            && (req_name.eq_ignore_ascii_case("news.db") || req_name.eq_ignore_ascii_case(env_name))
            && env_path.is_file()
            && let Ok(canon) = env_path.canonicalize()
        {
            return Some(canon);
        }
    }
    resolve_workspace_path(cards_root, card_dir, trimmed)
}

pub(super) fn resolve_workspace_path(cards_root: &Path, card_dir: &Path, raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    let desk_root = cards_root.parent().unwrap_or(cards_root);
    let canon_desk = desk_root.canonicalize().ok()?;
    let candidate = if Path::new(trimmed).is_absolute() {
        PathBuf::from(trimmed)
    } else {
        card_dir.join(trimmed)
    };
    let canon = candidate.canonicalize().ok()?;
    if canon.starts_with(&canon_desk) {
        Some(canon)
    } else {
        None
    }
}

fn build_file_list_json(
    root_dir: &Path,
    display_dir: &str,
    include_first_content: bool,
) -> (Vec<Value>, Option<Value>) {
    let mut found = Vec::new();
    collect_safe_files(root_dir, root_dir, 0, &mut found);
    found.sort_by_key(|(rel, _, kind)| sort_priority(rel, kind));

    let mut files = Vec::new();
    let mut first_active = None;
    for (rel, abs, kind) in found {
        let Ok(meta) = fs::metadata(&abs) else {
            continue;
        };
        if meta.len() > MAX_PREVIEW_BYTES {
            continue;
        }
        let content = fs::read_to_string(&abs).unwrap_or_default();
        let name = abs
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel)
            .to_owned();
        let (title, excerpt) = extract_title_and_excerpt(kind, &name, &content);
        let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
        if include_first_content && first_active.is_none() {
            first_active = Some(json!({
                "rel_path": rel,
                "name": name,
                "kind": kind,
                "title": title,
                "dir": display_dir,
                "content": content,
                "char_count": char_count,
                "size_bytes": meta.len(),
            }));
        }
        files.push(json!({
            "rel_path": rel,
            "name": name,
            "kind": kind,
            "title": title,
            "note": excerpt,
            "char_count": char_count,
            "size_bytes": meta.len(),
        }));
    }
    (files, first_active)
}

/// 列出指定卡带的单个下挂仓（或全部下挂仓）的公开可读原料清单、只读数据库库存或共享媒体清单。
pub fn runtime_vault_list(
    cards_root: &Path,
    card_id: &str,
    vault_id: Option<&str>,
) -> Result<Value, String> {
    let card_dir = resolve_card_dir(cards_root, card_id)?;
    let slots_doc = load_slots_doc(&card_dir);
    let vaults = slots_doc
        .as_ref()
        .and_then(|d| d["attached_vaults"].as_array())
        .cloned()
        .unwrap_or_default();

    let Some(vid) = vault_id.filter(|s| !s.trim().is_empty()) else {
        let mut summaries = Vec::new();
        for v in &vaults {
            let id = v["id"].as_str().unwrap_or("");
            let kind = v["kind"].as_str().unwrap_or("docs_vault");
            let title = v["title"].as_str().unwrap_or(id);
            let subtitle = v["subtitle"]
                .as_str()
                .or_else(|| v["description"].as_str())
                .unwrap_or("");
            let mut item_count = 0usize;
            if kind == "datastore" {
                if let Some(db_rel) = v["db_path"].as_str() {
                    if let Some(db_abs) = resolve_datastore_db_path(cards_root, &card_dir, db_rel) {
                        let probe = probe_sqlite_readonly(&db_abs);
                        item_count = probe["main_rows"]
                            .as_u64()
                            .or_else(|| probe["total_rows"].as_u64())
                            .unwrap_or(0) as usize;
                    }
                }
            } else if kind == "media_vault" {
                if let Some(vp) = v["vault_path"].as_str() {
                    if let Some(vdir) = resolve_workspace_path(cards_root, &card_dir, vp) {
                        if let Ok(raw) = fs::read_to_string(vdir.join("manifest.json")) {
                            if let Ok(mv) = serde_json::from_str::<Value>(&raw) {
                                item_count = mv["items"].as_array().map(|a| a.len()).unwrap_or(0);
                            }
                        }
                    }
                }
            } else {
                let dir_rel = v["dir"]
                    .as_str()
                    .or_else(|| v["asset_dir"].as_str())
                    .or_else(|| {
                        v["entry"]
                            .as_str()
                            .and_then(|e| Path::new(e).parent().and_then(|p| p.to_str()))
                    })
                    .unwrap_or(".");
                let target = if dir_rel.is_empty() || dir_rel == "." {
                    card_dir.clone()
                } else {
                    card_dir.join(dir_rel)
                };
                if let Ok(canon) = target.canonicalize() {
                    if canon.starts_with(&card_dir) && canon.is_dir() {
                        let mut found = Vec::new();
                        collect_safe_files(&canon, &canon, 0, &mut found);
                        item_count = found.len();
                    }
                }
            }
            summaries.push(json!({
                "id": id,
                "kind": kind,
                "title": title,
                "subtitle": subtitle,
                "attached_to_step": v["attached_to_step"].as_str().unwrap_or(""),
                "item_count": item_count,
            }));
        }
        return Ok(json!({ "ok": true, "card_id": card_id, "vaults": summaries }));
    };

    let vault = vaults
        .iter()
        .find(|v| v["id"].as_str() == Some(vid))
        .ok_or_else(|| format!("未找到下挂仓：{vid}"))?;
    let kind = vault["kind"].as_str().unwrap_or("docs_vault");
    let title = vault["title"].as_str().unwrap_or(vid);

    if kind == "datastore" {
        let db_rel = vault["db_path"].as_str().unwrap_or("");
        let db_abs = resolve_datastore_db_path(cards_root, &card_dir, db_rel)
            .ok_or_else(|| format!("数据仓文件不存在或不在工作区内：{db_rel}"))?;
        let probe = probe_sqlite_readonly(&db_abs);
        return Ok(json!({
            "ok": true,
            "card_id": card_id,
            "vault_id": vid,
            "kind": "datastore",
            "title": title,
            "subtitle": vault["subtitle"]
                .as_str()
                .or_else(|| vault["description"].as_str())
                .unwrap_or(""),
            "db_path": db_rel,
            "datastore": probe,
        }));
    }

    if kind == "media_vault" {
        let vp = vault["vault_path"].as_str().unwrap_or("");
        let vdir = resolve_workspace_path(cards_root, &card_dir, vp)
            .ok_or_else(|| format!("共享素材仓不存在或越界：{vp}"))?;
        let manifest = fs::read_to_string(vdir.join("manifest.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_else(|| json!({"items": []}));
        let items = manifest["items"].as_array().cloned().unwrap_or_default();
        return Ok(json!({
            "ok": true,
            "card_id": card_id,
            "vault_id": vid,
            "kind": "media_vault",
            "title": title,
            "subtitle": vault["subtitle"]
                .as_str()
                .or_else(|| vault["description"].as_str())
                .unwrap_or(""),
            "vault_path": vp,
            "total_items": items.len(),
            "items": items,
        }));
    }

    let dir_rel = vault["dir"]
        .as_str()
        .or_else(|| vault["asset_dir"].as_str())
        .or_else(|| {
            vault["entry"]
                .as_str()
                .and_then(|e| Path::new(e).parent().and_then(|p| p.to_str()))
        })
        .unwrap_or(".");
    let target = if dir_rel.is_empty() || dir_rel == "." {
        card_dir.clone()
    } else {
        if !is_safe_rel_path(dir_rel) {
            return Err("下挂仓目录路径非法".to_owned());
        }
        card_dir.join(dir_rel)
    };
    let canon = target
        .canonicalize()
        .map_err(|_| format!("下挂仓目录不存在：{dir_rel}"))?;
    if !canon.starts_with(&card_dir) || !canon.is_dir() {
        return Err("拒绝越界访问下挂仓目录".to_owned());
    }
    let (files, active_file) = build_file_list_json(&canon, dir_rel, true);
    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "vault_id": vid,
        "kind": "docs_vault",
        "title": title,
        "subtitle": vault["subtitle"].as_str().unwrap_or(""),
        "dir": dir_rel,
        "total_files": files.len(),
        "files": files,
        "active_file": active_file,
    }))
}

/// 严格只读读取卡带安全目录或下挂仓内的单个 `.md`/`.json`/`.txt` 文件（绝不读取源码与密钥）。
pub fn runtime_vault_read(
    cards_root: &Path,
    card_id: &str,
    vault_id: Option<&str>,
    rel_path: &str,
) -> Result<Value, String> {
    if !is_safe_rel_path(rel_path) {
        return Err("非法文件路径，拒绝读取".to_owned());
    }
    let card_dir = resolve_card_dir(cards_root, card_id)?;
    let mut base_dir = card_dir.clone();
    let mut display_dir = ".".to_owned();

    if let Some(vid) = vault_id.filter(|s| !s.trim().is_empty()) {
        if let Some(slots_doc) = load_slots_doc(&card_dir) {
            if let Some(vault) = slots_doc["attached_vaults"]
                .as_array()
                .and_then(|a| a.iter().find(|v| v["id"].as_str() == Some(vid)))
            {
                let dir_rel = vault["dir"]
                    .as_str()
                    .or_else(|| vault["asset_dir"].as_str())
                    .or_else(|| {
                        vault["entry"]
                            .as_str()
                            .and_then(|e| Path::new(e).parent().and_then(|p| p.to_str()))
                    })
                    .unwrap_or(".");
                if !dir_rel.is_empty() && dir_rel != "." && is_safe_rel_path(dir_rel) {
                    let cand = card_dir.join(dir_rel);
                    if let Ok(canon) = cand.canonicalize() {
                        if canon.starts_with(&card_dir) && canon.is_dir() {
                            base_dir = canon;
                            display_dir = dir_rel.to_owned();
                        }
                    }
                }
            }
        }
    }

    let target = base_dir.join(rel_path.trim());
    let canon = target
        .canonicalize()
        .map_err(|_| format!("文件不存在：{rel_path}"))?;
    if !canon.starts_with(&base_dir) || !canon.is_file() {
        return Err("拒绝越界访问卡带外文件".to_owned());
    }
    let Some(kind) = preview_file_kind(&canon) else {
        return Err("运行台仅允许预览公开的 JSON / Markdown / 纯文本原料，严禁读取源码或密钥".to_owned());
    };
    let meta = fs::metadata(&canon).map_err(|e| format!("读取文件属性失败：{e}"))?;
    if meta.len() > MAX_PREVIEW_BYTES {
        return Err("文件超过 512 KB 预览上限".to_owned());
    }
    let content = fs::read_to_string(&canon).map_err(|e| format!("读取文件失败：{e}"))?;
    let name = canon
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_path)
        .to_owned();
    let (title, _) = extract_title_and_excerpt(kind, &name, &content);
    let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "vault_id": vault_id,
        "dir": display_dir,
        "rel_path": rel_path.trim().replace('\\', "/"),
        "name": name,
        "kind": kind,
        "title": title,
        "content": content,
        "char_count": char_count,
        "size_bytes": meta.len(),
    }))
}

/// 针对参数输入框里出现的 JSON/MD 文件名（如 `brief_morning_20261208.json`、`warm-magazine`、`auto` 等）提供即点即看预览与同目录可选素材清单。
pub fn runtime_input_preview(
    cards_root: &Path,
    card_id: &str,
    input_key: &str,
    value: &str,
) -> Result<Value, String> {
    let card_dir = resolve_card_dir(cards_root, card_id)?;
    let slots_doc = load_slots_doc(&card_dir);
    let trimmed = value.trim();

    // 1. 收集卡带内所有公开安全素材文件（优先检查该 input_key 关联的 slot 目录）
    let mut search_dirs: Vec<(PathBuf, String)> = Vec::new();
    if let Some(slots) = slots_doc.as_ref().and_then(|d| d["slots"].as_array()) {
        for sl in slots {
            if sl["input_key"].as_str() == Some(input_key) {
                if let Some(d) = sl["dir"].as_str().filter(|s| is_safe_rel_path(s)) {
                    if let Ok(canon) = card_dir.join(d).canonicalize() {
                        if canon.starts_with(&card_dir) && canon.is_dir() {
                            search_dirs.push((canon, d.to_owned()));
                        }
                    }
                }
            }
        }
    }
    search_dirs.push((card_dir.clone(), ".".to_owned()));

    let mut all_candidates: Vec<(String, PathBuf, &'static str)> = Vec::new();
    let mut seen_canon = std::collections::BTreeSet::new();
    for (dir, _) in &search_dirs {
        let mut sub = Vec::new();
        collect_safe_files(dir, dir, 0, &mut sub);
        for (_, abs, kind) in sub {
            if let Ok(canon) = abs.canonicalize() {
                if canon.starts_with(&card_dir) && seen_canon.insert(canon.clone()) {
                    let rel = canon
                        .strip_prefix(&card_dir)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_default();
                    all_candidates.push((rel, canon, kind));
                }
            }
        }
    }
    all_candidates.sort_by_key(|(rel, _, kind)| sort_priority(rel, kind));

    let needle_lower = trimmed.to_ascii_lowercase();
    let needle_norm = needle_lower.replace('_', "-");
    let matched_idx = if !needle_lower.is_empty() && needle_lower != "auto" {
        all_candidates.iter().position(|(rel, abs, _)| {
            let rel_l = rel.to_ascii_lowercase();
            let name_l = abs
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let stem_l = abs
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            rel_l == needle_lower
                || name_l == needle_lower
                || stem_l == needle_lower
                || stem_l.replace('_', "-") == needle_norm
                || (!needle_norm.is_empty() && stem_l.replace('_', "-").starts_with(&needle_norm))
        })
    } else {
        None
    };

    let mut matched_file = Value::Null;
    if let Some(idx) = matched_idx {
        let (rel, abs, kind) = &all_candidates[idx];
        if let Ok(meta) = fs::metadata(abs) {
            if meta.len() <= MAX_PREVIEW_BYTES {
                if let Ok(content) = fs::read_to_string(abs) {
                    let name = abs.file_name().and_then(|n| n.to_str()).unwrap_or(rel).to_owned();
                    let (title, _) = extract_title_and_excerpt(kind, &name, &content);
                    let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
                    matched_file = json!({
                        "rel_path": rel,
                        "name": name,
                        "kind": kind,
                        "title": title,
                        "content": content,
                        "char_count": char_count,
                        "size_bytes": meta.len(),
                    });
                }
            }
        }
    }

    // 2. 若参数值为 auto 且卡带挂了数据仓（如 news.db），附带数据仓实时库存摘要
    let mut datastore_hint = Value::Null;
    if let Some(vaults) = slots_doc.as_ref().and_then(|d| d["attached_vaults"].as_array()) {
        if let Some(ds) = vaults.iter().find(|v| v["kind"].as_str() == Some("datastore")) {
            if let Some(db_rel) = ds["db_path"].as_str() {
                if let Some(db_abs) = resolve_datastore_db_path(cards_root, &card_dir, db_rel) {
                    datastore_hint = json!({
                        "vault_id": ds["id"],
                        "title": ds["title"],
                        "db_path": db_rel,
                        "probe": probe_sqlite_readonly(&db_abs),
                    });
                }
            }
        }
    }

    let available_files: Vec<Value> = all_candidates
        .iter()
        .take(36)
        .filter_map(|(rel, abs, kind)| {
            let meta = fs::metadata(abs).ok()?;
            if meta.len() > MAX_PREVIEW_BYTES {
                return None;
            }
            let content = fs::read_to_string(abs).unwrap_or_default();
            let name = abs.file_name().and_then(|n| n.to_str()).unwrap_or(rel).to_owned();
            let (title, excerpt) = extract_title_and_excerpt(kind, &name, &content);
            Some(json!({
                "rel_path": rel,
                "name": name,
                "kind": kind,
                "title": title,
                "note": excerpt,
                "char_count": content.chars().filter(|c| !c.is_whitespace()).count(),
            }))
        })
        .collect();

    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "input_key": input_key,
        "value": trimmed,
        "matched_file": matched_file,
        "datastore_hint": datastore_hint,
        "available_files": available_files,
    }))
}
