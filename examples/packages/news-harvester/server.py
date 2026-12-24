"""AI Frontier 24h News & Evidence-Pack Harvester Cartridge (relay.package/1).

4-stage observable pipeline:
1. fetch_sources       - Layered L1/L2/L3 multi-adapter ingestion (HN API, HF Daily Papers, GitHub Trending, RSS/Atom)
                         with per-source ETag/Last-Modified and exponential failure backoff.
2. cluster_and_trace   - Canonical URL dedup, 72h entity clustering, primary-source tracing & Top-K ranking.
3. harvest_evidence    - Deep evidence pack for Top-K clusters: clean article text, attributed quotes ("who said what")
                         from primary page / GitHub Releases / Hacker News comments, high-res figures & headless screenshots.
4. synthesize_dossier  - Optional single batched LLM call for Chinese headlines, takeaways, quote translations & image captions
                         (gracefully degrades offline when CF_LLM_API_KEY is empty).
"""

from __future__ import annotations

import concurrent.futures
import datetime as dt
import email.utils
import json
import math
import os
import re
import time
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, TypedDict
from urllib.parse import urljoin

import requests
from bs4 import BeautifulSoup
from mcp.server.fastmcp import FastMCP

from db_schema import (
    get_source_state,
    open_news_db,
    sha256_text,
    update_source_failure,
    update_source_success,
    upsert_asset,
    upsert_quote,
)
from evidence_kit import (
    canonicalize_url,
    capture_webpage_screenshot,
    classify_origin,
    download_verified_figure,
    extract_article_bundle,
    extract_entity_tokens,
    fetch_page_html,
    harvest_github_evidence,
    harvest_hn_quotes,
    make_session,
    prune_old_evidence_files,
    token_similarity,
)

ROOT_DIR = Path(__file__).parent
SOURCES_FILE = ROOT_DIR / "sources.json"

mcp = FastMCP("CF-Relay News & Evidence Harvester", log_level="ERROR")


def load_sources_cfg() -> dict[str, Any]:
    return json.loads(SOURCES_FILE.read_text(encoding="utf-8"))


def _opt_env(name: str) -> str:
    val = (os.environ.get(name) or "").strip()
    return "" if val.lower() in ("", "none", "off", "null", "-") else val


def resolve_db_and_evidence_paths() -> tuple[Path, Path]:
    db_env = _opt_env("CF_NEWS_DB")
    ev_env = _opt_env("CF_EVIDENCE_DIR")
    db_path = Path(db_env) if db_env else (Path.cwd() / "news-data" / "news.db")
    ev_dir = Path(ev_env) if ev_env else (db_path.parent / "evidence")
    db_path.parent.mkdir(parents=True, exist_ok=True)
    ev_dir.mkdir(parents=True, exist_ok=True)
    return (db_path, ev_dir)


def _parse_time_to_epoch(raw: str) -> int:
    s = (raw or "").strip()
    if not s:
        return int(time.time())
    try:
        parsed = email.utils.parsedate_to_datetime(s)
        if parsed.tzinfo is None:
            parsed = parsed.replace(tzinfo=dt.timezone.utc)
        return int(parsed.timestamp())
    except Exception:
        pass
    try:
        iso = s.replace("Z", "+00:00")
        parsed = dt.datetime.fromisoformat(iso)
        if parsed.tzinfo is None:
            parsed = parsed.replace(tzinfo=dt.timezone.utc)
        return int(parsed.timestamp())
    except Exception:
        return int(time.time())


def _is_relevant(title: str, summary: str, cfg: dict[str, Any], focus_list: list[str], require_ai: bool) -> bool:
    hay = f"{title} {summary}".lower()
    for bad in cfg.get("noise_keywords") or []:
        if bad.lower() in hay:
            return False
    if not require_ai:
        return True
    kws = [k.lower() for k in (cfg.get("ai_relevance_keywords") or [])] + [k.lower() for k in focus_list]
    return any(k and k in hay for k in kws)


def _fetch_rss_adapter(
    session: requests.Session,
    src: dict[str, Any],
    state: dict[str, Any],
) -> tuple[list[dict[str, Any]], str, str]:
    headers: dict[str, str] = {}
    if state.get("etag"):
        headers["If-None-Match"] = state["etag"]
    if state.get("last_modified"):
        headers["If-Modified-Since"] = state["last_modified"]
    resp = session.get(src["url"], headers=headers, timeout=12)
    if resp.status_code == 304:
        return ([], state.get("etag", ""), state.get("last_modified", ""))
    resp.raise_for_status()
    root = ET.fromstring(resp.content)
    ns = {"atom": "http://www.w3.org/2005/Atom"}
    items: list[dict[str, Any]] = []
    limit = int(src.get("max_items") or 12)

    # RSS 2.0
    for node in root.findall(".//item")[: limit * 2]:
        title = (node.findtext("title") or "").strip()
        link = (node.findtext("link") or "").strip()
        desc_raw = (node.findtext("description") or "").strip()
        desc = BeautifulSoup(desc_raw, "html.parser").get_text(" ", strip=True)[:500]
        pub = _parse_time_to_epoch(node.findtext("pubDate") or "")
        if title and link:
            items.append({
                "title": title,
                "url": link,
                "summary": desc,
                "published_at": pub,
                "community_score": 0.0,
                "hn_id": "",
                "metrics": {},
            })

    # Atom 1.0
    if not items:
        for entry in root.findall(".//atom:entry", ns)[: limit * 2]:
            title = (entry.findtext("atom:title", default="", namespaces=ns) or "").strip()
            link = ""
            for lk in entry.findall("atom:link", ns):
                href = (lk.attrib.get("href") or "").strip()
                rel = lk.attrib.get("rel", "alternate")
                if href and rel in ("alternate", ""):
                    link = href
                    break
            summary_raw = (
                entry.findtext("atom:summary", default="", namespaces=ns)
                or entry.findtext("atom:content", default="", namespaces=ns)
                or ""
            )
            summary = BeautifulSoup(summary_raw, "html.parser").get_text(" ", strip=True)[:500]
            pub = _parse_time_to_epoch(
                entry.findtext("atom:published", default="", namespaces=ns)
                or entry.findtext("atom:updated", default="", namespaces=ns)
                or ""
            )
            if title and link:
                items.append({
                    "title": title,
                    "url": link,
                    "summary": summary,
                    "published_at": pub,
                    "community_score": 0.0,
                    "hn_id": "",
                    "metrics": {},
                })

    return (
        items[:limit],
        resp.headers.get("ETag", ""),
        resp.headers.get("Last-Modified", ""),
    )


