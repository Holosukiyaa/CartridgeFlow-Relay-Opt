//! B6 无头运行服务与通知 · SQLite 专属新闻库 Python 3 桥接。

use serde_json::Value;
use std::{
    env,
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const NEWS_BRIDGE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BRIDGE_OUTPUT_BYTES: u64 = 16 * 1024 * 1024;

// ==================== SQLite 专属新闻库桥接（零 Rust 依赖，复用 Python 3 sqlite3） ====================

const NEWS_BRIDGE_PY: &str = r#"
import json, sqlite3, sys, time
from pathlib import Path

req = json.loads((sys.stdin.buffer.read().decode("utf-8") or "{}"))
db_path = Path(req["db_path"]).expanduser()
db_path.parent.mkdir(parents=True, exist_ok=True)
conn = None
last_err = None
for _attempt in range(4):
    try:
        conn = sqlite3.connect(str(db_path), timeout=15.0)
        break
    except sqlite3.OperationalError as e:
        last_err = e
        time.sleep(0.25)
if conn is None:
    raise last_err
conn.row_factory = sqlite3.Row
conn.execute("PRAGMA busy_timeout=10000;")

action = req.get("action", "query")

def ensure_tables():
    conn.execute("PRAGMA journal_mode=WAL;")
    conn.execute("""
    CREATE TABLE IF NOT EXISTS news_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        url_hash TEXT UNIQUE NOT NULL,
        url TEXT NOT NULL,
        title TEXT NOT NULL,
        source TEXT NOT NULL,
        category TEXT DEFAULT 'general',
        summary TEXT DEFAULT '',
        content TEXT DEFAULT '',
        published_at INTEGER DEFAULT 0,
        fetched_at INTEGER NOT NULL,
        score REAL DEFAULT 0.0,
        editorial_flag TEXT DEFAULT 'normal',
        used_in_video TEXT DEFAULT ''
    )
    """)
    existing_cols = {r[1] for r in conn.execute("PRAGMA table_info(news_items)").fetchall()}
    for col, ddl in (
        ("canonical_url", "TEXT DEFAULT ''"),
        ("cluster_id", "TEXT DEFAULT ''"),
        ("zh_title", "TEXT DEFAULT ''"),
        ("key_takeaway", "TEXT DEFAULT ''"),
        ("tags_json", "TEXT DEFAULT '[]'"),
        ("primary_source_url", "TEXT DEFAULT ''"),
        ("primary_source_type", "TEXT DEFAULT ''"),
    ):
        if col not in existing_cols:
            conn.execute(f"ALTER TABLE news_items ADD COLUMN {col} {ddl}")

    conn.execute("""
    CREATE TABLE IF NOT EXISTS story_clusters (
        cluster_id TEXT PRIMARY KEY,
        headline TEXT NOT NULL,
        zh_headline TEXT DEFAULT '',
        summary TEXT DEFAULT '',
        key_takeaway TEXT DEFAULT '',
        primary_source_url TEXT NOT NULL,
        primary_source_type TEXT DEFAULT 'article',
        primary_source_name TEXT DEFAULT '',
        category TEXT DEFAULT 'ai',
        tags_json TEXT DEFAULT '[]',
        mention_count INTEGER DEFAULT 1,
        community_score REAL DEFAULT 0.0,
        heat_score REAL DEFAULT 0.0,
        sources_json TEXT DEFAULT '[]',
        entity_tokens_json TEXT DEFAULT '[]',
        hn_id TEXT DEFAULT '',
        evidence_status TEXT DEFAULT 'pending',
        enrich_status TEXT DEFAULT 'pending',
        editorial_flag TEXT DEFAULT 'normal',
        used_in_video TEXT DEFAULT '',
        first_seen_at INTEGER NOT NULL,
        last_seen_at INTEGER NOT NULL
    )
    """)
    conn.execute("""
    CREATE TABLE IF NOT EXISTS evidence_quotes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        cluster_id TEXT NOT NULL,
        quote_hash TEXT UNIQUE NOT NULL,
        speaker TEXT NOT NULL,
        role_or_channel TEXT DEFAULT '',
        quote_text TEXT NOT NULL,
        zh_translation TEXT DEFAULT '',
        permalink TEXT DEFAULT '',
        score INTEGER DEFAULT 0,
        created_at INTEGER NOT NULL
    )
    """)
    conn.execute("""
    CREATE TABLE IF NOT EXISTS evidence_assets (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        cluster_id TEXT NOT NULL,
        asset_hash TEXT UNIQUE NOT NULL,
        asset_type TEXT NOT NULL,
        local_rel_path TEXT NOT NULL,
        width INTEGER DEFAULT 0,
        height INTEGER DEFAULT 0,
        caption TEXT DEFAULT '',
        source_url TEXT DEFAULT '',
        created_at INTEGER NOT NULL
    )
    """)
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_fetched ON news_items(fetched_at DESC)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_flag ON news_items(editorial_flag)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_used ON news_items(used_in_video)")
    conn.commit()

existing_tables = {
    r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()
}
if action != "query" or not {"news_items", "story_clusters", "evidence_quotes", "evidence_assets"}.issubset(existing_tables):
    ensure_tables()
else:
    cols_now = {r[1] for r in conn.execute("PRAGMA table_info(news_items)").fetchall()}
    if not {"zh_title", "cluster_id", "primary_source_url", "key_takeaway"}.issubset(cols_now):
        ensure_tables()
if action == "query":
    q = (req.get("q") or "").strip()
    source = (req.get("source") or "").strip()
    flag = (req.get("flag") or "").strip()
    origin_type = (req.get("origin_type") or "").strip()
    evidence = (req.get("evidence") or "").strip()
    used_filter = (req.get("used") or "").strip()
    sort_by = (req.get("sort") or "heat").strip()
    unused_only = bool(req.get("unused_only", False))
    limit = max(1, min(int(req.get("limit", 80)), 200))
    where, params = [], []
    if q:
        like = f"%{q}%"
        where.append("(n.title LIKE ? OR n.zh_title LIKE ? OR n.summary LIKE ? OR n.key_takeaway LIKE ? OR n.source LIKE ? OR n.category LIKE ?)")
        params.extend([like, like, like, like, like, like])
    if source:
        where.append("n.source = ?")
        params.append(source)
    if flag in ("normal", "pinned", "ignored"):
        where.append("n.editorial_flag = ?")
        params.append(flag)
    if origin_type:
        where.append("COALESCE(NULLIF(c.primary_source_type, ''), NULLIF(n.primary_source_type, ''), 'article') = ?")
        params.append(origin_type)
    if evidence == "full":
        where.append("c.evidence_status IN ('done', 'partial_gated')")
    elif evidence == "with_quotes":
        where.append("EXISTS (SELECT 1 FROM evidence_quotes eq WHERE eq.cluster_id = n.cluster_id)")
    elif evidence == "with_assets":
        where.append("EXISTS (SELECT 1 FROM evidence_assets ea WHERE ea.cluster_id = n.cluster_id)")
    if unused_only or used_filter == "unused":
        where.append("(n.used_in_video IS NULL OR n.used_in_video = '')")
    elif used_filter == "used":
        where.append("(n.used_in_video IS NOT NULL AND n.used_in_video != '')")

    order_clauses = {
        "latest": "n.fetched_at DESC, n.id DESC",
        "quotes": "quote_cnt DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "assets": "asset_cnt DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "mentions": "COALESCE(c.mention_count, 1) DESC, COALESCE(c.heat_score, n.score) DESC, n.id DESC",
        "heat": "CASE n.editorial_flag WHEN 'pinned' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, CASE WHEN c.evidence_status IN ('done', 'partial_gated') THEN 0 ELSE 1 END, COALESCE(c.heat_score, n.score) DESC, n.fetched_at DESC, n.id DESC",
    }
    order_sql = order_clauses.get(sort_by, order_clauses["heat"])
    sql_where = (" WHERE " + " AND ".join(where)) if where else ""
    rows = conn.execute(
        f"""SELECT n.id, n.url_hash, n.url, n.title, n.zh_title, n.source, n.category,
                   n.summary, n.key_takeaway, n.published_at, n.fetched_at, n.score,
                   n.editorial_flag, n.used_in_video, n.cluster_id,
                   COALESCE(NULLIF(c.primary_source_url, ''), NULLIF(n.primary_source_url, ''), n.url) AS primary_source_url,
                   COALESCE(NULLIF(c.primary_source_type, ''), NULLIF(n.primary_source_type, ''), 'article') AS primary_source_type,
                   COALESCE(c.mention_count, 1) AS mention_count,
                   COALESCE(c.heat_score, n.score) AS heat_score,
                   COALESCE(c.evidence_status, 'none') AS evidence_status,
                   COALESCE(c.sources_json, '[]') AS cluster_sources_json,
                   (SELECT COUNT(*) FROM evidence_quotes eq WHERE eq.cluster_id = n.cluster_id) AS quote_cnt,
                   (SELECT COUNT(*) FROM evidence_assets ea WHERE ea.cluster_id = n.cluster_id) AS asset_cnt
            FROM news_items n
            LEFT JOIN story_clusters c ON c.cluster_id = n.cluster_id
            {sql_where}
            GROUP BY CASE WHEN n.cluster_id IS NOT NULL AND n.cluster_id != '' THEN n.cluster_id ELSE 'item-' || n.id END
            ORDER BY {order_sql}
            LIMIT ?""",
        params + [limit]
    ).fetchall()

    items_out = []
    cids = list({r["cluster_id"] for r in rows if r["cluster_id"]})
    quotes_by_cid = {}
    assets_by_cid = {}
    if cids:
        ph = ",".join("?" for _ in cids)
        for qr in conn.execute(
            f"SELECT id, cluster_id, speaker, role_or_channel, quote_text, zh_translation, permalink, score FROM evidence_quotes WHERE cluster_id IN ({ph}) ORDER BY score DESC, id ASC",
            cids,
        ).fetchall():
            quotes_by_cid.setdefault(qr["cluster_id"], []).append(dict(qr))
        for ar in conn.execute(
            f"SELECT id, cluster_id, asset_type, local_rel_path, width, height, caption, source_url FROM evidence_assets WHERE cluster_id IN ({ph}) ORDER BY CASE asset_type WHEN 'screenshot' THEN 0 WHEN 'figure' THEN 1 ELSE 2 END, id ASC",
            cids,
        ).fetchall():
            assets_by_cid.setdefault(ar["cluster_id"], []).append(dict(ar))

    for r in rows:
        d = dict(r)
        cid = d.get("cluster_id") or ""
        try:
            d["cluster_sources"] = json.loads(d.pop("cluster_sources_json", "[]") or "[]")
        except Exception:
            d["cluster_sources"] = []
        d["quotes"] = quotes_by_cid.get(cid, [])[:5]
        d["assets"] = assets_by_cid.get(cid, [])[:4]
        items_out.append(d)

    total = conn.execute("SELECT COUNT(*) FROM news_items").fetchone()[0]
    pinned = conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='pinned'").fetchone()[0]
    ignored = conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag='ignored'").fetchone()[0]
    unused = conn.execute("SELECT COUNT(*) FROM news_items WHERE (used_in_video IS NULL OR used_in_video='') AND editorial_flag!='ignored'").fetchone()[0]
    used_cnt = conn.execute("SELECT COUNT(*) FROM news_items WHERE (used_in_video IS NOT NULL AND used_in_video!='')").fetchone()[0]
    clusters_total = conn.execute("SELECT COUNT(*) FROM story_clusters").fetchone()[0]
    quotes_total = conn.execute("SELECT COUNT(*) FROM evidence_quotes").fetchone()[0]
    assets_total = conn.execute("SELECT COUNT(*) FROM evidence_assets").fetchone()[0]
    ev_full = conn.execute("SELECT COUNT(*) FROM story_clusters WHERE evidence_status IN ('done','partial_gated')").fetchone()[0]
    ev_quotes = conn.execute("SELECT COUNT(DISTINCT cluster_id) FROM evidence_quotes").fetchone()[0]
    ev_assets = conn.execute("SELECT COUNT(DISTINCT cluster_id) FROM evidence_assets").fetchone()[0]
    by_origin = [
        {"key": r[0] or "article", "count": r[1]}
        for r in conn.execute("""
            SELECT COALESCE(NULLIF(c.primary_source_type,''), NULLIF(n.primary_source_type,''), 'article') AS otype,
                   COUNT(DISTINCT CASE WHEN n.cluster_id!='' THEN n.cluster_id ELSE 'item-'||n.id END) AS cnt
            FROM news_items n LEFT JOIN story_clusters c ON c.cluster_id = n.cluster_id
            GROUP BY otype ORDER BY cnt DESC
        """).fetchall()
    ]
    by_source = [
        {"key": r[0], "count": r[1]}
        for r in conn.execute("""
            SELECT source, COUNT(DISTINCT CASE WHEN cluster_id!='' THEN cluster_id ELSE 'item-'||id END) AS cnt
            FROM news_items GROUP BY source ORDER BY cnt DESC, source ASC
        """).fetchall()
    ]
    sources = [r["key"] for r in by_source]
    out = {
        "ok": True,
        "db_path": str(db_path),
        "total": total,
        "pinned_count": pinned,
        "unused_count": unused,
        "clusters_total": clusters_total,
        "quotes_total": quotes_total,
        "assets_total": assets_total,
        "sources": sources,
        "facets": {
            "by_flag": {
                "all": clusters_total or total,
                "pinned": pinned,
                "unused": unused,
                "used": used_cnt,
                "ignored": ignored,
            },
            "by_evidence": {
                "full": ev_full,
                "with_quotes": ev_quotes,
                "with_assets": ev_assets,
            },
            "by_origin": by_origin,
            "by_source": by_source,
        },
        "items": items_out,
    }
elif action == "flag":
    raw_id = req.get("id")
    if isinstance(raw_id, bool) or raw_id is None:
        out = {"ok": False, "error": "id 必须为有效整数"}
    else:
        try:
            if isinstance(raw_id, float) and not raw_id.is_integer():
                raise ValueError("not integer")
            item_id = int(raw_id)
            if isinstance(raw_id, str) and raw_id.strip() != str(item_id):
                raise ValueError("not integer")
        except (TypeError, ValueError):
            out = {"ok": False, "error": "id 必须为有效整数"}
        else:
            new_flag = req.get("flag", "normal")
            if new_flag not in ("normal", "pinned", "ignored"):
                out = {"ok": False, "error": "flag 仅允许 normal / pinned / ignored"}
            else:
                row = conn.execute("SELECT cluster_id FROM news_items WHERE id = ?", (item_id,)).fetchone()
                cur = conn.execute("UPDATE news_items SET editorial_flag = ? WHERE id = ?", (new_flag, item_id))
                if row and row["cluster_id"]:
                    conn.execute("UPDATE story_clusters SET editorial_flag = ? WHERE cluster_id = ?", (new_flag, row["cluster_id"]))
                conn.commit()
                out = {"ok": cur.rowcount > 0, "id": item_id, "flag": new_flag}
elif action == "upsert":
    import hashlib
    items = req.get("items") or []
    inserted = 0
    now_ts = int(time.time())
    for it in items:
        url = (it.get("url") or "").strip()
        title = (it.get("title") or "").strip()
        source = (it.get("source") or "unknown").strip()
        if not url or not title:
            continue
        url_hash = hashlib.sha256(url.encode("utf-8")).hexdigest()
        cur = conn.execute(
            """INSERT OR IGNORE INTO news_items
               (url_hash, url, title, source, category, summary, content, published_at, fetched_at, score)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                url_hash, url, title, source,
                (it.get("category") or "general").strip(),
                (it.get("summary") or "").strip(),
                (it.get("content") or "").strip(),
                int(it.get("published_at") or now_ts),
                now_ts,
                float(it.get("score") or 0.0),
            )
        )
        if cur.rowcount > 0:
            inserted += 1
    conn.commit()
    total = conn.execute("SELECT COUNT(*) FROM news_items").fetchone()[0]
    out = {"ok": True, "inserted": inserted, "total": total}
else:
    out = {"ok": False, "error": f"unknown action {action}"}

sys.stdout.buffer.write(json.dumps(out, ensure_ascii=False).encode("utf-8"))
sys.stdout.buffer.flush()
"#;

fn find_python_bin() -> &'static str {
    if cfg!(windows) { "python" } else { "python3" }
}

pub fn run_news_bridge(payload: &Value) -> Result<Value, String> {
    if payload.get("action").and_then(Value::as_str) == Some("flag") {
        let valid_id = match payload.get("id") {
            Some(Value::Number(n)) => n.as_i64().is_some() || n.as_u64().is_some(),
            Some(Value::String(s)) => s.trim().parse::<i64>().is_ok(),
            _ => false,
        };
        if !valid_id {
            return Err("id 必须为有效整数".into());
        }
    }
    let py = env::var("CF_PYTHON_BIN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| find_python_bin().to_owned());
    let mut cmd = Command::new(&py);
    cmd.args(["-B", "-c", NEWS_BRIDGE_PY])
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
        .map_err(|e| format!("启动 Python ({py}) 访问新闻库失败：{e}"))?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_handle = thread::spawn(move || -> Vec<u8> {
        let mut buf = Vec::new();
        if let Some(p) = stdout_pipe {
            let _ = p.take(MAX_BRIDGE_OUTPUT_BYTES).read_to_end(&mut buf);
        }
        buf
    });
    let stderr_handle = thread::spawn(move || -> Vec<u8> {
        let mut buf = Vec::new();
        if let Some(p) = stderr_pipe {
            let _ = p.take(1024 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let _ = stdin.write_all(&bytes);
    }
    let deadline = Instant::now() + NEWS_BRIDGE_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_handle.join();
                    let _ = stderr_handle.join();
                    return Err("新闻库脚本执行超时（>30s）".into());
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(format!("等待新闻库响应失败：{e}"));
            }
        }
    };
    let stdout_bytes = stdout_handle.join().unwrap_or_default();
    let stderr_bytes = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        let err = String::from_utf8_lossy(&stderr_bytes);
        return Err(format!("新闻库脚本执行失败：{}", err.trim()));
    }
    serde_json::from_slice(&stdout_bytes).map_err(|e| format!("解析新闻库响应 JSON 失败：{e}"))
}
