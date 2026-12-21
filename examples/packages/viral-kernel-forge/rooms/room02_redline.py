"""Room 02 · 第一道闸：时效与去重过滤 + Gemini Decision 2『低成本去视频复刻 & 反卖课水帖』红线一票否决门。"""

from __future__ import annotations

import concurrent.futures
import hashlib
import json
import re
import sqlite3
import time
from pathlib import Path
from typing import Any
from urllib.parse import parse_qsl, urlencode, urlparse, urlunparse

from rooms.decision_client import call_gemini_decision, load_decision_cache, save_decision_cache

ROOT_DIR = Path(__file__).resolve().parent.parent
REDLINES_PATH = ROOT_DIR / "config" / "redlines" / "redline_rules.json"
POOL_CACHE_PATH = ROOT_DIR / "data" / "raw_pool_cache.json"
SURVIVORS_PATH = ROOT_DIR / "data" / "redline_survivors.json"
DB_PATH = ROOT_DIR / "data" / "arsenal.db"

STRIP_PARAMS = {
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "ref", "source", "fbclid", "gclid", "spm_id_from", "vd_source", "si", "pp",
}


def canonicalize_url(raw: str) -> str:
    s = (raw or "").strip()
    if not s:
        return ""
    try:
        u = urlparse(s)
        if u.scheme not in ("http", "https") or not u.netloc:
            return s.lower()
        host = u.netloc.lower()
        if host.startswith("www."):
            host = host[4:]
        if host == "youtu.be":
            vid = (u.path or "").strip("/")
            return f"https://youtube.com/watch?v={vid}" if vid else s.lower()
        path = re.sub(r"/+$", "", u.path or "") or "/"
        qs = [
            (k, v)
            for k, v in parse_qsl(u.query, keep_blank_values=False)
            if k.lower() not in STRIP_PARAMS and not k.lower().startswith("utm_")
        ]
        qs.sort()
        return urlunparse(("https", host, path, "", urlencode(qs), ""))
    except Exception:
        return s.lower()


def title_fingerprint(title: str) -> str:
    norm = re.sub(r"[^a-z0-9\u4e00-\u9fff]+", "", (title or "").lower())
    return hashlib.sha256(norm.encode("utf-8")).hexdigest()[:24]


