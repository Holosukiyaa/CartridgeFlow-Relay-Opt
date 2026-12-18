"""Room 02 · 第一道机制：24h 时效断头台 + Gemini Decision 2 红线规则仓一票否决门。

职责：
1. 读取下挂仓库 `config/redlines/redline_rules.json` 的红线规则与放行概率阈值。
2. 物理砍除一切 > `max_age_hours`（默认 24h）的旧闻、已入库/已审重复项及硬黑名单词。
3. 批量调用 `Gemini Decision 2`（`type: "noul"` 单步零输出费判定）对所有未审 24h 候选做红线资格审查：
   - 凡命中软广招聘、个人周末玩具套壳小仓库（Toy Wrapper）、琐碎小补丁、纯情绪水帖的候选，当场一票否决并记入 `seen_candidates` 黑名单！
4. 将全部通过红线的合格 24h 真新闻写入 `data/redline_survivors.json`，交由下一道机制（步骤 03）按大众关注度与价值排总榜。
"""

from __future__ import annotations

import concurrent.futures
import datetime as dt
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
SOURCES_PATH = ROOT_DIR / "config" / "sources" / "sources.json"
REDLINES_PATH = ROOT_DIR / "config" / "redlines" / "redline_rules.json"
DB_PATH = ROOT_DIR / "data" / "radar.db"
SURVIVORS_PATH = ROOT_DIR / "data" / "redline_survivors.json"

STRIP_PARAMS = {
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "ref", "source", "fbclid", "gclid", "mc_cid", "mc_eid", "spm", "from", "si", "s",
}

