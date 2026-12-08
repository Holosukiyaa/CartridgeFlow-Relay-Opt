"""SQLite schema & persistence layer for the CF-Relay news-harvester cartridge.

Backward-compatible with B6 `news_items` while adding full evidence-pack tables:
- `story_clusters`   : Cross-source event clusters with locked primary origin
- `evidence_quotes`  : Attributed quotes ("who said what") from primary pages & community discussions
- `evidence_assets`  : Verified local screenshots and high-res figures/charts
- `source_states`    : Per-source ETag / Last-Modified / failure backoff state
"""

from __future__ import annotations

import hashlib
import json
import sqlite3
import time
from pathlib import Path
from typing import Any


def open_news_db(db_path: Path) -> sqlite3.Connection:
    db_path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(db_path), timeout=15.0)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA journal_mode=WAL;")
    conn.execute("PRAGMA busy_timeout=8000;")
    conn.execute("PRAGMA foreign_keys=ON;")
    ensure_schema(conn)
    return conn


def ensure_schema(conn: sqlite3.Connection) -> None:
    conn.execute(
        """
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
        """
    )
    # Safe additive column migrations for existing B6 news.db files
    existing_cols = {
        row[1] for row in conn.execute("PRAGMA table_info(news_items)").fetchall()
    }
    extra_cols = [
        ("canonical_url", "TEXT DEFAULT ''"),
        ("cluster_id", "TEXT DEFAULT ''"),
        ("zh_title", "TEXT DEFAULT ''"),
        ("key_takeaway", "TEXT DEFAULT ''"),
        ("tags_json", "TEXT DEFAULT '[]'"),
        ("raw_metrics_json", "TEXT DEFAULT '{}'"),
        ("source_tier", "INTEGER DEFAULT 2"),
        ("primary_source_url", "TEXT DEFAULT ''"),
        ("primary_source_type", "TEXT DEFAULT ''"),
        ("fetch_status", "TEXT DEFAULT 'ingested'"),
        ("enrich_status", "TEXT DEFAULT 'pending'"),
        ("hn_id", "TEXT DEFAULT ''"),
    ]
    for col, ddl in extra_cols:
        if col not in existing_cols:
            conn.execute(f"ALTER TABLE news_items ADD COLUMN {col} {ddl}")

    conn.execute(
        """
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
        """
    )

    conn.execute(
        """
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
        """
    )

    conn.execute(
        """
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
        """
    )

    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS source_states (
            source_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            etag TEXT DEFAULT '',
            last_modified TEXT DEFAULT '',
            last_fetch_at INTEGER DEFAULT 0,
            last_success_at INTEGER DEFAULT 0,
            consecutive_failures INTEGER DEFAULT 0,
            cooldown_until INTEGER DEFAULT 0,
            last_error TEXT DEFAULT '',
            total_fetched INTEGER DEFAULT 0
        )
        """
    )

    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_fetched ON news_items(fetched_at DESC)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_cluster ON news_items(cluster_id)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_news_flag ON news_items(editorial_flag)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_clusters_heat ON story_clusters(heat_score DESC, last_seen_at DESC)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_quotes_cluster ON evidence_quotes(cluster_id)")
    conn.execute("CREATE INDEX IF NOT EXISTS idx_assets_cluster ON evidence_assets(cluster_id)")
    conn.commit()


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8", errors="ignore")).hexdigest()


def get_source_state(conn: sqlite3.Connection, source_id: str) -> dict[str, Any]:
    row = conn.execute(
        "SELECT * FROM source_states WHERE source_id = ?", (source_id,)
    ).fetchone()
    return dict(row) if row else {}


def update_source_success(
    conn: sqlite3.Connection,
    source_id: str,
    name: str,
    *,
    etag: str = "",
    last_modified: str = "",
    fetched_count: int = 0,
    now_ts: int | None = None,
) -> None:
    ts = now_ts or int(time.time())
    conn.execute(
        """
        INSERT INTO source_states
            (source_id, name, etag, last_modified, last_fetch_at, last_success_at,
             consecutive_failures, cooldown_until, last_error, total_fetched)
        VALUES (?, ?, ?, ?, ?, ?, 0, 0, '', ?)
        ON CONFLICT(source_id) DO UPDATE SET
            name = excluded.name,
            etag = CASE WHEN excluded.etag != '' THEN excluded.etag ELSE source_states.etag END,
            last_modified = CASE WHEN excluded.last_modified != '' THEN excluded.last_modified ELSE source_states.last_modified END,
            last_fetch_at = excluded.last_fetch_at,
            last_success_at = excluded.last_success_at,
            consecutive_failures = 0,
            cooldown_until = 0,
            last_error = '',
            total_fetched = source_states.total_fetched + excluded.total_fetched
        """,
        (source_id, name, etag, last_modified, ts, ts, fetched_count),
    )
    conn.commit()


def update_source_failure(
    conn: sqlite3.Connection,
    source_id: str,
    name: str,
    error_msg: str,
    now_ts: int | None = None,
) -> None:
    ts = now_ts or int(time.time())
    prev = get_source_state(conn, source_id)
    fails = int(prev.get("consecutive_failures") or 0) + 1
    # Exponential backoff: 15m -> 30m -> 60m -> 120m (max 6h)
    backoff_secs = min(6 * 3600, 900 * (2 ** min(fails - 1, 4)))
    cooldown = ts + backoff_secs
    conn.execute(
        """
        INSERT INTO source_states
            (source_id, name, last_fetch_at, consecutive_failures, cooldown_until, last_error)
        VALUES (?, ?, ?, ?, ?, ?)
        ON CONFLICT(source_id) DO UPDATE SET
            name = excluded.name,
            last_fetch_at = excluded.last_fetch_at,
            consecutive_failures = excluded.consecutive_failures,
            cooldown_until = excluded.cooldown_until,
            last_error = excluded.last_error
        """,
        (source_id, name, ts, fails, cooldown, error_msg[:400]),
    )
    conn.commit()


def upsert_quote(
    conn: sqlite3.Connection,
    cluster_id: str,
    speaker: str,
    role_or_channel: str,
    quote_text: str,
    permalink: str,
    score: int = 0,
    zh_translation: str = "",
) -> bool:
    clean_quote = " ".join(quote_text.split()).strip()
    if len(clean_quote) < 18:
        return False
    clean_quote = clean_quote[:600]
    qhash = sha256_text(f"{cluster_id}|{speaker.lower()}|{clean_quote[:160].lower()}")
    cur = conn.execute(
        """
        INSERT OR IGNORE INTO evidence_quotes
            (cluster_id, quote_hash, speaker, role_or_channel, quote_text,
             zh_translation, permalink, score, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        (
            cluster_id,
            qhash,
            speaker.strip()[:80] or "来源方",
            role_or_channel.strip()[:80],
            clean_quote,
            zh_translation.strip()[:600],
            permalink.strip()[:500],
            int(score),
            int(time.time()),
        ),
    )
    return cur.rowcount > 0


def upsert_asset(
    conn: sqlite3.Connection,
    cluster_id: str,
    asset_hash: str,
    asset_type: str,
    local_rel_path: str,
    width: int,
    height: int,
    caption: str,
    source_url: str,
) -> bool:
    cur = conn.execute(
        """
        INSERT OR IGNORE INTO evidence_assets
            (cluster_id, asset_hash, asset_type, local_rel_path, width, height,
             caption, source_url, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        (
            cluster_id,
            asset_hash,
            asset_type,
            local_rel_path.replace("\\", "/"),
            int(width),
            int(height),
            caption.strip()[:260],
            source_url.strip()[:500],
            int(time.time()),
        ),
    )
    return cur.rowcount > 0
