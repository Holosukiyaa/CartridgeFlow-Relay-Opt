"""Room 01 · 并发采集一手官方发布、AI 名人直发动态、HN 热榜、HF 今日论文与 GitHub 24h 新生库/正式发版。

铁律：
1. 绝不伪造发布时间：无法解析真实发布时间的条目一律记 `published_at = 0`（交由步骤 02 淘汰）。
2. 彻底封杀 GitHub 老仓库日常 git push 冒充新闻：只抓过去 24h 新诞生的仓库 (`created:>=昨天`) 与重点官方仓库正式 Release (`/releases.atom`)。
3. 原生接入 `vip_watchlist.json` 名人直发源（Bluesky 公开接口），直接捕获哪位大佬刚刚说了什么及分享了什么一手链接。
"""

from __future__ import annotations

import concurrent.futures
import datetime as dt
import email.utils
import html
import json
import re
import time
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
SOURCES_PATH = ROOT_DIR / "config" / "sources" / "sources.json"
VIP_PATH = ROOT_DIR / "config" / "sources" / "vip_watchlist.json"
DATA_DIR = ROOT_DIR / "data"
POOL_CACHE_PATH = DATA_DIR / "pool_cache.json"

HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 CartridgeFlow-NewsEvidenceRadar/2.0"
    ),
    "Accept": "application/json, application/xml, text/xml, text/html;q=0.8",
}


def _strip_html(raw: str) -> str:
    txt = re.sub(r"<script[\s\S]*?</script>", " ", raw or "", flags=re.I)
    txt = re.sub(r"<style[\s\S]*?</style>", " ", txt, flags=re.I)
    txt = re.sub(r"<[^>]+>", " ", txt)
    txt = html.unescape(txt)
    return re.sub(r"\s+", " ", txt).strip()


def parse_strict_epoch(raw: str | int | float | None) -> int:
    """解析真实发布时间戳；若缺失或无法解析，诚实返回 0（绝不用当前时间伪造新鲜度）。"""
    if raw is None:
        return 0
    if isinstance(raw, (int, float)):
        v = int(raw)
        return v if v > 1_000_000_000 else 0
    s = str(raw).strip()
    if not s:
        return 0
    if s.isdigit() and len(s) >= 10:
        return int(s[:10])
    try:
        parsed_dt = email.utils.parsedate_to_datetime(s)
        if parsed_dt.tzinfo is None:
            parsed_dt = parsed_dt.replace(tzinfo=dt.timezone.utc)
        return int(parsed_dt.timestamp())
    except Exception:
        pass
    # ISO-8601 (e.g. 2026-12-15T18:22:10Z or 2026-12-15T18:22:10.123+00:00)
    iso = s.replace("Z", "+00:00")
    try:
        parsed_iso = dt.datetime.fromisoformat(iso)
        if parsed_iso.tzinfo is None:
            parsed_iso = parsed_iso.replace(tzinfo=dt.timezone.utc)
        return int(parsed_iso.timestamp())
    except Exception:
        pass
    m = re.match(r"(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2}):(\d{2}))?", s)
    if m:
        y, mo, d, hh, mm, ss = (
            int(m.group(1)),
            int(m.group(2)),
            int(m.group(3)),
            int(m.group(4) or 0),
            int(m.group(5) or 0),
            int(m.group(6) or 0),
        )
        try:
            return int(dt.datetime(y, mo, d, hh, mm, ss, tzinfo=dt.timezone.utc).timestamp())
        except Exception:
            return 0
    return 0


