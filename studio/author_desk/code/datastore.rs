//! C3 作者开发台 · 通用只读/可控 SQLite 数据仓与信源配置桥接（零新增 Cargo 依赖）。

use super::common::{
    MEDIA_SEQ, find_vault_spec, is_safe_slug, resolve_jailed_rel_path, resolve_workspace_root,
};
use serde_json::{Value, json};
use std::{
    env,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::Ordering,
};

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