def _fetch_hn_adapter(session: requests.Session, src: dict[str, Any]) -> list[dict[str, Any]]:
    base = src["url"].rstrip("/")
    ids = session.get(f"{base}/topstories.json", timeout=8).json()
    limit = int(src.get("max_items") or 30)
    min_score = int(src.get("min_score") or 30)
    cand_ids = (ids or [])[: min(len(ids or []), limit * 2)]

    def fetch_one(sid: int) -> dict[str, Any] | None:
        s = make_session()
        try:
            it = s.get(f"{base}/item/{sid}.json", timeout=6).json()
            if not it or it.get("type") != "story" or it.get("dead") or it.get("deleted"):
                return None
            score = int(it.get("score") or 0)
            if score < min_score:
                return None
            title = (it.get("title") or "").strip()
            url = (it.get("url") or f"https://news.ycombinator.com/item?id={sid}").strip()
            descendants = int(it.get("descendants") or 0)
            return {
                "title": title,
                "url": url,
                "summary": f"Hacker News 热度 {score} 分 · {descendants} 条一线评论（提交者：{it.get('by', '')}）",
                "published_at": int(it.get("time") or time.time()),
                "community_score": float(score) + float(descendants) * 0.6,
                "hn_id": str(sid),
                "metrics": {"hn_score": score, "hn_comments": descendants, "hn_by": it.get("by", "")},
            }
        except Exception:
            return None

    out: list[dict[str, Any]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        for res in pool.map(fetch_one, cand_ids):
            if res is not None:
                out.append(res)
                if len(out) >= limit:
                    break
    return out


def _fetch_hf_papers_adapter(session: requests.Session, src: dict[str, Any]) -> list[dict[str, Any]]:
    resp = session.get(src["url"], timeout=12)
    resp.raise_for_status()
    rows = resp.json()
    limit = int(src.get("max_items") or 12)
    out: list[dict[str, Any]] = []
    for row in (rows or [])[:limit]:
        paper = row.get("paper") or {}
        pid = (paper.get("id") or "").strip()
        title = (paper.get("title") or row.get("title") or "").strip()
        summary = (paper.get("summary") or row.get("summary") or "").strip()
        upvotes = int(paper.get("upvotes") or 0)
        authors = [a.get("name", "") for a in (paper.get("authors") or [])[:4] if a.get("name")]
        if not pid or not title:
            continue
        url = f"https://huggingface.co/papers/{pid}"
        out.append({
            "title": title,
            "url": url,
            "summary": (" ".join(summary.split()))[:500],
            "published_at": _parse_time_to_epoch(row.get("publishedAt") or paper.get("publishedAt") or ""),
            "community_score": float(upvotes) * 4.0 + 30.0,
            "hn_id": "",
            "metrics": {"hf_upvotes": upvotes, "authors": authors, "arxiv_id": pid},
        })
    return out


def _fetch_github_trending_adapter(session: requests.Session, src: dict[str, Any]) -> list[dict[str, Any]]:
    resp = session.get(src["url"], timeout=12)
    resp.raise_for_status()
    soup = BeautifulSoup(resp.text, "html.parser")
    limit = int(src.get("max_items") or 15)
    out: list[dict[str, Any]] = []
    for art in soup.select("article.Box-row")[:limit]:
        a = art.select_one("h2 a")
        if not a or not a.get("href"):
            continue
        repo_path = a["href"].strip().strip("/")
        repo_url = f"https://github.com/{repo_path}"
        desc_el = art.select_one("p")
        desc = desc_el.get_text(" ", strip=True) if desc_el else ""
        stars_today_txt = ""
        for sp in art.select("span"):
            t = sp.get_text(" ", strip=True)
            if "stars today" in t.lower():
                stars_today_txt = t
                break
        m = re.search(r"([\d,]+)", stars_today_txt)
        stars_today = int(m.group(1).replace(",", "")) if m else 50
        out.append({
            "title": f"{repo_path}: {desc[:110]}" if desc else repo_path,
            "url": repo_url,
            "summary": f"GitHub 今日飙升 +{stars_today} stars · {desc}"[:500],
            "published_at": int(time.time()),
            "community_score": float(stars_today) * 0.8 + 25.0,
            "hn_id": "",
            "metrics": {"stars_today": stars_today, "repo": repo_path},
        })
    return out


# ==================== MCP Tool TypedDict Contracts ====================

class FetchReport(TypedDict):
    fetched_at: int
    db_path: str
    evidence_dir: str
    sources_checked: int
    sources_skipped_cooldown: int
    sources_failed: int
    new_items: int
    new_item_ids: list[int]
    source_errors: list[str]


class ClusterReport(TypedDict):
    sources_checked: int
    new_items: int
    clusters_updated: int
    selected_cluster_ids: list[str]
    updated_cluster_ids: list[str]
    top_headlines: list[str]


class EvidenceReport(TypedDict):
    sources_checked: int
    new_items: int
    clusters_updated: int
    dossiers_harvested: int
    quotes_saved: int
    assets_saved: int
    screenshot_engine: str
    harvested_cluster_ids: list[str]
    updated_cluster_ids: list[str]


class DossierReport(TypedDict):
    summary: str
    sources_checked: int
    new_items: int
    clusters_updated: int
    dossiers_harvested: int
    quotes_saved: int
    assets_saved: int
    enriched_count: int
    total_items: int
    db_path: str
    cover_image: str
    shot_2: str
    shot_3: str
    round_brief_md: str
    round_highlights_json: str


# ==================== Step 1: fetch_sources ====================

@mcp.tool()
def fetch_sources(focus_keywords: str) -> FetchReport:
    """Fetch layered L1/L2/L3 sources concurrently (zero DB lock during network I/O) and ingest into news.db."""
    cfg = load_sources_cfg()
    db_path, ev_dir = resolve_db_and_evidence_paths()
    focus_list = [k.strip() for k in (focus_keywords or "").split(",") if k.strip()]
    now_ts = int(time.time())
    max_age_secs = 14 * 86400

    # 1. Read source states quickly and release DB before network I/O
    conn = open_news_db(db_path)
    due_jobs: list[tuple[dict[str, Any], dict[str, Any]]] = []
    sources_skipped = 0
    try:
        for src in cfg.get("sources") or []:
            if src.get("enabled") is False:
                sources_skipped += 1
                continue
            sid = str(src["id"])
            state = get_source_state(conn, sid)
            if int(state.get("cooldown_until") or 0) > now_ts:
                sources_skipped += 1
                continue
            interval_secs = int(src.get("interval_mins") or 60) * 60
            last_ok = int(state.get("last_success_at") or 0)
            if last_ok > 0 and (now_ts - last_ok) < interval_secs and os.environ.get("CF_FORCE_FETCH") != "1":
                sources_skipped += 1
                continue
            due_jobs.append((src, state))
    finally:
        conn.close()

    # 2. Fetch all due sources concurrently without holding any SQLite lock
    def run_source(job: tuple[dict[str, Any], dict[str, Any]]) -> dict[str, Any]:
        src, state = job
        sid = str(src["id"])
        sname = str(src.get("name") or sid)
        adapter = src.get("adapter", "rss")
        session = make_session()
        try:
            etag, last_mod = "", ""
            if adapter == "rss":
                raw_items, etag, last_mod = _fetch_rss_adapter(session, src, state)
            elif adapter == "hn_api":
                raw_items = _fetch_hn_adapter(session, src)
            elif adapter == "hf_papers":
                raw_items = _fetch_hf_papers_adapter(session, src)
            elif adapter == "github_trending":
                raw_items = _fetch_github_trending_adapter(session, src)
            else:
                raw_items = []
            return {
                "ok": True,
                "src": src,
                "sid": sid,
                "sname": sname,
                "items": raw_items,
                "etag": etag,
                "last_mod": last_mod,
            }
        except Exception as exc:
            return {"ok": False, "src": src, "sid": sid, "sname": sname, "error": str(exc)}

    results: list[dict[str, Any]] = []
    if due_jobs:
        with concurrent.futures.ThreadPoolExecutor(max_workers=min(6, len(due_jobs))) as pool:
            results = list(pool.map(run_source, due_jobs))

    # 3. Single short SQLite write transaction (< 10ms)
    sources_checked = len(due_jobs)
    sources_failed = 0
    new_item_ids: list[int] = []
    source_errors: list[str] = []
    conn = open_news_db(db_path)
    try:
        for res in results:
            src = res["src"]
            sid = res["sid"]
            sname = res["sname"]
            if not res["ok"]:
                sources_failed += 1
                source_errors.append(f"{sname}: {res['error']}"[:220])
                update_source_failure(conn, sid, sname, res["error"], now_ts=now_ts)
                continue
            inserted_here = 0
            for it in res["items"]:
                title = (it.get("title") or "").strip()
                raw_url = (it.get("url") or "").strip()
                summary = (it.get("summary") or "").strip()
                pub = int(it.get("published_at") or now_ts)
                if not title or not raw_url:
                    continue
                if now_ts - pub > max_age_secs:
                    continue
                if not _is_relevant(title, summary, cfg, focus_list, bool(src.get("require_ai_match", False))):
                    continue
                canon = canonicalize_url(raw_url)
                uhash = sha256_text(canon)
                otype, _, _ = classify_origin(canon)
                cur = conn.execute(
                    """
                    INSERT OR IGNORE INTO news_items
                        (url_hash, url, canonical_url, title, source, category, summary,
                         published_at, fetched_at, score, raw_metrics_json, source_tier,
                         primary_source_url, primary_source_type, hn_id)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    """,
                    (
                        uhash,
                        raw_url,
                        canon,
                        title[:300],
                        sname,
                        str(src.get("category") or "ai"),
                        summary[:800],
                        pub,
                        now_ts,
                        float(src.get("weight") or 1.5) * 10.0 + min(float(it.get("community_score") or 0.0) * 0.15, 60.0),
                        json.dumps(it.get("metrics") or {}, ensure_ascii=False),
                        int(src.get("tier") or 2),
                        canon,
                        otype,
                        str(it.get("hn_id") or ""),
                    ),
                )
                if cur.rowcount > 0:
                    inserted_here += 1
                    if cur.lastrowid:
                        new_item_ids.append(int(cur.lastrowid))
            conn.commit()
            update_source_success(
                conn, sid, sname, etag=res["etag"], last_modified=res["last_mod"],
                fetched_count=inserted_here, now_ts=now_ts,
            )
    finally:
        conn.close()

    return {
        "fetched_at": now_ts,
        "db_path": str(db_path),
        "evidence_dir": str(ev_dir),
        "sources_checked": sources_checked,
        "sources_skipped_cooldown": sources_skipped,
        "sources_failed": sources_failed,
        "new_items": len(new_item_ids),
        "new_item_ids": new_item_ids[:200],
        "source_errors": source_errors[:10],
    }


# ==================== Step 2: cluster_and_trace ====================

@mcp.tool()
def cluster_and_trace(
    focus_keywords: str,
    deep_top_k: str,
    fetch_report: dict[str, Any],
) -> ClusterReport:
    """Cluster items within 72h, upgrade primary origin URL, rank heat, and pick Top K for deep evidence."""
    db_path, _ = resolve_db_and_evidence_paths()
    conn = open_news_db(db_path)
    now_ts = int(time.time())
    top_k = max(1, min(int(str(deep_top_k or "5").strip() or "5"), 12))
    focus_list = [k.strip().lower() for k in (focus_keywords or "").split(",") if k.strip()]

    clusters_updated: set[str] = set()
    try:
        # Load recent 72h clusters for similarity matching
        recent_rows = conn.execute(
            """
            SELECT cluster_id, headline, primary_source_url, primary_source_type,
                   mention_count, community_score, sources_json, entity_tokens_json, hn_id
            FROM story_clusters
            WHERE last_seen_at >= ?
            """,
            (now_ts - 72 * 3600,),
        ).fetchall()
        clusters: list[dict[str, Any]] = []
        for r in recent_rows:
            d = dict(r)
            d["tokens"] = json.loads(d.get("entity_tokens_json") or "[]")
            d["sources"] = json.loads(d.get("sources_json") or "[]")
            clusters.append(d)

        # Assign all unclustered items
        unclustered = conn.execute(
            """
            SELECT * FROM news_items
            WHERE cluster_id IS NULL OR cluster_id = ''
            ORDER BY fetched_at DESC LIMIT 250
            """
        ).fetchall()

        for row in unclustered:
            it = dict(row)
            canon = it.get("canonical_url") or canonicalize_url(it["url"])
            toks = extract_entity_tokens(it["title"], canon)
            otype, orank, _ = classify_origin(canon)
            metrics = json.loads(it.get("raw_metrics_json") or "{}")
            comm_score = float(metrics.get("hn_score") or 0) + float(metrics.get("hf_upvotes") or 0) * 3.0 + float(metrics.get("stars_today") or 0) * 0.5
            kw_bonus = sum(6.0 for kw in focus_list if kw and kw in f"{it['title']} {it['summary']}".lower())

            matched = None
            best_sim = 0.0
            for cl in clusters:
                if canonicalize_url(cl["primary_source_url"]) == canon:
                    matched = cl
                    best_sim = 1.0
                    break
                sim = token_similarity(toks, cl["tokens"])
                if sim >= 0.42 and sim > best_sim:
                    best_sim = sim
                    matched = cl

            if matched is not None:
                cid = matched["cluster_id"]
                sources = list(dict.fromkeys(matched["sources"] + [it["source"]]))
                mention_count = len(sources)
                _, prev_rank, _ = classify_origin(matched["primary_source_url"])
                new_primary = matched["primary_source_url"]
                new_type = matched["primary_source_type"]
                if orank > prev_rank:
                    new_primary = canon
                    new_type = otype
                new_hn_id = matched["hn_id"] or it.get("hn_id") or ""
                new_comm = max(float(matched["community_score"] or 0.0), comm_score)
                merged_toks = sorted(set(matched["tokens"]) | set(toks))[:32]
                heat = min(100.0, 20.0 + mention_count * 16.0 + math.log1p(max(new_comm, 0.0)) * 9.0 + kw_bonus)
                conn.execute(
                    """
                    UPDATE story_clusters
                    SET primary_source_url = ?, primary_source_type = ?, mention_count = ?,
                        community_score = ?, heat_score = ?, sources_json = ?,
                        entity_tokens_json = ?, hn_id = ?, last_seen_at = ?
                    WHERE cluster_id = ?
                    """,
                    (
                        new_primary, new_type, mention_count, new_comm, round(heat, 2),
                        json.dumps(sources, ensure_ascii=False),
                        json.dumps(merged_toks, ensure_ascii=False),
                        new_hn_id, now_ts, cid,
                    ),
                )
                matched["primary_source_url"] = new_primary
                matched["primary_source_type"] = new_type
                matched["mention_count"] = mention_count
                matched["community_score"] = new_comm
                matched["sources"] = sources
                matched["tokens"] = merged_toks
                matched["hn_id"] = new_hn_id
            else:
                cid = "cl-" + sha256_text(f"{canon}|{it['title'][:60]}")[:12]
                sources = [it["source"]]
                tier_bonus = 24.0 if int(it.get("source_tier") or 2) == 1 else (16.0 if int(it.get("source_tier") or 2) == 2 else 10.0)
                heat = min(100.0, tier_bonus + math.log1p(max(comm_score, 0.0)) * 9.0 + kw_bonus)
                conn.execute(
                    """
                    INSERT OR REPLACE INTO story_clusters
                        (cluster_id, headline, summary, primary_source_url, primary_source_type,
                         primary_source_name, category, mention_count, community_score, heat_score,
                         sources_json, entity_tokens_json, hn_id, first_seen_at, last_seen_at)
                    VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?)
                    """,
                    (
                        cid, it["title"], it["summary"], canon, otype, it["source"],
                        it.get("category") or "ai", comm_score, round(heat, 2),
                        json.dumps(sources, ensure_ascii=False),
                        json.dumps(toks, ensure_ascii=False),
                        it.get("hn_id") or "", int(it.get("published_at") or now_ts), now_ts,
                    ),
                )
                clusters.append({
                    "cluster_id": cid,
                    "headline": it["title"],
                    "primary_source_url": canon,
                    "primary_source_type": otype,
                    "mention_count": 1,
                    "community_score": comm_score,
                    "sources": sources,
                    "tokens": toks,
                    "hn_id": it.get("hn_id") or "",
                })

            conn.execute(
                "UPDATE news_items SET cluster_id = ?, score = ? WHERE id = ?",
                (cid, round(float(it.get("score") or 0.0) + kw_bonus, 2), it["id"]),
            )
            clusters_updated.add(cid)

        conn.commit()

        # Pick Top-K pending/pinned clusters for deep evidence harvesting
        # Priority: pinned items first, then highest heat_score among pending clusters from last 48h
        candidates = conn.execute(
            """
            SELECT c.cluster_id, c.headline, c.heat_score
            FROM story_clusters c
            LEFT JOIN news_items n ON n.cluster_id = c.cluster_id
            WHERE c.evidence_status = 'pending' AND c.last_seen_at >= ?
              AND c.editorial_flag != 'ignored'
            GROUP BY c.cluster_id
            ORDER BY MAX(CASE WHEN n.editorial_flag = 'pinned' OR c.editorial_flag = 'pinned' THEN 1 ELSE 0 END) DESC,
                     c.heat_score DESC, c.last_seen_at DESC
            LIMIT ?
            """,
            (now_ts - 48 * 3600, top_k),
        ).fetchall()
        selected_ids = [r["cluster_id"] for r in candidates]
        top_headlines = [r["headline"][:90] for r in candidates]
    finally:
        conn.close()

    return {
        "sources_checked": int(fetch_report.get("sources_checked") or 0),
        "new_items": int(fetch_report.get("new_items") or 0),
        "clusters_updated": len(clusters_updated),
        "selected_cluster_ids": selected_ids,
        "updated_cluster_ids": sorted(clusters_updated)[:30],
        "top_headlines": top_headlines,
    }


# ==================== Step 3: harvest_evidence ====================

@mcp.tool()
def harvest_evidence(
    capture_screenshots: str,
    cluster_report: dict[str, Any],
) -> EvidenceReport:
    """Deep-harvest primary origin text, attributed quotes, high-res figures, and webpage screenshots."""
    db_path, ev_dir = resolve_db_and_evidence_paths()
    session = make_session()
    gh_token = _opt_env("CF_GITHUB_TOKEN")
    want_shots = str(capture_screenshots or "auto").strip().lower() != "off"

    cluster_ids = [str(x) for x in (cluster_report.get("selected_cluster_ids") or [])][:12]
    dossiers_harvested = 0
    quotes_saved = 0
    assets_saved = 0
    shot_engine = "off" if not want_shots else "none"
    harvested_ids: list[str] = []

    # 1. Read target clusters quickly and close DB before slow HTTP/browser I/O
    conn = open_news_db(db_path)
    targets: list[dict[str, Any]] = []
    try:
        for cid in cluster_ids:
            row = conn.execute("SELECT * FROM story_clusters WHERE cluster_id = ?", (cid,)).fetchone()
            if row:
                targets.append(dict(row))
    finally:
        conn.close()

    # 2. Perform all slow network / GitHub / HN / Chrome screenshot I/O lock-free
    collected: list[dict[str, Any]] = []
    for cl in targets:
        cid = cl["cluster_id"]
        primary_url = cl["primary_source_url"]
        primary_type = cl["primary_source_type"]
        cluster_dir = ev_dir / cid
        fig_pool: list[dict[str, str]] = []
        quotes_pool: list[dict[str, Any]] = []
        assets_pool: list[dict[str, Any]] = []
        status_flag = "done"

        p_status, final_url, html_text = fetch_page_html(session, primary_url, timeout=10)
        clean_text = ""
        if p_status == "ok" and html_text:
            bundle = extract_article_bundle(final_url, html_text)
            clean_text = bundle["clean_text"]
            if bundle["traced_primary_url"]:
                primary_url = bundle["traced_primary_url"]
                primary_type = bundle["traced_primary_type"]
            quotes_pool.extend(bundle["quotes"])
            fig_pool.extend(bundle["fig_candidates"])
        elif p_status == "gated":
            status_flag = "partial_gated"

        if primary_type == "github_repo" or "github.com/" in primary_url:
            gh = harvest_github_evidence(session, primary_url, github_token=gh_token)
            quotes_pool.extend(gh.get("quotes") or [])
            fig_pool.extend(gh.get("fig_candidates") or [])

        resolved_hn, hn_quotes = harvest_hn_quotes(
            session, hn_id=cl.get("hn_id") or "", story_url=primary_url, max_quotes=4
        )
        quotes_pool.extend(hn_quotes)

        figs_here = 0
        for idx, fc in enumerate(fig_pool):
            if figs_here >= 2:
                break
            dl = download_verified_figure(session, fc["url"], cluster_dir, f"fig{idx + 1}")
            if dl:
                rel = dl["path"].relative_to(ev_dir).as_posix()
                assets_pool.append({
                    "hash": dl["hash"],
                    "kind": fc["kind"],
                    "rel": rel,
                    "width": dl["width"],
                    "height": dl["height"],
                    "caption": fc["caption"],
                    "url": fc["url"],
                })
                figs_here += 1

        if want_shots and p_status != "gated":
            shot_png = cluster_dir / "page_shot.png"
            shot_res = capture_webpage_screenshot(primary_url, shot_png, timeout_secs=16)
            if shot_res.get("engine") not in (None, "none"):
                shot_engine = str(shot_res["engine"])
            if shot_res.get("status") == "ok":
                rel = shot_png.relative_to(ev_dir).as_posix()
                assets_pool.append({
                    "hash": str(shot_res["hash"]),
                    "kind": "screenshot",
                    "rel": rel,
                    "width": int(shot_res["width"]),
                    "height": int(shot_res["height"]),
                    "caption": f"一手出处实拍截图（{primary_type}）",
                    "url": primary_url,
                })

        collected.append({
            "cid": cid,
            "primary_url": primary_url,
            "primary_type": primary_type,
            "resolved_hn": resolved_hn or cl.get("hn_id") or "",
            "status_flag": status_flag,
            "clean_text": clean_text,
            "quotes": quotes_pool,
            "assets": assets_pool,
        })

    # 3. Single brief SQLite commit
    conn = open_news_db(db_path)
    try:
        for item in collected:
            cid = item["cid"]
            for q in item["quotes"]:
                if upsert_quote(
                    conn, cid, q["speaker"], q["role_or_channel"],
                    q["quote_text"], q["permalink"], q["score"],
                ):
                    quotes_saved += 1
            for a in item["assets"]:
                if upsert_asset(
                    conn, cid, a["hash"], a["kind"], a["rel"],
                    a["width"], a["height"], a["caption"], a["url"],
                ):
                    assets_saved += 1
            conn.execute(
                """
                UPDATE story_clusters
                SET primary_source_url = ?, primary_source_type = ?, hn_id = ?,
                    evidence_status = ?, last_seen_at = ?
                WHERE cluster_id = ?
                """,
                (
                    item["primary_url"],
                    item["primary_type"],
                    item["resolved_hn"],
                    item["status_flag"],
                    int(time.time()),
                    cid,
                ),
            )
            if item["clean_text"]:
                conn.execute(
                    """
                    UPDATE news_items
                    SET content = CASE WHEN length(content) < length(?) THEN ? ELSE content END,
                        primary_source_url = ?, primary_source_type = ?, fetch_status = ?
                    WHERE cluster_id = ?
                    """,
                    (
                        item["clean_text"],
                        item["clean_text"],
                        item["primary_url"],
                        item["primary_type"],
                        item["status_flag"],
                        cid,
                    ),
                )
            else:
                conn.execute(
                    "UPDATE news_items SET primary_source_url = ?, primary_source_type = ?, fetch_status = ? WHERE cluster_id = ?",
                    (item["primary_url"], item["primary_type"], item["status_flag"], cid),
                )
            dossiers_harvested += 1
            harvested_ids.append(cid)
        conn.commit()
        prune_old_evidence_files(conn, ev_dir, keep_days=30)
    finally:
        conn.close()

    return {
        "sources_checked": int(cluster_report.get("sources_checked") or 0),
        "new_items": int(cluster_report.get("new_items") or 0),
        "clusters_updated": int(cluster_report.get("clusters_updated") or 0),
        "dossiers_harvested": dossiers_harvested,
        "quotes_saved": quotes_saved,
        "assets_saved": assets_saved,
        "screenshot_engine": shot_engine,
        "harvested_cluster_ids": harvested_ids,
        "updated_cluster_ids": [str(x) for x in (cluster_report.get("updated_cluster_ids") or [])][:30],
    }


# ==================== Step 4: synthesize_dossier ====================

def _call_batch_llm_enrich(payload_clusters: list[dict[str, Any]]) -> list[dict[str, Any]]:
    base_url = _opt_env("CF_LLM_BASE_URL").rstrip("/")
    api_key = _opt_env("CF_LLM_API_KEY")
    model = _opt_env("CF_LLM_MODEL")
    if not base_url or not api_key or not model or not payload_clusters:
        return []

    sys_prompt = (
        "你是硬核 AI 与开源科技情报编辑。严格基于输入的一手事实与原话，输出 JSON 数组（不要 markdown 代码块），"
        "每个元素结构为："
        '{"cluster_id":"...","zh_headline":"18~34字中文精准标题","key_takeaway":"60~120字核心看点（发生了什么+为什么重要）",'
        '"tags":["标签1","标签2"],"quote_translations":[{"quote_id":1,"zh":"忠实中文译文"}]}。'
        "严禁编造发言人或原话中不存在的事实。"
    )
    body = {
        "model": model,
        "temperature": 0.2,
        "max_tokens": 2400,
        "messages": [
            {"role": "system", "content": sys_prompt},
            {"role": "user", "content": json.dumps(payload_clusters, ensure_ascii=False)},
        ],
    }
    resp = requests.post(
        f"{base_url}/chat/completions",
        headers={"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"},
        json=body,
        timeout=45,
    )
    resp.raise_for_status()
    raw_txt = resp.json()["choices"][0]["message"]["content"].strip()
    # Strip optional ```json fences
    raw_txt = re.sub(r"^```(?:json)?\s*|\s*```$", "", raw_txt, flags=re.I | re.S).strip()
    parsed = json.loads(raw_txt)
    if isinstance(parsed, dict) and isinstance(parsed.get("items"), list):
        return parsed["items"]
    return parsed if isinstance(parsed, list) else []


@mcp.tool()
def synthesize_dossier(
    llm_enrich: str,
    evidence_report: dict[str, Any],
) -> DossierReport:
    """Batch-enrich freshly harvested dossiers with Chinese headlines, takeaways, and quote translations."""
    db_path, ev_dir = resolve_db_and_evidence_paths()
    conn = open_news_db(db_path)
    want_llm = str(llm_enrich or "auto").strip().lower() != "off"
    harvested_ids = [str(x) for x in (evidence_report.get("harvested_cluster_ids") or [])]
    updated_ids = [str(x) for x in (evidence_report.get("updated_cluster_ids") or [])]
    enriched_count = 0
    highlights: list[dict[str, Any]] = []
    captured_images: list[str] = []
    seen_imgs: set[str] = set()

    try:
        if want_llm and harvested_ids:
            batch_input: list[dict[str, Any]] = []
            for cid in harvested_ids[:8]:
                cl = conn.execute("SELECT * FROM story_clusters WHERE cluster_id = ?", (cid,)).fetchone()
                if not cl or cl["enrich_status"] == "done":
                    continue
                qs = conn.execute(
                    "SELECT id, speaker, role_or_channel, quote_text FROM evidence_quotes WHERE cluster_id = ? ORDER BY score DESC LIMIT 4",
                    (cid,),
                ).fetchall()
                batch_input.append({
                    "cluster_id": cid,
                    "headline": cl["headline"],
                    "primary_source_url": cl["primary_source_url"],
                    "summary": (cl["summary"] or "")[:400],
                    "quotes": [
                        {"quote_id": q["id"], "speaker": q["speaker"], "channel": q["role_or_channel"], "text": q["quote_text"][:260]}
                        for q in qs
                    ],
                })
            if batch_input:
                try:
                    enriched_rows = _call_batch_llm_enrich(batch_input)
                    for item in enriched_rows:
                        cid = str(item.get("cluster_id") or "")
                        zh_h = str(item.get("zh_headline") or "").strip()[:160]
                        takeaway = str(item.get("key_takeaway") or "").strip()[:400]
                        tags = item.get("tags") if isinstance(item.get("tags"), list) else []
                        if not cid or not zh_h:
                            continue
                        conn.execute(
                            """
                            UPDATE story_clusters
                            SET zh_headline = ?, key_takeaway = ?, tags_json = ?, enrich_status = 'done'
                            WHERE cluster_id = ?
                            """,
                            (zh_h, takeaway, json.dumps(tags[:6], ensure_ascii=False), cid),
                        )
                        conn.execute(
                            """
                            UPDATE news_items
                            SET zh_title = ?, key_takeaway = ?, tags_json = ?, enrich_status = 'done'
                            WHERE cluster_id = ?
                            """,
                            (zh_h, takeaway, json.dumps(tags[:6], ensure_ascii=False), cid),
                        )
                        for qt in item.get("quote_translations") or []:
                            qid = qt.get("quote_id")
                            zht = str(qt.get("zh") or "").strip()[:500]
                            if qid and zht:
                                conn.execute(
                                    "UPDATE evidence_quotes SET zh_translation = ? WHERE id = ?",
                                    (zht, int(qid)),
                                )
                        enriched_count += 1
                    conn.commit()
                except Exception:
                    # Graceful offline/API-error degradation: keep raw facts & quotes intact
                    pass

        total_items = int(conn.execute("SELECT COUNT(*) FROM news_items").fetchone()[0])
        total_clusters = int(conn.execute("SELECT COUNT(*) FROM story_clusters").fetchone()[0])

        # 汇总本轮重点产出（优先本轮深扒证据包 + 本轮新入库热点，兜底近期高分热点）
        ordered_cids: list[str] = []
        for cid in harvested_ids + updated_ids:
            if cid and cid not in ordered_cids:
                ordered_cids.append(cid)
        if not ordered_cids:
            recent_rows = conn.execute(
                "SELECT cluster_id FROM story_clusters WHERE editorial_flag != 'ignored' ORDER BY last_seen_at DESC, heat_score DESC LIMIT 6"
            ).fetchall()
            ordered_cids = [str(r["cluster_id"]) for r in recent_rows]

        for cid in ordered_cids[:10]:
            cl = conn.execute("SELECT * FROM story_clusters WHERE cluster_id = ?", (cid,)).fetchone()
            if not cl:
                continue
            q_rows = conn.execute(
                "SELECT speaker, role_or_channel, quote_text, zh_translation, permalink FROM evidence_quotes WHERE cluster_id = ? ORDER BY score DESC LIMIT 3",
                (cid,),
            ).fetchall()
            a_rows = conn.execute(
                "SELECT asset_type, local_rel_path, caption, width, height FROM evidence_assets WHERE cluster_id = ? ORDER BY CASE asset_type WHEN 'screenshot' THEN 0 WHEN 'figure' THEN 1 ELSE 2 END, id ASC LIMIT 4",
                (cid,),
            ).fetchall()
            item_imgs: list[str] = []
            for a in a_rows:
                rel = str(a["local_rel_path"] or "").strip()
                if not rel:
                    continue
                abs_p = (ev_dir / rel).resolve()
                if abs_p.is_file():
                    s_path = str(abs_p)
                    item_imgs.append(s_path)
                    if s_path not in seen_imgs and len(captured_images) < 12:
                        seen_imgs.add(s_path)
                        captured_images.append(s_path)
            highlights.append({
                "cluster_id": cid,
                "headline": str(cl["zh_headline"] or cl["headline"] or ""),
                "raw_headline": str(cl["headline"] or ""),
                "source": str(cl["primary_source_name"] or ""),
                "origin_type": str(cl["primary_source_type"] or ""),
                "heat_score": round(float(cl["heat_score"] or 0), 1),
                "url": str(cl["primary_source_url"] or ""),
                "summary": str(cl["key_takeaway"] or cl["summary"] or "")[:280],
                "evidence_status": str(cl["evidence_status"] or ""),
                "is_new_this_round": cid in updated_ids,
                "is_harvested_this_round": cid in harvested_ids,
                "quotes": [
                    {
                        "speaker": str(q["speaker"] or ""),
                        "channel": str(q["role_or_channel"] or ""),
                        "text": str(q["zh_translation"] or q["quote_text"] or "")[:260],
                        "permalink": str(q["permalink"] or ""),
                    }
                    for q in q_rows
                ],
                "screenshots": item_imgs,
            })
    finally:
        conn.close()

    sc = int(evidence_report.get("sources_checked") or 0)
    ni = int(evidence_report.get("new_items") or 0)
    cu = int(evidence_report.get("clusters_updated") or 0)
    dh = int(evidence_report.get("dossiers_harvested") or 0)
    qs = int(evidence_report.get("quotes_saved") or 0)
    as_cnt = int(evidence_report.get("assets_saved") or 0)
    shot_eng = str(evidence_report.get("screenshot_engine") or "none")

    # 写出本轮可读 Markdown 情报简报，供运行台直接展示与下载
    now_ts = int(time.time())
    rounds_dir = ev_dir / "rounds"
    rounds_dir.mkdir(parents=True, exist_ok=True)
    brief_path = rounds_dir / f"round_{now_ts}.md"
    ts_str = dt.datetime.fromtimestamp(now_ts).strftime("%Y-%m-%d %H:%M:%S")
    md_lines = [
        f"# 本轮 AI 前沿情报与证据简报（{ts_str}）",
        "",
        f"- 扫描信源：**{sc}** 个 · 新入库：**{ni}** 条 · 归并事件簇：**{cu}** 个",
        f"- 深扒证据包：**{dh}** 份 · 抓取人物/社区原话：**{qs}** 条 · 保存实拍截图与原图：**{as_cnt}** 张（引擎：`{shot_eng}`）",
        f"- 全库累计：**{total_items}** 条新闻 / **{total_clusters}** 个事件簇",
        "",
    ]
    if highlights:
        md_lines.append("## 本轮重点情报与实拍证据")
        md_lines.append("")
        for idx, h in enumerate(highlights, 1):
            badge = "深扒证据包" if h["is_harvested_this_round"] else ("本轮新入库" if h["is_new_this_round"] else "热点追踪")
            title_line = f"### {idx}. {h['headline']}"
            md_lines.append(title_line)
            meta_parts = [f"热度 **{h['heat_score']}**", badge]
            if h["source"]:
                meta_parts.append(f"来源：{h['source']}")
            if h["screenshots"]:
                meta_parts.append(f"实拍/原图 {len(h['screenshots'])} 张")
            if h["url"]:
                meta_parts.append(f"[直达一手出处]({h['url']})")
            md_lines.append(" · ".join(meta_parts))
            if h["summary"]:
                md_lines.append("")
                md_lines.append(h["summary"])
            for q in h["quotes"][:2]:
                sp = f"{q['speaker']}（{q['channel']}）" if q["channel"] else q["speaker"]
                md_lines.append(f"> “{q['text']}” — **{sp}**")
            md_lines.append("")
    brief_path.write_text("\n".join(md_lines), encoding="utf-8")

    # 同步写出结构化 JSON 重点清单（标量文件路径满足平台标量投影契约，供运行台直接渲染富卡片与实拍图）
    highlights_path = rounds_dir / f"round_{now_ts}.json"
    highlights_path.write_text(
        json.dumps(
            {
                "schema": "relay.news-round-highlights/1",
                "generated_at": now_ts,
                "summary": "",
                "items": highlights,
                "captured_images": captured_images,
            },
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )

    # 清理 30 天前的历史简报，保护磁盘
    cutoff = now_ts - 30 * 86400
    for pattern in ("round_*.md", "round_*.json"):
        for old_f in rounds_dir.glob(pattern):
            try:
                if old_f.stat().st_mtime < cutoff:
                    old_f.unlink()
            except OSError:
                pass

    top_title = highlights[0]["headline"][:64] if highlights else ""
    summary = (
        f"扫描 {sc} 个信源，新入库 {ni} 条；深扒 {dh} 份证据包（原话 {qs} 条、截图/原图 {as_cnt} 张）"
        + (f"｜头号焦点：{top_title}" if top_title else "")
    )
    cover_image = captured_images[0] if len(captured_images) > 0 else ""
    shot_2 = captured_images[1] if len(captured_images) > 1 else ""
    shot_3 = captured_images[2] if len(captured_images) > 2 else ""
    return {
        "summary": summary,
        "sources_checked": sc,
        "new_items": ni,
        "clusters_updated": cu,
        "dossiers_harvested": dh,
        "quotes_saved": qs,
        "assets_saved": as_cnt,
        "enriched_count": enriched_count,
        "total_items": total_items,
        "db_path": str(db_path),
        "cover_image": cover_image,
        "shot_2": shot_2,
        "shot_3": shot_3,
        "round_brief_md": str(brief_path.resolve()),
        "round_highlights_json": str(highlights_path.resolve()),
    }


if __name__ == "__main__":
    mcp.run(transport="stdio")