def _fetch_bsky_vip(src: dict[str, Any], max_items: int) -> list[dict[str, Any]]:
    if not VIP_PATH.is_file():
        return []
    vip_cfg = json.loads(VIP_PATH.read_text(encoding="utf-8"))
    figures = [f for f in (vip_cfg.get("figures") or []) if f.get("actor")]
    out: list[dict[str, Any]] = []
    sess = requests.Session()
    sess.headers.update(HEADERS)

    def pull_actor(fig: dict[str, Any]) -> list[dict[str, Any]]:
        actor = str(fig["actor"]).strip()
        name = str(fig.get("name") or actor).strip()
        role = str(fig.get("role") or "AI 领域意见领袖").strip()
        items: list[dict[str, Any]] = []
        try:
            r = sess.get(
                "https://public.api.bsky.app/xrpc/app.bsky.feed.getAuthorFeed",
                params={"actor": actor, "limit": 6, "filter": "posts_no_replies"},
                timeout=6,
            )
            if r.status_code != 200:
                return []
            for entry in (r.json().get("feed") or []):
                if entry.get("reason"):  # 跳过单纯转发，只收本人直发言论/引用点评
                    continue
                post = entry.get("post") or {}
                rec = post.get("record") or {}
                text = str(rec.get("text") or "").strip()
                if len(text) < 28:
                    continue
                pub_epoch = parse_strict_epoch(rec.get("createdAt") or post.get("indexedAt"))
                if pub_epoch <= 0:
                    continue
                uri = str(post.get("uri") or "")
                rkey = uri.rsplit("/", 1)[-1] if "/" in uri else ""
                handle = str((post.get("author") or {}).get("handle") or actor)
                post_url = f"https://bsky.app/profile/{handle}/post/{rkey}" if rkey else f"https://bsky.app/profile/{handle}"

                # 提取大佬原帖中挂出的外部一手链接（如果有）
                ext_url = ""
                ext_title = ""
                embed = post.get("embed") or {}
                ext_obj = embed.get("external") or ((embed.get("media") or {}).get("external")) or {}
                if isinstance(ext_obj, dict) and ext_obj.get("uri"):
                    ext_url = str(ext_obj["uri"]).strip()
                    ext_title = str(ext_obj.get("title") or "").strip()
                if not ext_url:
                    for facet in (rec.get("facets") or []):
                        for feat in (facet.get("features") or []):
                            if isinstance(feat, dict) and str(feat.get("uri") or "").startswith(("http://", "https://")):
                                ext_url = str(feat["uri"]).strip()
                                break
                        if ext_url:
                            break

                likes = int(post.get("likeCount") or 0)
                reposts = int(post.get("repostCount") or 0)
                replies = int(post.get("replyCount") or 0)
                clean_line = re.sub(r"\s+", " ", text)
                headline = f"{name}（{role.split('/')[0].strip()}）：{clean_line[:76]}"
                items.append(
                    {
                        "source_id": src["id"],
                        "source_name": f"名人直发 · {name}",
                        "source_kind": "vip_post",
                        "source_weight": float(src.get("weight", 1.45)),
                        "title": headline,
                        "url": post_url,
                        "discussion_url": post_url,
                        "embedded_origin_url": ext_url,
                        "embedded_origin_title": ext_title,
                        "snippet": clean_line[:600],
                        "vip_speaker": name,
                        "vip_role": role,
                        "vip_quote": clean_line[:520],
                        "community_score": max(45, likes * 2 + reposts * 4 + replies * 3),
                        "comments": replies,
                        "author": f"{name} (@{handle})",
                        "published_at": pub_epoch,
                    }
                )
        except Exception:
            return []
        return items

    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex:
        for batch in ex.map(pull_actor, figures):
            out.extend(batch)
    out.sort(key=lambda x: x.get("published_at", 0), reverse=True)
    return out[: max(max_items, 20)]


