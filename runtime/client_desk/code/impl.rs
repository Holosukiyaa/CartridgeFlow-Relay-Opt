//! R5 客户运行台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义客户桌面窗口标识、严格单页导航白名单（只允许 runtime.html，绝不暴露作者结构图页面），
//! 以及严格只读沙箱化的原料/下挂仓/参数文件预览能力（彻底消除 `brief_morning_20261208.json` 等盲盒文件，严禁越界读取源码或密钥）。

use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

pub const WINDOW_LABEL: &str = "runtime";
const MAX_PREVIEW_BYTES: u64 = 512 * 1024;
const MAX_SCAN_FILES: usize = 80;

pub fn is_allowed_runtime_path(path: &str) -> bool {
    path == "/runtime.html"
}

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}

fn is_forbidden_runtime_filename(name: &str) -> bool {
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

fn resolve_card_dir(cards_root: &Path, card_id: &str) -> Result<PathBuf, String> {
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

fn load_slots_doc(card_dir: &Path) -> Option<Value> {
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

fn resolve_workspace_path(cards_root: &Path, card_dir: &Path, raw: &str) -> Option<PathBuf> {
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

fn probe_sqlite_readonly(db_path: &Path) -> Value {
    let probe_script = r#"
import sys, json, sqlite3, os, time, datetime, urllib.parse
p = sys.argv[1]
if p.startswith('\\\\?\\'):
    p = p[4:]
now_ts = int(time.time())
fresh_cutoff = now_ts - 88200
out = {
    "ok": False,
    "tables": [],
    "total_rows": 0,
    "main_rows": 0,
    "unbroadcast_count": 0,
    "fresh_24h_unbroadcast": 0,
    "pinned_count": 0,
    "ignored_count": 0,
    "aired_count": 0,
    "is_curatable": False,
    "recent_items": [],
    "size_bytes": os.path.getsize(p) if os.path.isfile(p) else 0,
}
try:
    uri = "file:" + urllib.parse.quote(p.replace("\\", "/"), safe=":/") + "?mode=ro"
    con = sqlite3.connect(uri, uri=True, timeout=2.5)
    con.row_factory = sqlite3.Row
    cur = con.cursor()
    tbls = [r[0] for r in cur.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name").fetchall()]
    main_tbl = None
    best_cnt = -1
    for t in tbls:
        try:
            cnt = cur.execute(f'SELECT COUNT(*) FROM "{t}"').fetchone()[0]
        except Exception:
            cnt = 0
        out["tables"].append({"name": t, "count": cnt})
        out["total_rows"] += cnt
        if "news_items" == t.lower():
            main_tbl = t
            best_cnt = cnt
        elif main_tbl != "news_items" and cnt > best_cnt and t.lower() in ("story_clusters", "items", "articles", "news", "clusters", "dossiers", "entries"):
            best_cnt = cnt
            main_tbl = t
    if not main_tbl and tbls:
        main_tbl = tbls[0]
        best_cnt = out["tables"][0]["count"]
    out["main_rows"] = best_cnt if best_cnt > 0 else out["total_rows"]
    if main_tbl:
        cols = [r[1] for r in cur.execute(f'PRAGMA table_info("{main_tbl}")').fetchall()]
        has_used = "used_in_video" in cols
        has_flag = "editorial_flag" in cols
        has_pub = "published_at" in cols
        out["is_curatable"] = ("id" in cols) and (main_tbl.lower() == "news_items" or has_flag)
        if has_used:
            flag_not_ign = "AND COALESCE(editorial_flag, 'normal') != 'ignored'" if has_flag else ""
            out["unbroadcast_count"] = cur.execute(f'SELECT COUNT(*) FROM "{main_tbl}" WHERE COALESCE(used_in_video, "") = "" {flag_not_ign}').fetchone()[0]
            out["aired_count"] = cur.execute(f'SELECT COUNT(*) FROM "{main_tbl}" WHERE COALESCE(used_in_video, "") != ""').fetchone()[0]
            if has_pub:
                out["fresh_24h_unbroadcast"] = cur.execute(
                    f'SELECT COUNT(*) FROM "{main_tbl}" WHERE COALESCE(used_in_video, "") = "" {flag_not_ign} AND COALESCE(published_at, 0) >= ?',
                    (fresh_cutoff,),
                ).fetchone()[0]
            else:
                out["fresh_24h_unbroadcast"] = out["unbroadcast_count"]
        if has_flag:
            used_empty = 'AND COALESCE(used_in_video, "") = ""' if has_used else ""
            out["pinned_count"] = cur.execute(f'SELECT COUNT(*) FROM "{main_tbl}" WHERE COALESCE(editorial_flag, "normal") = "pinned" {used_empty}').fetchone()[0]
            out["ignored_count"] = cur.execute(f'SELECT COUNT(*) FROM "{main_tbl}" WHERE COALESCE(editorial_flag, "normal") = "ignored"').fetchone()[0]
        order_col = next((c for c in ("fetched_at", "published_at", "created_at", "updated_at", "id") if c in cols), "rowid")
        if has_flag:
            sql = f'SELECT * FROM "{main_tbl}" ORDER BY CASE WHEN COALESCE(editorial_flag, "normal") = "pinned" THEN 0 WHEN COALESCE(editorial_flag, "normal") = "ignored" THEN 2 ELSE 1 END ASC, "{order_col}" DESC LIMIT 60'
        else:
            sql = f'SELECT * FROM "{main_tbl}" ORDER BY "{order_col}" DESC LIMIT 60'
        rows = cur.execute(sql).fetchall()
        for r in rows:
            d = dict(r)
            title = d.get("zh_headline") or d.get("zh_title") or d.get("title_zh") or d.get("title") or d.get("headline") or d.get("name") or d.get("url") or str(d.get("id", ""))
            src = d.get("primary_source_name") or d.get("source_name") or d.get("source") or d.get("origin_type") or ""
            pub_raw = d.get("published_at") or d.get("fetched_at") or d.get("created_at") or 0
            age_h = None
            is_fresh = False
            if isinstance(pub_raw, (int, float)) and pub_raw > 1_000_000_000:
                ts = datetime.datetime.fromtimestamp(pub_raw).strftime("%m-%d %H:%M")
                age_h = round(max(0.0, (now_ts - float(pub_raw)) / 3600.0), 1)
                is_fresh = age_h <= 24.5
            else:
                ts = str(pub_raw or "")
            summary = d.get("key_takeaway") or d.get("summary_zh") or d.get("summary") or d.get("snippet") or d.get("description") or ""
            used_vid = str(d.get("used_in_video") or d.get("used_in_brief") or "").strip()
            ed_flag = str(d.get("editorial_flag") or "normal").strip() or "normal"
            disp_status = used_vid if used_vid else (ed_flag if ed_flag != "normal" else "")
            v_score = d.get("value_score") if d.get("value_score") is not None else (d.get("importance_score") or 0)
            try:
                v_score = round(float(v_score), 1)
            except Exception:
                v_score = 0
            out["recent_items"].append({
                "id": d.get("id"),
                "title": str(title)[:150],
                "source": str(src)[:48],
                "time": str(ts)[:32],
                "age_hours": age_h,
                "is_fresh_24h": is_fresh,
                "summary": str(summary)[:240],
                "editorial_flag": ed_flag,
                "used_in_video": used_vid[:48],
                "value_score": v_score,
                "attention_tier": str(d.get("attention_tier") or "")[:16],
                "has_screenshot": bool(d.get("screenshot_path")),
                "status": str(disp_status)[:32],
                "url": str(d.get("primary_source_url") or d.get("url") or "")[:220],
            })
    con.close()
    out["ok"] = True
except Exception as e:
    out["error"] = str(e)
print(json.dumps(out, ensure_ascii=False))
"#;
    let py = if cfg!(windows) { "python" } else { "python3" };
    let clean_path = db_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let mut cmd = Command::new(py);
    cmd.args(["-B", "-c", probe_script, &clean_path]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if let Ok(output) = cmd.output() {
        if output.status.success() {
            if let Ok(val) = serde_json::from_slice::<Value>(&output.stdout) {
                return val;
            }
        }
    }
    json!({
        "ok": false,
        "tables": [],
        "total_rows": 0,
        "recent_items": [],
        "size_bytes": fs::metadata(db_path).map(|m| m.len()).unwrap_or(0),
        "error": "只读探测数据库失败"
    })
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
                    if let Some(db_abs) = resolve_workspace_path(cards_root, &card_dir, db_rel) {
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
        let db_abs = resolve_workspace_path(cards_root, &card_dir, db_rel)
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
                if let Some(db_abs) = resolve_workspace_path(cards_root, &card_dir, db_rel) {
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

/// 在运行台沙箱内对已挂载的 SQLite `datastore` 条目执行一键人工挑片标记（`pinned` 置顶必讲 / `ignored` 剔除不播 / `normal` 恢复默认）。
pub fn runtime_vault_curate(
    cards_root: &Path,
    card_id: &str,
    vault_id: &str,
    item_id: i64,
    editorial_flag: &str,
) -> Result<Value, String> {
    if item_id <= 0 {
        return Err("无效的素材条目编号".to_owned());
    }
    let norm_flag = match editorial_flag.trim() {
        "pinned" => "pinned",
        "ignored" => "ignored",
        "normal" | "" => "normal",
        _ => return Err("挑片标记仅允许 pinned / ignored / normal".to_owned()),
    };
    let card_dir = resolve_card_dir(cards_root, card_id)?;
    let slots_doc = load_slots_doc(&card_dir).ok_or_else(|| "卡带未配置下挂仓".to_owned())?;
    let vault = slots_doc["attached_vaults"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["id"].as_str() == Some(vault_id)))
        .ok_or_else(|| format!("未找到下挂仓：{vault_id}"))?;
    if vault["kind"].as_str() != Some("datastore") {
        return Err("仅结构化数据仓支持条目级置顶与剔除挑片".to_owned());
    }
    let db_rel = vault["db_path"].as_str().unwrap_or("");
    let db_abs = resolve_workspace_path(cards_root, &card_dir, db_rel)
        .ok_or_else(|| "数据仓路径不存在或越出工作区沙箱".to_owned())?;
    let clean_path = clean_display_path(&db_abs);
    let update_script = r#"
import sys, json, sqlite3
p, item_id, flag = sys.argv[1], int(sys.argv[2]), sys.argv[3]
con = sqlite3.connect(p, timeout=5.0)
try:
    cur = con.cursor()
    cols = [r[1] for r in cur.execute('PRAGMA table_info("news_items")').fetchall()]
    if not cols:
        raise RuntimeError("当前数据仓不含 news_items 素材表")
    if "editorial_flag" not in cols:
        cur.execute('ALTER TABLE "news_items" ADD COLUMN editorial_flag TEXT NOT NULL DEFAULT "normal"')
    cur.execute('UPDATE "news_items" SET editorial_flag = ? WHERE id = ?', (flag, item_id))
    changed = cur.rowcount
    con.commit()
    print(json.dumps({"ok": True, "changed": changed}))
except Exception as e:
    print(json.dumps({"ok": False, "error": str(e)}))
finally:
    con.close()
"#;
    let py = if cfg!(windows) { "python" } else { "python3" };
    let mut cmd = Command::new(py);
    cmd.args([
        "-B",
        "-c",
        update_script,
        &clean_path,
        &item_id.to_string(),
        norm_flag,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("调用数据仓更新失败：{e}"))?;
    let res: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| json!({"ok": false, "error": "解析挑片更新结果失败"}));
    if res["ok"].as_bool() != Some(true) {
        return Err(res["error"].as_str().unwrap_or("挑片标记写入失败").to_owned());
    }
    let refreshed = probe_sqlite_readonly(&db_abs);
    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "vault_id": vault_id,
        "item_id": item_id,
        "editorial_flag": norm_flag,
        "datastore": refreshed,
    }))
}

/// 扫描工作区内各卡带共享的数据仓拓扑与实时鲜活库存（如 `ai-radar-pulse` ⇄ `ai-daily-brief` 共享 `radar.db` 待播余粮）。
pub fn runtime_supply_chain(
    cards_root: &Path,
    registered_cards: &[(String, String)],
) -> Result<Value, String> {
    let mut card_dirs: Vec<(String, PathBuf)> = Vec::new();
    for (cid, rel_path) in registered_cards {
        let dir = match Path::new(rel_path).parent().filter(|p| !p.as_os_str().is_empty()) {
            Some(parent) => cards_root.join(parent),
            None => cards_root.to_path_buf(),
        };
        if dir.join("slots.json").is_file()
            && let Ok(canon) = dir.canonicalize()
        {
            card_dirs.push((cid.clone(), canon));
        }
    }
    if card_dirs.is_empty()
        && let Ok(rd) = fs::read_dir(cards_root)
    {
        for entry in rd.flatten().take(48) {
            let p = entry.path();
            if p.is_dir() && p.join("slots.json").is_file() {
                if let Some(cid) = p.file_name().and_then(|n| n.to_str()) {
                    if let Ok(canon) = p.canonicalize() {
                        card_dirs.push((cid.to_owned(), canon));
                    }
                }
            }
        }
    }
    card_dirs.sort_by(|a, b| a.0.cmp(&b.0));

    let mut db_probes: BTreeMap<String, (PathBuf, Value)> = BTreeMap::new();
    let mut db_cards: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();

    for (cid, cdir) in &card_dirs {
        let Some(slots_doc) = load_slots_doc(cdir) else {
            continue;
        };
        let Some(vaults) = slots_doc["attached_vaults"].as_array() else {
            continue;
        };
        for v in vaults {
            if v["kind"].as_str() != Some("datastore") {
                continue;
            }
            let Some(db_rel) = v["db_path"].as_str() else {
                continue;
            };
            let Some(db_abs) = resolve_workspace_path(cards_root, cdir, db_rel) else {
                continue;
            };
            let db_key = clean_display_path(&db_abs).to_ascii_lowercase();
            let vid = v["id"].as_str().unwrap_or("datastore").to_owned();
            let vtitle = v["title"].as_str().unwrap_or(&vid).to_owned();
            db_probes
                .entry(db_key.clone())
                .or_insert_with(|| (db_abs.clone(), probe_sqlite_readonly(&db_abs)));
            db_cards
                .entry(db_key)
                .or_default()
                .push((cid.clone(), vid, vtitle));
        }
    }

    let mut by_card = serde_json::Map::new();
    let mut shared_stores = Vec::new();
    for (db_key, members) in &db_cards {
        let Some((db_abs, probe)) = db_probes.get(db_key) else {
            continue;
        };
        let db_name = db_abs
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("datastore.db")
            .to_owned();
        let main_rows = probe["main_rows"].as_u64().unwrap_or(0);
        let unbroadcast = probe["unbroadcast_count"].as_u64().unwrap_or(0);
        let fresh_24h = probe["fresh_24h_unbroadcast"].as_u64().unwrap_or(0);
        let pinned = probe["pinned_count"].as_u64().unwrap_or(0);
        let ignored = probe["ignored_count"].as_u64().unwrap_or(0);
        let aired = probe["aired_count"].as_u64().unwrap_or(0);
        let episodes_ready = unbroadcast / 6;
        let all_cids: Vec<String> = members.iter().map(|m| m.0.clone()).collect();

        for (cid, vid, vtitle) in members {
            let peers: Vec<String> = all_cids
                .iter()
                .filter(|x| *x != cid)
                .cloned()
                .collect();
            by_card.insert(
                cid.clone(),
                json!({
                    "vault_id": vid,
                    "vault_title": vtitle,
                    "db_name": db_name,
                    "main_rows": main_rows,
                    "unbroadcast_count": unbroadcast,
                    "fresh_24h_unbroadcast": fresh_24h,
                    "pinned_count": pinned,
                    "ignored_count": ignored,
                    "aired_count": aired,
                    "episodes_ready": episodes_ready,
                    "peer_card_ids": peers,
                }),
            );
        }
        shared_stores.push(json!({
            "db_name": db_name,
            "vault_title": members.first().map(|m| m.2.as_str()).unwrap_or(&db_name),
            "card_ids": all_cids,
            "main_rows": main_rows,
            "unbroadcast_count": unbroadcast,
            "fresh_24h_unbroadcast": fresh_24h,
            "pinned_count": pinned,
            "ignored_count": ignored,
            "aired_count": aired,
            "episodes_ready": episodes_ready,
        }));
    }

    Ok(json!({
        "ok": true,
        "by_card": by_card,
        "shared_stores": shared_stores,
    }))
}

// ==================== R5 零命令行本机环境与密钥体检面板 ====================

fn mask_secret_preview(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••{tail}")
}

fn read_local_env_key(var_name: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let content = fs::read_to_string(dir.join("local.env")).ok()?;
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == var_name
        {
            let val = v.trim().trim_matches('"').trim();
            if !val.is_empty() {
                return Some(val.to_owned());
            }
        }
    }
    None
}

fn read_hkcu_env_key(var_name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("reg")
            .args(["query", "HKCU\\Environment", "/v", var_name])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains(var_name) {
                    if let Some(pos) = line.find("REG_SZ") {
                        let val = line[pos + 6..].trim();
                        if !val.is_empty() {
                            return Some(val.to_owned());
                        }
                    } else if let Some(pos) = line.find("REG_EXPAND_SZ") {
                        let val = line[pos + 13..].trim();
                        if !val.is_empty() {
                            return Some(val.to_owned());
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = var_name;
    }
    None
}

fn resolve_runtime_key_status(var_name: &str) -> (bool, String, &'static str) {
    if let Some(v) = read_hkcu_env_key(var_name) {
        return (true, mask_secret_preview(&v), "Windows 用户环境");
    }
    if let Some(v) = read_local_env_key(var_name) {
        return (true, mask_secret_preview(&v), "便携 local.env");
    }
    if let Ok(v) = std::env::var(var_name) {
        let t = v.trim();
        if !t.is_empty() {
            return (true, mask_secret_preview(t), "当前进程环境");
        }
    }
    (false, String::new(), "未配置")
}

fn probe_cli_version(bin: &str, arg: &str) -> (bool, String) {
    let mut cmd = Command::new(bin);
    cmd.arg(arg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => {
            let txt = String::from_utf8_lossy(&out.stdout);
            let err = String::from_utf8_lossy(&out.stderr);
            let first = txt
                .lines()
                .chain(err.lines())
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("已就绪");
            let short: String = first.chars().take(46).collect();
            (true, short)
        }
        _ => (false, "未检测到".to_owned()),
    }
}

fn probe_headless_browser() -> (bool, String) {
    #[cfg(windows)]
    {
        let mut cands = vec![
            (
                "Chrome",
                PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            ),
            (
                "Chrome",
                PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
            ),
            (
                "Edge",
                PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            ),
            (
                "Edge",
                PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
            ),
        ];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            cands.push((
                "Chrome",
                Path::new(&local).join(r"Google\Chrome\Application\chrome.exe"),
            ));
            cands.push((
                "Edge",
                Path::new(&local).join(r"Microsoft\Edge\Application\msedge.exe"),
            ));
        }
        for (name, p) in cands {
            if p.is_file() {
                return (true, format!("{name} 无头取证已就绪"));
            }
        }
    }
    for (label, bin) in [
        ("Chrome", "google-chrome"),
        ("Chromium", "chromium"),
        ("Edge", "msedge"),
    ] {
        let (ok, _) = probe_cli_version(bin, "--version");
        if ok {
            return (true, format!("{label} 无头取证已就绪"));
        }
    }
    (false, "未检测到 Chrome / Edge".to_owned())
}

/// 探测运行台零命令行环境与核心密钥就绪状态（绝不回传任何明文密钥）。
pub fn runtime_env_health() -> Value {
    let (ds_ok, ds_mask, ds_src) = resolve_runtime_key_status("DEEPSEEK_API_KEY");
    let (gm_ok, gm_mask, gm_src) = resolve_runtime_key_status("GEMINI_API_KEY");
    let (br_ok, br_detail) = probe_headless_browser();
    let (ff_ok, ff_detail) = probe_cli_version("ffmpeg", "-version");
    let (py_ok, py_detail) = probe_cli_version(if cfg!(windows) { "python" } else { "python3" }, "--version");
    let (nd_ok, nd_detail) = probe_cli_version("node", "--version");

    let all_core_ready = (ds_ok || gm_ok) && py_ok;
    let missing_count = [!ds_ok, !gm_ok, !br_ok, !ff_ok, !py_ok, !nd_ok]
        .into_iter()
        .filter(|x| *x)
        .count();

    json!({
        "ok": true,
        "all_core_ready": all_core_ready,
        "missing_count": missing_count,
        "keys": [
            {
                "id": "DEEPSEEK_API_KEY",
                "label": "DeepSeek API Key",
                "usage": "驱动运行台 AI 值班管家、联网搜索与新闻主编提炼打分",
                "configured": ds_ok,
                "masked": ds_mask,
                "source": ds_src,
            },
            {
                "id": "GEMINI_API_KEY",
                "label": "Google Gemini API Key",
                "usage": "驱动 Nano Banana 分镜生图、多模态审图与双模型红线质检",
                "configured": gm_ok,
                "masked": gm_mask,
                "source": gm_src,
            }
        ],
        "tools": [
            { "id": "browser", "label": "无头实拍浏览器", "ready": br_ok, "detail": br_detail },
            { "id": "ffmpeg", "label": "FFmpeg 视频合成", "ready": ff_ok, "detail": ff_detail },
            { "id": "python", "label": "Python 3 运行时", "ready": py_ok, "detail": py_detail },
            { "id": "node", "label": "Node.js 渲染运行时", "ready": nd_ok, "detail": nd_detail },
        ]
    })
}

fn write_local_env_updates(updates: &[(&str, Option<&str>)]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("定位程序目录失败：{e}"))?;
    let dir = exe.parent().ok_or_else(|| "定位程序父目录失败".to_owned())?;
    let env_path = dir.join("local.env");
    let existing = fs::read_to_string(&env_path).unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    let mut handled: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim().trim_start_matches('\u{feff}');
        if !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && let Some((k, _)) = trimmed.split_once('=')
        {
            let key = k.trim();
            if let Some((_, new_val)) = updates.iter().find(|(uk, _)| *uk == key) {
                handled.insert(key.to_owned());
                if let Some(v) = new_val {
                    lines.push(format!("{key}={v}"));
                }
                continue;
            }
        }
        lines.push(raw_line.to_owned());
    }
    for (k, new_val) in updates {
        if !handled.contains(*k)
            && let Some(v) = new_val
        {
            lines.push(format!("{k}={v}"));
        }
    }
    let mut body = lines.join("\n");
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    fs::write(&env_path, body).map_err(|e| format!("写入便携 local.env 失败：{e}"))
}

/// 一键保存或清空白名单密钥（同时持久化到 Windows 用户级 `HKCU\Environment` 与程序同目录 `local.env`，无需敲命令行或重启电脑）。
pub fn runtime_env_save_keys(patch: &Value) -> Result<Value, String> {
    const ALLOWED: [&str; 2] = ["DEEPSEEK_API_KEY", "GEMINI_API_KEY"];
    let mut updates: Vec<(&'static str, Option<String>)> = Vec::new();

    for key in ALLOWED {
        let clear_flag = patch
            .get(&format!("clear_{key}"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if clear_flag {
            updates.push((key, None));
            continue;
        }
        if let Some(raw_val) = patch.get(key).and_then(Value::as_str) {
            let trimmed = raw_val.trim();
            if trimmed.is_empty() || trimmed.contains('•') {
                continue;
            }
            if trimmed.len() > 512 || trimmed.contains(['\r', '\n', '\0']) {
                return Err(format!("{key} 格式不合法"));
            }
            updates.push((key, Some(trimmed.to_owned())));
        }
    }

    if updates.is_empty() {
        return Ok(runtime_env_health());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for (k, val_opt) in &updates {
            let mut cmd = Command::new("reg");
            match val_opt {
                Some(v) => {
                    cmd.args(["add", "HKCU\\Environment", "/v", k, "/t", "REG_SZ", "/d", v, "/f"]);
                }
                None => {
                    cmd.args(["delete", "HKCU\\Environment", "/v", k, "/f"]);
                }
            }
            cmd.creation_flags(0x0800_0000);
            let _ = cmd.output();
        }
    }

    let borrowed: Vec<(&str, Option<&str>)> = updates
        .iter()
        .map(|(k, v)| (*k, v.as_deref()))
        .collect();
    let _ = write_local_env_updates(&borrowed);

    let saved_deepseek = updates
        .iter()
        .any(|(k, v)| *k == "DEEPSEEK_API_KEY" && v.is_some());
    let mut health = runtime_env_health();
    if let Some(obj) = health.as_object_mut() {
        obj.insert("saved_deepseek".into(), Value::Bool(saved_deepseek));
    }
    Ok(health)
}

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

fn clean_display_path(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned()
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
