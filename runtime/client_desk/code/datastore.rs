//! R5 客户运行台 · SQLite 数据仓只读探测、人工挑片标记与跨卡带供料拓扑。

use super::vault::{clean_display_path, load_slots_doc, resolve_card_dir, resolve_datastore_db_path};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn probe_sqlite_readonly(db_path: &Path) -> Value {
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
    let db_abs = resolve_datastore_db_path(cards_root, &card_dir, db_rel)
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
            let Some(db_abs) = resolve_datastore_db_path(cards_root, cdir, db_rel) else {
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