def open_arsenal_db() -> sqlite3.Connection:
    DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(str(DB_PATH), timeout=10)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA temp_store=MEMORY")
    con.execute("PRAGMA journal_mode=DELETE")
    con.execute("PRAGMA busy_timeout=5000")
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS viral_kernels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            canon_url TEXT UNIQUE NOT NULL,
            title_hash TEXT NOT NULL,
            track_id TEXT NOT NULL,
            track_name TEXT NOT NULL,
            source_name TEXT NOT NULL,
            origin_url TEXT NOT NULL,
            raw_title TEXT NOT NULL,
            zh_title TEXT NOT NULL,
            kernel_score REAL DEFAULT 7.5,
            outlier_ratio REAL DEFAULT 1.0,
            recommended_pipeline TEXT DEFAULT '',
            hook_formula TEXT DEFAULT '',
            slot_chain_json TEXT DEFAULT '[]',
            writer_system_prompt TEXT DEFAULT '',
            feedstock_json TEXT DEFAULT '[]',
            top_comment_insight TEXT DEFAULT '',
            published_at INTEGER DEFAULT 0,
            forged_at INTEGER NOT NULL,
            forge_engine TEXT DEFAULT '',
            origin_screenshot_path TEXT DEFAULT '',
            card_image_path TEXT DEFAULT '',
            blueprint_md_path TEXT DEFAULT ''
        )
        """
    )
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS feedstock_items (
            seed_id TEXT PRIMARY KEY,
            kernel_id INTEGER NOT NULL,
            track_id TEXT NOT NULL,
            track_name TEXT NOT NULL,
            recommended_pipeline TEXT NOT NULL,
            seed_title TEXT NOT NULL,
            opening_hook TEXT NOT NULL,
            core_mechanism TEXT NOT NULL,
            twist_payoff TEXT NOT NULL,
            ready_input_prompt TEXT NOT NULL,
            status TEXT DEFAULT 'ready',
            created_at INTEGER NOT NULL
        )
        """
    )
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS seen_candidates (
            canon_url TEXT PRIMARY KEY,
            title_hash TEXT NOT NULL,
            raw_title TEXT DEFAULT '',
            reason TEXT DEFAULT '',
            seen_at INTEGER NOT NULL
        )
        """
    )
    con.execute("CREATE INDEX IF NOT EXISTS idx_kernels_forged ON viral_kernels(forged_at DESC)")
    con.execute("CREATE INDEX IF NOT EXISTS idx_feedstock_status ON feedstock_items(status, created_at DESC)")
    con.commit()
    return con


def mark_candidate_seen(canon_url: str, title_hash: str, raw_title: str, reason: str) -> None:
    if not canon_url:
        return
    con = open_arsenal_db()
    try:
        con.execute(
            "INSERT OR REPLACE INTO seen_candidates (canon_url, title_hash, raw_title, reason, seen_at) VALUES (?, ?, ?, ?, ?)",
            (canon_url, title_hash, raw_title[:180], reason[:96], int(time.time())),
        )
        con.commit()
    finally:
        con.close()


def decision_redline_gate(
    crawl_pack: dict[str, Any],
    max_age_hours: str = "all_classic",
) -> dict[str, Any]:
    """步骤 02：砍除超期/已拆解项 + Gemini Decision 2 一票否决重视频实拍与卖课软广水帖。"""
    pool_file = Path(str(crawl_pack.get("pool_cache_path") or POOL_CACHE_PATH))
    raw_items: list[dict[str, Any]] = []
    if pool_file.is_file():
        try:
            raw_items = list((json.loads(pool_file.read_text(encoding="utf-8")) or {}).get("items") or [])
        except Exception:
            raw_items = []

    red_cfg = json.loads(REDLINES_PATH.read_text(encoding="utf-8"))
    prob_thresh = float(red_cfg.get("pass_probability_threshold", 0.50))
    hard_blocks = [str(w).lower() for w in (red_cfg.get("hard_block_keywords") or [])]
    instructions = str(red_cfg.get("redline_instructions") or "")

    raw_age_str = str(max_age_hours or "all_classic").strip().lower()
    if raw_age_str in ("all_classic", "all", "0", "unlimited"):
        age_limit = 876000.0  # 不限发布年份，专收百万播放经典神作（已入仓自动永久去重）
    else:
        try:
            age_limit = max(24.0, float(raw_age_str))
        except Exception:
            age_limit = 876000.0

    con = open_arsenal_db()
    try:
        existing_kernels = int(con.execute("SELECT COUNT(*) FROM viral_kernels").fetchone()[0])
        existing_seeds = int(con.execute("SELECT COUNT(*) FROM feedstock_items").fetchone()[0])
        seen_urls = {r[0] for r in con.execute("SELECT canon_url FROM seen_candidates").fetchall()}
        seen_urls |= {r[0] for r in con.execute("SELECT canon_url FROM viral_kernels").fetchall()}
        seen_hashes = {r[0] for r in con.execute("SELECT title_hash FROM viral_kernels").fetchall()}
    finally:
        con.close()

    now_ts = int(time.time())
    pre_filtered: list[dict[str, Any]] = []
    vip_passthrough: list[dict[str, Any]] = []
    seen_in_batch: set[str] = set()
    dropped_age = 0
    dropped_dup = 0
    dropped_kw = 0

    for it in raw_items:
        cu = canonicalize_url(str(it.get("url") or ""))
        title = str(it.get("title") or "").strip()
        if not cu or not title or cu in seen_in_batch:
            continue
        seen_in_batch.add(cu)
        th = title_fingerprint(title)

        if it.get("is_vip"):
            enriched = dict(it)
            enriched["canon_url"] = cu
            enriched["title_hash"] = th
            enriched["age_hours"] = 1.0
            enriched["redline_prob"] = 0.99
            vip_passthrough.append(enriched)
            continue

        if cu in seen_urls or th in seen_hashes:
            dropped_dup += 1
            continue

        if str(it.get("track_id") or "") == "ui_craft_light_desktop" or str(it.get("source_kind") or "") == "ui_showcase":
            enriched = dict(it)
            enriched["canon_url"] = cu
            enriched["title_hash"] = th
            enriched["age_hours"] = 1.0
            enriched["redline_prob"] = 0.96
            vip_passthrough.append(enriched)
            continue

        pub_ts = int(it.get("published_at") or 0)
        age_h = (now_ts - pub_ts) / 3600.0 if pub_ts > 0 else 9999.0
        if age_h > age_limit or age_h < -3:
            dropped_age += 1
            continue

        blob_low = f"{title} {it.get('snippet') or ''}".lower()
        if any(bw in blob_low for bw in hard_blocks):
            dropped_kw += 1
            mark_candidate_seen(cu, th, title, "hard_block_keyword")
            continue

        enriched = dict(it)
        enriched["canon_url"] = cu
        enriched["title_hash"] = th
        enriched["age_hours"] = round(max(0.1, age_h), 1)
        pre_filtered.append(enriched)

    # 调用 Gemini Decision 2 批量评估低成本复刻红线
    cache = load_decision_cache()
    to_eval = [it for it in pre_filtered if "redline_prob" not in (cache.get(it["canon_url"]) or {})]
    prob_map: dict[str, float] = {
        it["canon_url"]: float(cache[it["canon_url"]]["redline_prob"])
        for it in pre_filtered
        if "redline_prob" in (cache.get(it["canon_url"]) or {})
    }

    engine_tag = "gemini-decision-2"
    if to_eval:
        chunks = [to_eval[i : i + 18] for i in range(0, len(to_eval), 18)]

        def eval_chunk(chunk: list[dict[str, Any]]) -> tuple[dict[str, float], str]:
            lines = []
            qs: dict[str, dict[str, Any]] = {}
            for idx, it in enumerate(chunk):
                snip = re.sub(r"\s+", " ", str(it.get("snippet") or ""))[:220]
                lines.append(
                    f"[C{idx}] Track={it.get('track_name')} | Source={it.get('source_name')} | "
                    f"Views={it.get('views')} | Likes={it.get('likes')} | Outlier={it.get('outlier_ratio')}x | "
                    f"Title={it.get('title')} | Excerpt={snip}"
                )
                qs[f"c{idx}_pass"] = {
                    "type": "noul",
                    "instructions": f"For item [C{idx}]: {instructions}",
                }
            answers, _, err = call_gemini_decision("\n".join(lines), qs, timeout=22)
            if err or not answers:
                return ({it["canon_url"]: 0.72 for it in chunk}, f"rule-fallback({err[:32]})")
            out_m: dict[str, float] = {}
            for idx, it in enumerate(chunk):
                ans = answers.get(f"c{idx}_pass") or {}
                out_m[it["canon_url"]] = round(float(ans.get("noul") if ans.get("noul") is not None else 0.65), 4)
            return (out_m, "gemini-decision-2")

        with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
            for chunk, (m_res, eng) in zip(chunks, ex.map(eval_chunk, chunks)):
                if eng != "gemini-decision-2":
                    engine_tag = eng
                for it in chunk:
                    cu = it["canon_url"]
                    p = m_res.get(cu, 0.65)
                    prob_map[cu] = p
                    entry = dict(cache.get(cu) or {})
                    entry["redline_prob"] = p
                    entry["ts"] = now_ts
                    cache[cu] = entry
        save_decision_cache(cache)

    survivors: list[dict[str, Any]] = list(vip_passthrough)
    dropped_redline = 0
    for it in pre_filtered:
        p = prob_map.get(it["canon_url"], 0.65)
        if p < prob_thresh:
            dropped_redline += 1
            mark_candidate_seen(it["canon_url"], it["title_hash"], it["title"], f"redline_reject({p:.2f})")
            continue
        it["redline_prob"] = p
        survivors.append(it)

    SURVIVORS_PATH.parent.mkdir(parents=True, exist_ok=True)
    SURVIVORS_PATH.write_text(
        json.dumps({"ts": now_ts, "survivors": survivors}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )

    stats = {
        "raw_total": len(raw_items),
        "dropped_dup": dropped_dup,
        "dropped_age": dropped_age,
        "dropped_kw": dropped_kw,
        "dropped_redline": dropped_redline,
        "survivors_count": len(survivors),
        "redline_engine": engine_tag,
    }
    return {
        "fresh_empty": len(survivors) == 0,
        "survivors_path": str(SURVIVORS_PATH),
        "existing_kernels": existing_kernels,
        "existing_seeds": existing_seeds,
        "stats": stats,
        "redline_headline": (
            f"红线过筛：候选 {len(raw_items)} → 剔除重复 {dropped_dup} / 超期 {dropped_age} / 高成本视频或水帖 {dropped_redline + dropped_kw} → 放行 {len(survivors)} 条低成本可复刻苗子"
        ),
    }
