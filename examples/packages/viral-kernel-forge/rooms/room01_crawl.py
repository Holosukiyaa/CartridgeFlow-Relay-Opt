"""Room 01 · 定向捕猎高流量、高工艺壁垒自媒体作品（C2V 动画 / 商业图解 / 人生副本 / 心理寓言），彻底屏蔽新闻与工具盘点。"""

from __future__ import annotations

import concurrent.futures
import html
import json
import re
import time
from pathlib import Path
from typing import Any

import requests

from rooms.probe_bridge import probe_post

ROOT_DIR = Path(__file__).resolve().parent.parent
SOURCES_PATH = ROOT_DIR / "config" / "sources" / "viral_sources.json"
VIP_INBOX_PATH = ROOT_DIR / "config" / "sources" / "vip_inbox.json"
DATA_DIR = ROOT_DIR / "data"
CURSOR_PATH = DATA_DIR / "crawl_cursor.json"
POOL_CACHE_PATH = DATA_DIR / "raw_pool_cache.json"

UA_HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Accept": "application/json, text/html;q=0.8",
    "Referer": "https://search.bilibili.com/",
}


def _strip_html(raw: str) -> str:
    txt = re.sub(r"<[^>]+>", "", raw or "")
    return re.sub(r"\s+", " ", html.unescape(txt)).strip()


def _load_cursor() -> int:
    if CURSOR_PATH.is_file():
        try:
            return int((json.loads(CURSOR_PATH.read_text(encoding="utf-8")) or {}).get("round", 0))
        except Exception:
            return 0
    return 0


def _save_cursor(val: int) -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    CURSOR_PATH.write_text(json.dumps({"round": val, "ts": int(time.time())}), encoding="utf-8")


def _parse_duration_sec(raw: Any) -> int:
    if isinstance(raw, (int, float)):
        return int(raw)
    s = str(raw or "").strip()
    if ":" in s:
        parts = [int(p) for p in s.split(":") if p.isdigit()]
        if len(parts) == 2:
            return parts[0] * 60 + parts[1]
        if len(parts) == 3:
            return parts[0] * 3600 + parts[1] * 60 + parts[2]
    return int(s) if s.isdigit() else 0


def _parse_vip_urls(vip_urls: str) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    now_ts = int(time.time())
    raw = (vip_urls or "").strip()
    if raw and raw.lower() not in ("auto", "none", "off", "0"):
        urls = [u.strip() for u in re.findall(r"https?://[^\s,，;；\"'<>]+", raw)]
        for u in urls[:5]:
            out.append(
                {
                    "track_id": "vip_manual",
                    "track_name": "指定神作 · 选题与做法逆向",
                    "track_weight": 1.30,
                    "tech_stack_hint": "根据原片分镜自动匹配 2D C2V 代码动画 或 强设定漫剧/3D木偶+2D混排",
                    "source_name": "用户指定对标神作",
                    "source_kind": "vip_manual",
                    "is_vip": True,
                    "title": f"指定拆解作品：{u[:72]}",
                    "url": u,
                    "snippet": "用户直接投喂的高价值目标作品，直通全片抽帧与做法逆向。",
                    "author": "Target Creator",
                    "author_followers": 0,
                    "views": 500000,
                    "likes": 25000,
                    "favorites": 15000,
                    "comments": 800,
                    "outlier_ratio": 15.0,
                    "published_at": now_ts - 3600,
                }
            )
    if VIP_INBOX_PATH.is_file():
        try:
            inbox = json.loads(VIP_INBOX_PATH.read_text(encoding="utf-8")) or {}
            for entry in inbox.get("items") or []:
                if isinstance(entry, dict) and not entry.get("consumed") and entry.get("url"):
                    out.append(
                        {
                            "track_id": str(entry.get("track_id") or "vip_manual"),
                            "track_name": "收件箱神作 · 选题与做法逆向",
                            "track_weight": 1.30,
                            "tech_stack_hint": "根据原片分镜自动匹配 2D C2V 代码动画 或 强设定漫剧",
                            "source_name": "VIP 收件箱",
                            "source_kind": "vip_manual",
                            "is_vip": True,
                            "title": str(entry.get("title") or entry["url"])[:100],
                            "url": str(entry["url"]).strip(),
                            "snippet": str(entry.get("note") or entry.get("text") or "VIP 收件箱待拆神作")[:600],
                            "author": str(entry.get("author") or "Target Creator"),
                            "author_followers": 0,
                            "views": 500000,
                            "likes": 25000,
                            "favorites": 15000,
                            "comments": 800,
                            "outlier_ratio": 15.0,
                            "published_at": now_ts - 3600,
                        }
                    )
        except Exception:
            pass
    return out