def _fetch_hn(src: dict[str, Any], max_items: int) -> list[dict[str, Any]]:
    sess = requests.Session()
    sess.headers.update(HEADERS)
    r = sess.get("https://hacker-news.firebaseio.com/v0/topstories.json", timeout=7)
    r.raise_for_status()
    ids = (r.json() or [])[: max(36, max_items * 2)]

    def fetch_one(item_id: int) -> dict[str, Any] | None:
        try:
            ir = sess.get(f"https://hacker-news.firebaseio.com/v0/item/{item_id}.json", timeout=5)
            if ir.status_code != 200:
                return None
            d = ir.json() or {}
            if d.get("type") != "story" or not d.get("title"):
                return None
            pub_epoch = parse_strict_epoch(d.get("time"))
            if pub_epoch <= 0:
                return None
            hn_url = f"https://news.ycombinator.com/item?id={item_id}"
            target_url = str(d.get("url") or hn_url).strip()
            return {
                "source_id": src["id"],
                "source_name": src["name"],
                "source_kind": "hn_story",
                "source_weight": float(src.get("weight", 1.25)),
                "title": str(d["title"]).strip(),
                "url": target_url,
                "hn_id": str(item_id),
                "discussion_url": hn_url,
                "snippet": _strip_html(d.get("text") or "")[:500],
                "community_score": int(d.get("score") or 0),
                "comments": int(d.get("descendants") or 0),
                "author": str(d.get("by") or ""),
                "published_at": pub_epoch,
            }
        except Exception:
            return None

    out: list[dict[str, Any]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=10) as ex:
        for res in ex.map(fetch_one, ids):
            if res:
                out.append(res)
            if len(out) >= max_items * 2:
                break
    return out


def _fetch_hf_papers(src: dict[str, Any], max_items: int) -> list[dict[str, Any]]:
    r = requests.get("https://huggingface.co/api/daily_papers", headers=HEADERS, timeout=8)
    r.raise_for_status()
    rows = r.json() or []
    out: list[dict[str, Any]] = []
    for row in rows[: max_items * 2]:
        paper = row.get("paper") or {}
        pid = str(paper.get("id") or "").strip()
        title = str(paper.get("title") or row.get("title") or "").strip()
        if not title:
            continue
        # 优先使用当日入选 HF Daily Papers 的时间戳或论文首次发布时间戳
        pub_epoch = parse_strict_epoch(row.get("publishedAt") or paper.get("publishedAt"))
        if pub_epoch <= 0:
            continue
        summary = re.sub(r"\s+", " ", str(paper.get("summary") or row.get("summary") or "")).strip()
        upvotes = int(paper.get("upvotes") or 0)
        url = f"https://huggingface.co/papers/{pid}" if pid else "https://huggingface.co/papers"
        authors = [
            str(a.get("name") or "").strip()
            for a in (paper.get("authors") or [])[:4]
            if isinstance(a, dict) and a.get("name")
        ]
        out.append(
            {
                "source_id": src["id"],
                "source_name": src["name"],
                "source_kind": "hf_paper",
                "source_weight": float(src.get("weight", 1.25)),
                "title": title,
                "url": url,
                "embedded_origin_url": f"https://arxiv.org/abs/{pid}" if pid else url,
                "discussion_url": url,
                "snippet": summary[:650],
                "community_score": max(30, upvotes * 4),
                "comments": int(row.get("numComments") or 0),
                "author": ", ".join(authors),
                "published_at": pub_epoch,
            }
        )
    return out