STOP_TOKENS = {
    "the", "and", "for", "with", "from", "that", "this", "into", "about", "after",
    "new", "now", "more", "using", "via", "show", "blog", "post", "release", "open", "source",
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


def entity_tokens(title: str, url: str = "") -> set[str]:
    toks: set[str] = set()
    for w in re.findall(r"[a-z][a-z0-9._-]{2,22}", (title or "").lower()):
        cw = w.strip("._-")
        if len(cw) >= 3 and cw not in STOP_TOKENS:
            toks.add(cw)
    m_arxiv = re.search(r"(\d{4}\.\d{4,5})", url or "")
    if m_arxiv:
        toks.add(f"arxiv:{m_arxiv.group(1)}")
    m_gh = re.match(r"^https?://(?:www\.)?github\.com/([^/]+)/([^/?#]+)", url or "")
    if m_gh:
        toks.add(f"gh:{m_gh.group(1).lower()}/{m_gh.group(2).lower()}")
    return toks


def open_radar_db() -> sqlite3.Connection:
    DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(str(DB_PATH), timeout=10)
    con.row_factory = sqlite3.Row
    con.execute("PRAGMA temp_store=MEMORY")
    con.execute("PRAGMA journal_mode=DELETE")
    con.execute("PRAGMA busy_timeout=5000")
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS news_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            canon_url TEXT UNIQUE NOT NULL,
            title_hash TEXT NOT NULL,
            raw_title TEXT NOT NULL,
            zh_headline TEXT NOT NULL,
            primary_source_name TEXT NOT NULL,
            primary_source_url TEXT NOT NULL,
            discovery_source_name TEXT DEFAULT '',
            discovery_url TEXT DEFAULT '',
            origin_type TEXT DEFAULT '',
            key_person TEXT DEFAULT '',
            key_person_role TEXT DEFAULT '',
            quote_original TEXT DEFAULT '',
            quote_zh TEXT DEFAULT '',
            quote_url TEXT DEFAULT '',
            category TEXT DEFAULT '',
            value_score REAL DEFAULT 7.0,
            verdict TEXT DEFAULT '一手好料',
            attention_tier TEXT DEFAULT '',
            redline_prob REAL DEFAULT 1.0,
            prominence_score REAL DEFAULT 0.0,
            key_takeaway TEXT DEFAULT '',
            why_it_matters TEXT DEFAULT '',
            editorial_flag TEXT DEFAULT 'normal',
            published_at INTEGER DEFAULT 0,
            age_hours REAL DEFAULT 0.0,
            fetched_at INTEGER NOT NULL,
            llm_engine TEXT DEFAULT '',
            origin_screenshot_path TEXT DEFAULT '',
            secondary_evidence_path TEXT DEFAULT '',
            card_image_path TEXT DEFAULT '',
            brief_md_path TEXT DEFAULT ''
        )
        """
    )
    existing_cols = {r[1] for r in con.execute("PRAGMA table_info(news_items)").fetchall()}
    for col_name, col_def in [
        ("discovery_source_name", "TEXT DEFAULT ''"),
        ("discovery_url", "TEXT DEFAULT ''"),
        ("origin_type", "TEXT DEFAULT ''"),
        ("key_person", "TEXT DEFAULT ''"),
        ("key_person_role", "TEXT DEFAULT ''"),
        ("quote_original", "TEXT DEFAULT ''"),
        ("quote_zh", "TEXT DEFAULT ''"),
        ("quote_url", "TEXT DEFAULT ''"),
        ("attention_tier", "TEXT DEFAULT ''"),
        ("redline_prob", "REAL DEFAULT 1.0"),
        ("prominence_score", "REAL DEFAULT 0.0"),
        ("age_hours", "REAL DEFAULT 0.0"),
        ("origin_screenshot_path", "TEXT DEFAULT ''"),
        ("secondary_evidence_path", "TEXT DEFAULT ''"),
        ("used_in_video", "TEXT DEFAULT ''"),
        ("broadcasted_at", "INTEGER DEFAULT 0"),
        ("broadcast_episode_id", "TEXT DEFAULT ''"),
        ("title", "TEXT DEFAULT ''"),
        ("zh_title", "TEXT DEFAULT ''"),
        ("source", "TEXT DEFAULT ''"),
        ("url", "TEXT DEFAULT ''"),
        ("score", "REAL DEFAULT 0.0"),
        ("content", "TEXT DEFAULT ''"),
    ]:
        if col_name not in existing_cols:
            con.execute(f"ALTER TABLE news_items ADD COLUMN {col_name} {col_def}")

    con.execute(
        """
        CREATE TABLE IF NOT EXISTS broadcast_episodes (
            episode_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            aired_at INTEGER NOT NULL,
            story_count INTEGER DEFAULT 0,
            story_ids_json TEXT DEFAULT '[]',
            video_path TEXT DEFAULT '',
            cover_path TEXT DEFAULT ''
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
    con.execute("CREATE INDEX IF NOT EXISTS idx_news_fetched ON news_items(fetched_at DESC)")
    con.execute("CREATE INDEX IF NOT EXISTS idx_news_title_hash ON news_items(title_hash)")
    con.commit()
    return con


def mark_candidate_seen(canon_url: str, title_hash: str, raw_title: str, reason: str) -> None:
    if not canon_url:
        return
    con = open_radar_db()
    try:
        con.execute(
            "INSERT OR REPLACE INTO seen_candidates (canon_url, title_hash, raw_title, reason, seen_at) VALUES (?, ?, ?, ?, ?)",
            (canon_url, title_hash, raw_title[:180], reason[:96], int(time.time())),
        )
        con.commit()
    finally:
        con.close()


def _batch_redline_audit(
    items: list[dict[str, Any]],
    redline_instructions: str,
    cache: dict[str, dict[str, Any]],
) -> tuple[dict[str, float], str, int]:
    """用 Gemini Decision 2 批量评估未缓存条目的红线通过概率 (0.0~1.0)。"""
    to_eval = [it for it in items if "redline_prob" not in (cache.get(it["canon_url"]) or {})]
    probs: dict[str, float] = {
        it["canon_url"]: float(cache[it["canon_url"]]["redline_prob"])
        for it in items
        if "redline_prob" in (cache.get(it["canon_url"]) or {})
    }
    if not to_eval:
        return (probs, "gemini-decision-2(cached)", 0)

    chunk_size = 20
    chunks = [to_eval[i : i + chunk_size] for i in range(0, len(to_eval), chunk_size)]
    total_tokens = 0
    engine_tag = "gemini-decision-2"
    now = int(time.time())

    def eval_chunk(chunk: list[dict[str, Any]]) -> tuple[dict[str, float], int, str]:
        lines = []
        qs: dict[str, dict[str, Any]] = {}
        for idx, it in enumerate(chunk):
            snip = re.sub(r"\s+", " ", str(it.get("snippet") or ""))[:210]
            lines.append(
                f"[C{idx}] Source={it.get('source_name')} | Age={it.get('age_hours')}h | "
                f"Title={it.get('title')} | URL={it.get('url')} | Excerpt={snip}"
            )
            qs[f"c{idx}_pass"] = {
                "type": "noul",
                "instructions": f"For item [C{idx}]: {redline_instructions}",
            }
        answers, usage, err = call_gemini_decision("\n".join(lines), qs, timeout=22)
        if err or not answers:
            # 无 Key 或瞬时网络抖动时的规则兜底（小玩具 GitHub 新库低星从严）
            fb: dict[str, float] = {}
            for it in chunk:
                is_tiny_gh = it.get("source_kind") == "github_newborn" and int(it.get("community_score") or 0) < 120
                fb[it["canon_url"]] = 0.35 if is_tiny_gh else 0.78
            return (fb, 0, f"rule-fallback({err[:36]})")
        res_map: dict[str, float] = {}
        for idx, it in enumerate(chunk):
            ans = answers.get(f"c{idx}_pass") or {}
            res_map[it["canon_url"]] = round(float(ans.get("noul") if ans.get("noul") is not None else 0.65), 4)
        return (res_map, int(usage.get("total_input_tokens") or 0), "gemini-decision-2")

    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
        for chunk, (chunk_probs, toks, eng) in zip(chunks, ex.map(eval_chunk, chunks)):
            total_tokens += toks
            if eng != "gemini-decision-2":
                engine_tag = eng
            for it in chunk:
                cu = it["canon_url"]
                p = chunk_probs.get(cu, 0.65)
                probs[cu] = p
                entry = dict(cache.get(cu) or {})
                entry["redline_prob"] = p
                entry["ts"] = now
                cache[cu] = entry

    save_decision_cache(cache)
    return (probs, engine_tag, total_tokens)


def decision_redline_gate(
    crawl_pack: dict[str, Any],
    max_age_hours: str = "24",
) -> dict[str, Any]:
    """步骤 02（第一道机制）：24h 时效硬断头台 + 读取红线规则仓由 Gemini Decision 2 一票否决违规与玩具水帖。"""
    src_cfg = json.loads(SOURCES_PATH.read_text(encoding="utf-8"))
    red_cfg = json.loads(REDLINES_PATH.read_text(encoding="utf-8"))

    ai_kws = [k.strip().lower() for k in (src_cfg.get("ai_relevance_keywords") or []) if k.strip()]
    hard_blocks = [
        k.strip().lower()
        for k in (list(src_cfg.get("noise_keywords") or []) + list(red_cfg.get("hard_block_keywords") or []))
        if k.strip()
    ]
    pass_threshold = float(red_cfg.get("pass_probability_threshold") or 0.52)
    redline_instructions = str(red_cfg.get("redline_instructions") or "").strip()

    try:
        max_h = max(1.0, min(72.0, float(str(max_age_hours or "24").strip())))
    except Exception:
        max_h = 24.0
    max_age_secs = int(max_h * 3600)
    now = int(time.time())

    candidates = list(crawl_pack.get("candidates") or [])
    if not candidates:
        pool_file = Path(str(crawl_pack.get("pool_path") or (ROOT_DIR / "data" / "pool_cache.json")))
        if pool_file.is_file():
            try:
                candidates = list((json.loads(pool_file.read_text(encoding="utf-8")) or {}).get("candidates") or [])
            except Exception:
                candidates = []

    con = open_radar_db()
    try:
        seen_urls = {r[0] for r in con.execute("SELECT canon_url FROM news_items").fetchall() if r[0]}
        seen_urls |= {r[0] for r in con.execute("SELECT primary_source_url FROM news_items").fetchall() if r[0]}
        seen_urls |= {r[0] for r in con.execute("SELECT discovery_url FROM news_items").fetchall() if r[0]}
        seen_urls |= {r[0] for r in con.execute("SELECT canon_url FROM seen_candidates").fetchall() if r[0]}
        seen_urls = {canonicalize_url(u) for u in seen_urls if u}

        seen_hashes = {r[0] for r in con.execute("SELECT title_hash FROM news_items").fetchall() if r[0]}
        seen_hashes |= {r[0] for r in con.execute("SELECT title_hash FROM seen_candidates").fetchall() if r[0]}

        existing_rows = con.execute("SELECT raw_title, primary_source_url FROM news_items ORDER BY id DESC LIMIT 120").fetchall()
        existing_token_sets = [entity_tokens(r[0], r[1]) for r in existing_rows]
        existing_count = int(con.execute("SELECT COUNT(*) FROM news_items").fetchone()[0])
    finally:
        con.close()

    expired_killed = 0
    dedup_skipped = 0
    hard_keyword_killed = 0
    pre_survivors: list[dict[str, Any]] = []
    batch_urls: set[str] = set()

    for c in candidates:
        title = str(c.get("title") or "").strip()
        url = str(c.get("url") or "").strip()
        if not title or not url:
            continue

        pub_epoch = int(c.get("published_at") or 0)
        age_secs = now - pub_epoch
        if pub_epoch <= 0 or age_secs > max_age_secs or age_secs < -3600:
            expired_killed += 1
            continue

        cu = canonicalize_url(url)
        emb_cu = canonicalize_url(str(c.get("embedded_origin_url") or ""))
        th = title_fingerprint(title)
        if cu in seen_urls or (emb_cu and emb_cu in seen_urls) or th in seen_hashes or cu in batch_urls:
            dedup_skipped += 1
            continue

        cand_toks = entity_tokens(title, emb_cu or cu)
        if len(cand_toks) >= 3 and any(
            any(t.startswith(("arxiv:", "gh:")) for t in (cand_toks & prev))
            or (len(cand_toks & prev) / max(1, len(cand_toks | prev)) >= 0.58)
            for prev in existing_token_sets
            if prev
        ):
            dedup_skipped += 1
            continue

        batch_urls.add(cu)
        blob = f"{title} {c.get('snippet') or ''} {c.get('vip_quote') or ''}".lower()
        if any(bk in blob for bk in hard_blocks):
            hard_keyword_killed += 1
            mark_candidate_seen(cu, th, title, "hard_redline_keyword")
            continue

        ai_hits = sum(1 for k in ai_kws if k in blob)
        if c.get("source_kind") == "hn_story" and ai_hits == 0:
            hard_keyword_killed += 1
            continue

        item = dict(c)
        item["canon_url"] = cu
        item["title_hash"] = th
        item["age_hours"] = round(max(0.05, age_secs / 3600.0), 2)
        item["published_str"] = dt.datetime.fromtimestamp(pub_epoch).strftime("%Y-%m-%d %H:%M")
        item["ai_keyword_hits"] = ai_hits
        pre_survivors.append(item)

    if not pre_survivors:
        SURVIVORS_PATH.parent.mkdir(parents=True, exist_ok=True)
        SURVIVORS_PATH.write_text(json.dumps({"survivors": []}, ensure_ascii=False), encoding="utf-8")
        return {
            "fresh_empty": True,
            "survivors_path": str(SURVIVORS_PATH),
            "existing_db_count": existing_count,
            "redline_headline": f"物理砍掉 {expired_killed} 条超 {int(max_h)}h 旧闻，当前无新增未审 24h 候选（0 Token 静默轮空）",
            "stats": {
                "total_in_pool": len(candidates),
                "expired_gt_24h_killed": expired_killed,
                "dedup_skipped": dedup_skipped,
                "decision2_redline_vetoed": 0,
                "redline_passed_count": 0,
            },
            "vetoed_samples": [],
        }

    # 调用 Gemini Decision 2 执行红线规则仓一票否决审查
    cache = load_decision_cache()
    probs, decision_engine, input_tokens = _batch_redline_audit(pre_survivors, redline_instructions, cache)

    survivors: list[dict[str, Any]] = []
    vetoed_samples: list[str] = []
    decision_veto_cnt = 0

    for it in pre_survivors:
        cu = it["canon_url"]
        prob = float(probs.get(cu, 0.65))
        it["redline_prob"] = prob
        if prob < pass_threshold:
            decision_veto_cnt += 1
            mark_candidate_seen(cu, it["title_hash"], it["title"], f"decision2_redline_veto({prob:.2f})")
            if len(vetoed_samples) < 8:
                vetoed_samples.append(f"[否决 {prob*100:.0f}% 通过率] {it.get('source_name')} · {it['title'][:64]}")
        else:
            survivors.append(it)

    SURVIVORS_PATH.parent.mkdir(parents=True, exist_ok=True)
    SURVIVORS_PATH.write_text(
        json.dumps({"updated_at": now, "survivors": survivors}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )

    return {
        "fresh_empty": len(survivors) == 0,
        "survivors_path": str(SURVIVORS_PATH),
        "decision_engine": decision_engine,
        "decision_input_tokens": input_tokens,
        "pass_threshold": pass_threshold,
        "existing_db_count": existing_count,
        "redline_headline": (
            f"砍掉 {expired_killed} 条超 {int(max_h)}h 旧闻 · Decision 2 红线一票否决 {decision_veto_cnt} 条水帖/小玩具 · 放行 {len(survivors)} 条合格真新闻进入关注度排榜"
        ),
        "stats": {
            "total_in_pool": len(candidates),
            "expired_gt_24h_killed": expired_killed,
            "dedup_skipped": dedup_skipped,
            "hard_keyword_killed": hard_keyword_killed,
            "decision2_redline_vetoed": decision_veto_cnt,
            "redline_passed_count": len(survivors),
        },
        "vetoed_samples": vetoed_samples,
    }