def _make_bili_session() -> requests.Session:
    s = requests.Session()
    s.headers.update(UA_HEADERS)
    try:
        spi = s.get("https://api.bilibili.com/x/frontend/finger/spi", timeout=5).json()
        if spi.get("data"):
            s.cookies.set("buvid3", str(spi["data"].get("b_3") or ""))
            s.cookies.set("buvid4", str(spi["data"].get("b_4") or ""))
    except Exception:
        pass
    return s


def _search_bilibili_works(tracks: list[dict[str, Any]], round_idx: int) -> list[dict[str, Any]]:
    if not tracks:
        return []
    sess = _make_bili_session()
    orders = ["click", "stow", "totalrank"]
    order_pick = orders[round_idx % len(orders)]
    items: list[dict[str, Any]] = []

    for tr in tracks:
        bqs = tr.get("bilibili_queries") or []
        if not bqs:
            continue
        # 每个猎场每轮抽 2 个搜索词，既广撒网又飞快
        picked_qs = [bqs[(round_idx * 2 + offset) % len(bqs)] for offset in range(min(2, len(bqs)))]
        for q in picked_qs:
            try:
                r = sess.get(
                    "https://api.bilibili.com/x/web-interface/search/type",
                    params={
                        "search_type": "video",
                        "keyword": q,
                        "order": order_pick,
                        "page": (round_idx // max(1, len(bqs))) % 3 + 1,
                        "page_size": 14,
                    },
                    timeout=7,
                )
                if r.status_code != 200:
                    continue
                rows = ((r.json().get("data") or {}).get("result")) or []
                for row in rows[:12]:
                    if not isinstance(row, dict):
                        continue
                    bvid = str(row.get("bvid") or "").strip()
                    aid = int(row.get("aid") or row.get("id") or 0)
                    title = _strip_html(str(row.get("title") or ""))
                    if not bvid or not title:
                        continue
                    dur_sec = _parse_duration_sec(row.get("duration"))
                    # 排除超过 28 分钟的超长课程录播或小于 20 秒的碎片水片，聚焦 30s~20min 的精品短片作品
                    if dur_sec > 1680 or (0 < dur_sec < 20):
                        continue
                    views = int(row.get("play") or 0) if str(row.get("play") or "").isdigit() else 0
                    favs = int(row.get("favorites") or 0)
                    comms = int(row.get("review") or 0)
                    danmaku = int(row.get("video_review") or 0)
                    likes = int(row.get("like") or favs)
                    is_ui_tr = tr.get("id") == "ui_craft_light_desktop"
                    min_views = 3000 if is_ui_tr else 25000
                    if views < min_views:
                        continue
                    pub_ts = int(row.get("pubdate") or row.get("senddate") or 0)
                    pic = str(row.get("pic") or "")
                    if pic.startswith("//"):
                        pic = "https:" + pic
                    # 流量爆发系数：兼顾几十万~数百万真实播放量级与高收藏含金量
                    fav_rate = min(0.18, favs / max(views, min_views))
                    outlier = round(min(50.0, max(2.0, (views / (15000.0 if is_ui_tr else 65000.0)) + fav_rate * 120.0)), 1)
                    items.append(
                        {
                            "track_id": tr["id"],
                            "track_name": tr["name"],
                            "track_weight": float(tr.get("track_weight", 0.9)),
                            "tech_stack_hint": tr.get("tech_stack_hint", ""),
                            "source_name": f"B站UI教学技巧 · {q}" if is_ui_tr else f"B站爆款作品 · {q}",
                            "source_kind": "ui_tutorial_video" if is_ui_tr else "bilibili_video",
                            "bili_aid": aid,
                            "bili_bvid": bvid,
                            "duration_sec": dur_sec,
                            "is_vip": False,
                            "title": title,
                            "url": f"https://www.bilibili.com/video/{bvid}",
                            "snippet": _strip_html(str(row.get("description") or ""))[:520],
                            "author": str(row.get("author") or ""),
                            "author_followers": 0,
                            "views": views,
                            "likes": likes,
                            "favorites": favs,
                            "comments": comms + danmaku,
                            "outlier_ratio": outlier,
                            "thumbnail": pic,
                            "published_at": pub_ts if pub_ts > 0 else int(time.time() - 86400 * 10),
                        }
                    )
            except Exception:
                continue
    return items


def crawl_viral_pool(
    track_profile: str = "all_4_priority",
    vip_urls: str = "auto",
    focus_keywords: str = "",
) -> dict[str, Any]:
    """步骤 01：定向捕猎高播放『C2V 图解/模拟动画』与『人生副本/人性沙盘』成名作品（零新闻工具盘点污染）。"""
    t0 = time.time()
    cfg = json.loads(SOURCES_PATH.read_text(encoding="utf-8"))
    all_tracks = cfg.get("tracks") or []

    vip_items = _parse_vip_urls(vip_urls)
    prof = (track_profile or "all_4_priority").strip()
    is_ui_mode = prof == "ui_craft_light_desktop"
    if is_ui_mode:
        for vi in vip_items:
            vi["track_id"] = "ui_craft_light_desktop"
            vi["track_name"] = "指定浅色 UI 标杆 · 设计内核逆向"
            vi["source_kind"] = "ui_showcase"
            vi["tech_stack_hint"] = "Figma Variables/Auto-Layout + Nano Banana 3 高精视觉稿 + 纯 Rust GPUI (gpui-component 1.0) 浅色主题体系"

    if prof == "vip_inbox_only":
        selected_tracks = []
    elif prof == "c2v_only":
        selected_tracks = [t for t in all_tracks if t["id"].startswith("c2v_")]
    elif prof in {t["id"] for t in all_tracks}:
        selected_tracks = [t for t in all_tracks if t["id"] == prof]
    else:
        selected_tracks = [t for t in all_tracks if t.get("id") != "ui_craft_light_desktop"]

    round_idx = _load_cursor()
    _save_cursor(round_idx + 1)

    candidates: list[dict[str, Any]] = list(vip_items)
    source_stats: dict[str, int] = {"vip_manual": len(vip_items)}

    if is_ui_mode:
        now_ts = int(time.time())
        prefer_video = (round_idx % 2 == 1)
        ui_web_items: list[dict[str, Any]] = []
        for tr in selected_tracks:
            for idx_b, bm in enumerate(tr.get("ui_benchmarks") or []):
                ui_web_items.append(
                    {
                        "track_id": "ui_craft_light_desktop",
                        "track_name": tr["name"],
                        "track_weight": float(tr.get("track_weight", 1.05)),
                        "tech_stack_hint": tr.get("tech_stack_hint", ""),
                        "source_name": f"大厂浅色官网 · {bm.get('author', 'Design Benchmark')}",
                        "source_kind": "ui_showcase",
                        "is_vip": False,
                        "benchmark_order": idx_b + (100 if prefer_video else 0),
                        "title": str(bm.get("title") or bm.get("url") or ""),
                        "url": str(bm.get("url") or "").strip(),
                        "snippet": str(bm.get("snippet") or ""),
                        "author": str(bm.get("author") or "UI Benchmark"),
                        "author_followers": 100000,
                        "views": int(bm.get("views") or 850000),
                        "likes": int(bm.get("likes") or 70000),
                        "favorites": int(bm.get("likes") or 70000),
                        "comments": 320,
                        "outlier_ratio": round(18.0 - idx_b * 0.25, 1),
                        "published_at": now_ts - 3600 * (idx_b + 1),
                    }
                )
        def _fetch_ui_yt() -> list[dict[str, Any]]:
            yqs = []
            for tr in selected_tracks:
                yqs.extend(tr.get("youtube_queries") or [])
            if not yqs:
                return []
            q_pick = yqs[round_idx % len(yqs)]
            res = probe_post(
                "/probe/youtube_search",
                {"queries": [q_pick], "per_query": 5, "max_age_hours": 87600},
                timeout=12,
            )
            out_yt: list[dict[str, Any]] = []
            tr0 = selected_tracks[0]
            for it in (res or {}).get("items") or []:
                views = int(it.get("views") or 0)
                dur = int(it.get("duration_sec") or 0)
                if views < 8000 or dur > 1800:
                    continue
                out_yt.append(
                    {
                        "track_id": "ui_craft_light_desktop",
                        "track_name": tr0["name"],
                        "track_weight": float(tr0.get("track_weight", 1.05)),
                        "tech_stack_hint": tr0.get("tech_stack_hint", ""),
                        "source_name": f"YouTube UI教学技巧 · {q_pick[:24]}",
                        "source_kind": "ui_tutorial_video",
                        "duration_sec": dur,
                        "is_vip": False,
                        "title": it.get("title", ""),
                        "url": it.get("url", ""),
                        "snippet": it.get("snippet", ""),
                        "author": it.get("author", ""),
                        "author_followers": int(it.get("author_followers") or 0),
                        "views": views,
                        "likes": int(it.get("likes") or 0),
                        "favorites": int(it.get("likes") or 0),
                        "comments": int(it.get("comments") or 0),
                        "outlier_ratio": round(min(45.0, max(2.0, views / 25000.0)), 1),
                        "thumbnail": it.get("thumbnail", ""),
                        "published_at": int(it.get("published_at") or (now_ts - 86400 * 5)),
                    }
                )
            return out_yt

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex_ui:
            f_ui_bl = ex_ui.submit(_search_bilibili_works, selected_tracks, round_idx)
            f_ui_yt = ex_ui.submit(_fetch_ui_yt)
            try:
                ui_bili = f_ui_bl.result(timeout=14)
            except Exception:
                ui_bili = []
            try:
                ui_yt = f_ui_yt.result(timeout=14)
            except Exception:
                ui_yt = []
        # 交替混合 B 站中文 UI 技巧与 YouTube 英文 UI 技巧
        ui_vid_items: list[dict[str, Any]] = []
        for idx_mix in range(max(len(ui_bili), len(ui_yt))):
            if idx_mix < len(ui_bili):
                ui_vid_items.append(ui_bili[idx_mix])
            if idx_mix < len(ui_yt):
                ui_vid_items.append(ui_yt[idx_mix])
        for idx_v, v_it in enumerate(ui_vid_items):
            v_it["benchmark_order"] = idx_v + (0 if prefer_video else 100)
        source_stats["ui_benchmarks"] = len(ui_web_items)
        source_stats["ui_tutorial_videos"] = len(ui_vid_items)
        candidates.extend(ui_vid_items if prefer_video else ui_web_items)
        candidates.extend(ui_web_items if prefer_video else ui_vid_items)
        DATA_DIR.mkdir(parents=True, exist_ok=True)
        POOL_CACHE_PATH.write_text(
            json.dumps({"fetched_at": now_ts, "items": candidates}, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        elapsed = round(time.time() - t0, 2)
        mode_lbl = "本轮优先拆 UI 教学/技巧视频" if prefer_video else "本轮优先拆著名大厂浅色官网"
        return {
            "pool_cache_path": str(POOL_CACHE_PATH),
            "track_profile": prof,
            "vip_count": len(vip_items),
            "total_fetched": len(candidates),
            "source_breakdown": source_stats,
            "elapsed_sec": elapsed,
            "headline": f"浅色 UI 双轨捕猎完成（{mode_lbl}）：大厂官网 {len(ui_web_items)} 个 + UI教学技巧视频 {len(ui_vid_items)} 部",
        }

    yt_query_to_track: dict[str, dict[str, Any]] = {}
    for tr in selected_tracks:
        yqs = tr.get("youtube_queries") or []
        if yqs:
            yt_query_to_track[yqs[round_idx % len(yqs)]] = tr

    def job_bili_works() -> list[dict[str, Any]]:
        return _search_bilibili_works(selected_tracks, round_idx)

    def job_vps_youtube_works() -> list[dict[str, Any]]:
        if not yt_query_to_track:
            return []
        res = probe_post(
            "/probe/youtube_search",
            {"queries": list(yt_query_to_track.keys()), "per_query": 6, "max_age_hours": 87600},
            timeout=25,
        )
        out_yt = []
        for it in (res or {}).get("items") or []:
            views = int(it.get("views") or 0)
            dur = int(it.get("duration_sec") or 0)
            if views < 20000 or dur > 1680:
                continue
            tr = yt_query_to_track.get(it.get("query", "")) or selected_tracks[0]
            out_yt.append(
                {
                    "track_id": tr["id"],
                    "track_name": tr["name"],
                    "track_weight": float(tr.get("track_weight", 0.92)),
                    "tech_stack_hint": tr.get("tech_stack_hint", ""),
                    "source_name": f"YouTube 动画爆款 · {tr['name'].split('·')[-1].strip()[:10]}",
                    "source_kind": "youtube_video",
                    "duration_sec": dur,
                    "is_vip": False,
                    "title": it.get("title", ""),
                    "url": it.get("url", ""),
                    "snippet": it.get("snippet", ""),
                    "author": it.get("author", ""),
                    "author_followers": int(it.get("author_followers") or 0),
                    "views": views,
                    "likes": int(it.get("likes") or 0),
                    "favorites": int(it.get("likes") or 0),
                    "comments": int(it.get("comments") or 0),
                    "outlier_ratio": round(min(50.0, max(2.0, views / 40000.0)), 1),
                    "thumbnail": it.get("thumbnail", ""),
                    "published_at": int(it.get("published_at") or int(time.time() - 86400 * 5)),
                }
            )
        return out_yt

    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
        f_bl = ex.submit(job_bili_works)
        f_yt = ex.submit(job_vps_youtube_works)
        for tag, fut in [("bilibili_works", f_bl), ("youtube_works", f_yt)]:
            try:
                batch = fut.result(timeout=28)
            except Exception:
                batch = []
            source_stats[tag] = len(batch)
            candidates.extend(batch)

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    POOL_CACHE_PATH.write_text(
        json.dumps({"fetched_at": int(time.time()), "items": candidates}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )

    elapsed = round(time.time() - t0, 2)
    return {
        "pool_cache_path": str(POOL_CACHE_PATH),
        "track_profile": prof,
        "vip_count": len(vip_items),
        "total_fetched": len(candidates),
        "source_breakdown": source_stats,
        "elapsed_sec": elapsed,
        "headline": (
            f"高流量作品捕猎完成：共捕获 {len(candidates)} 部成名候选作品 "
            f"（B站高播/高藏作品 {source_stats.get('bilibili_works',0)} 部 / YouTube 动画神作 {source_stats.get('youtube_works',0)} 部 / 指定作品 {len(vip_items)} 部）"
        ),
    }