def _fetch_github_newborn_24h(src: dict[str, Any], max_items: int) -> list[dict[str, Any]]:
    """只抓过去 24~30 小时内全新创建的黑马仓库（created_at），彻底禁止老仓库靠日常 push 冒充新闻！"""
    since_dt = (dt.datetime.now(dt.timezone.utc) - dt.timedelta(hours=26)).strftime("%Y-%m-%dT%H:%M:%SZ")
    base_q = str(src.get("query") or "ai OR agent OR llm OR mcp").strip()
    min_stars = int(src.get("min_stars") or 10)
    q = f"({base_q}) created:>={since_dt} stars:>={min_stars}"
    r = requests.get(
        "https://api.github.com/search/repositories",
        params={"q": q, "sort": "stars", "order": "desc", "per_page": min(15, max_items)},
        headers={**HEADERS, "Accept": "application/vnd.github+json"},
        timeout=8,
    )
    r.raise_for_status()
    items = (r.json() or {}).get("items") or []
    out: list[dict[str, Any]] = []
    for it in items[:max_items]:
        full_name = str(it.get("full_name") or "").strip()
        desc = str(it.get("description") or "").strip()
        created_epoch = parse_strict_epoch(it.get("created_at"))
        if not full_name or created_epoch <= 0:
            continue
        stars = int(it.get("stargazers_count") or 0)
        lang = str(it.get("language") or "")
        owner = str((it.get("owner") or {}).get("login") or "")
        snippet = f"24h 新生开源仓库 · {desc} | 语言: {lang or '未标'} | 首日星标: ★{stars}"
        out.append(
            {
                "source_id": src["id"],
                "source_name": src["name"],
                "source_kind": "github_newborn",
                "source_weight": float(src.get("weight", 1.22)),
                "title": f"{full_name}: {desc[:85]}" if desc else full_name,
                "url": str(it.get("html_url") or ""),
                "discussion_url": str(it.get("html_url") or ""),
                "snippet": snippet[:550],
                "vip_speaker": owner,
                "vip_role": f"GitHub 24h 新发项目作者（首日 ★{stars}）",
                "vip_quote": desc if len(desc) >= 24 else "",
                "community_score": min(280, max(30, stars * 2)),
                "comments": int(it.get("open_issues_count") or 0),
                "author": owner,
                "published_at": created_epoch,
            }
        )
    return out


def _fetch_rss_or_atom(src: dict[str, Any], max_items: int) -> list[dict[str, Any]]:
    url = str(src.get("url") or "").strip()
    if not url:
        return []
    r = requests.get(url, headers=HEADERS, timeout=8)
    r.raise_for_status()
    root = ET.fromstring(r.content)
    out: list[dict[str, Any]] = []
    is_release = src.get("kind") == "github_release_atom"
    repo_name = str(src.get("repo") or "").strip()

    def local_tag(tag: str) -> str:
        return tag.split("}", 1)[-1].lower()

    entries = [el for el in root.iter() if local_tag(el.tag) in ("item", "entry")]
    for ent in entries[:max_items]:
        title = ""
        link = ""
        summary = ""
        pub = ""
        author_name = ""
        for ch in ent:
            t = local_tag(ch.tag)
            if t == "title" and not title:
                title = _strip_html(ch.text or "")
            elif t == "link":
                rel = (ch.attrib.get("rel") or "alternate").lower()
                cand = (ch.attrib.get("href") or ch.text or "").strip()
                if cand and (not link or rel == "alternate"):
                    link = cand
            elif t in ("description", "summary", "content") and len(_strip_html(ch.text or "")) > len(summary):
                summary = _strip_html(ch.text or "")
            elif t in ("pubdate", "published", "updated") and not pub:
                pub = (ch.text or "").strip()
            elif t in ("author", "creator") and not author_name:
                author_name = _strip_html(" ".join(ch.itertext()))
        pub_epoch = parse_strict_epoch(pub)
        if not title or not link or pub_epoch <= 0:
            continue
        if is_release and repo_name and repo_name.lower() not in title.lower():
            title = f"{repo_name} 正式发布 {title}"
        role_hint = str(src.get("author_role") or ("GitHub 官方正式 Release" if is_release else src["name"]))
        out.append(
            {
                "source_id": src["id"],
                "source_name": src["name"],
                "source_kind": "github_release" if is_release else "rss",
                "source_weight": float(src.get("weight", 1.2)),
                "title": title[:170],
                "url": link,
                "discussion_url": link,
                "snippet": summary[:620],
                "vip_speaker": author_name or (repo_name if is_release else ""),
                "vip_role": role_hint,
                "vip_quote": summary[:360] if (is_release or src.get("author_role")) and len(summary) >= 30 else "",
                "community_score": 85 if is_release else 75,
                "comments": 0,
                "author": author_name or src["name"],
                "published_at": pub_epoch,
            }
        )
    return out


def crawl_live_sources(
    source_profile: str = "all_frontier",
    focus_keywords: str = "",
) -> dict[str, Any]:
    """步骤 01：并发采集官方实验室首发、AI 名人直发动态、HN、HF 今日论文与 GitHub 24h 新库/发版。"""
    cfg = json.loads(SOURCES_PATH.read_text(encoding="utf-8"))
    ttl = int(cfg.get("pool_ttl_secs", 180))
    max_per = int(cfg.get("max_per_source", 18))
    profile = (source_profile or "all_frontier").strip() or "all_frontier"
    now = int(time.time())

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    if POOL_CACHE_PATH.is_file():
        try:
            cached = json.loads(POOL_CACHE_PATH.read_text(encoding="utf-8"))
            age = now - int(cached.get("fetched_at", 0))
            if cached.get("schema") == "v2" and cached.get("profile") == profile and 0 <= age < ttl and cached.get("candidates"):
                cands = cached["candidates"]
                fresh_24h = sum(1 for x in cands if 0 < (now - int(x.get("published_at") or 0)) <= 86400)
                return {
                    "profile": profile,
                    "pool_path": str(POOL_CACHE_PATH),
                    "cache_hit": True,
                    "cache_age_secs": age,
                    "sources_ok": cached.get("sources_ok", []),
                    "sources_failed": cached.get("sources_failed", []),
                    "total_candidates": len(cands),
                    "fresh_within_24h_count": fresh_24h,
                    "sample_titles": [str(x.get("title") or "")[:72] for x in cands[:6]],
                }
        except Exception:
            pass

    active_sources = [
        s
        for s in (cfg.get("sources") or [])
        if s.get("enabled", True) and (profile in (s.get("profiles") or ["all_frontier"]))
    ]
    if not active_sources:
        active_sources = [s for s in (cfg.get("sources") or []) if s.get("enabled", True)]

    def run_source(src: dict[str, Any]) -> tuple[str, list[dict[str, Any]], str | None]:
        kind = src.get("kind")
        try:
            if kind == "bsky_vip":
                return src["name"], _fetch_bsky_vip(src, max_per), None
            if kind == "hn_api":
                return src["name"], _fetch_hn(src, max_per), None
            if kind == "hf_papers":
                return src["name"], _fetch_hf_papers(src, max_per), None
            if kind == "github_newborn":
                return src["name"], _fetch_github_newborn_24h(src, max_per), None
            if kind in ("rss", "github_release_atom"):
                return src["name"], _fetch_rss_or_atom(src, max_per), None
            return src["name"], [], f"unsupported kind: {kind}"
        except Exception as e:
            return src["name"], [], str(e)[:120]

    candidates: list[dict[str, Any]] = []
    sources_ok: list[str] = []
    sources_failed: list[dict[str, str]] = []

    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
        futs = [ex.submit(run_source, s) for s in active_sources]
        for f in concurrent.futures.as_completed(futs):
            sname, items, err = f.result()
            if err:
                sources_failed.append({"source": sname, "error": err})
            else:
                fresh_cnt = sum(1 for x in items if 0 <= (now - int(x.get("published_at") or 0)) <= 86400)
                sources_ok.append(f"{sname}(总{len(items)}/24h内{fresh_cnt})")
                candidates.extend(items)

    if candidates:
        POOL_CACHE_PATH.write_text(
            json.dumps(
                {
                    "schema": "v2",
                    "profile": profile,
                    "fetched_at": now,
                    "sources_ok": sources_ok,
                    "sources_failed": sources_failed,
                    "candidates": candidates,
                },
                ensure_ascii=False,
                indent=2,
            ),
            encoding="utf-8",
        )

    fresh_24h = sum(1 for x in candidates if 0 <= (now - int(x.get("published_at") or 0)) <= 86400)
    return {
        "profile": profile,
        "pool_path": str(POOL_CACHE_PATH),
        "cache_hit": False,
        "cache_age_secs": 0,
        "sources_ok": sources_ok,
        "sources_failed": sources_failed,
        "total_candidates": len(candidates),
        "fresh_within_24h_count": fresh_24h,
        "sample_titles": [str(x.get("title") or "")[:72] for x in candidates[:6]],
    }
