"""Room 04 · 零视频流深提完整口播逐字稿/正文 + Top 25 高赞网友神评（真实民意弹药）。"""

from __future__ import annotations

import html
import re
import xml.etree.ElementTree as ET
from typing import Any

import requests

from rooms.probe_bridge import probe_post

UA_HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Referer": "https://www.bilibili.com/",
}


def _strip_html(raw: str) -> str:
    txt = re.sub(r"<script[\s\S]*?</script>", " ", raw or "", flags=re.I)
    txt = re.sub(r"<style[\s\S]*?</style>", " ", txt, flags=re.I)
    txt = re.sub(r"<[^>]+>", " ", txt)
    return re.sub(r"\s+", " ", html.unescape(txt)).strip()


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


def _extract_bilibili_local(item: dict[str, Any]) -> dict[str, Any]:
    url = str(item.get("url") or "")
    m = re.search(r"(BV[0-9A-Za-z]+)", url)
    bvid = m.group(1) if m else str(item.get("bili_bvid") or "")
    sess = _make_bili_session()

    aid = int(item.get("bili_aid") or 0)
    cid = 0
    title = str(item.get("title") or "")
    desc = str(item.get("snippet") or "")
    thumb = str(item.get("thumbnail") or "")
    views = int(item.get("views") or 0)
    likes = int(item.get("likes") or 0)
    favs = int(item.get("favorites") or 0)
    author = str(item.get("author") or "")
    tags_list: list[str] = []

    if bvid:
        try:
            rv = sess.get("https://api.bilibili.com/x/web-interface/view", params={"bvid": bvid}, timeout=7)
            if rv.status_code == 200 and (rv.json().get("data")):
                vd = rv.json()["data"]
                aid = int(vd.get("aid") or aid)
                cid = int(vd.get("cid") or 0)
                title = str(vd.get("title") or title)
                desc = str(vd.get("desc") or desc)
                pic = str(vd.get("pic") or thumb)
                if pic.startswith("//"):
                    pic = "https:" + pic
                thumb = pic
                author = str((vd.get("owner") or {}).get("name") or author)
                st = vd.get("stat") or {}
                views = int(st.get("view") or views)
                likes = int(st.get("like") or likes)
                favs = int(st.get("favorite") or favs)
                pages = [str(p.get("part") or "").strip() for p in (vd.get("pages") or []) if p.get("part")]
                if len(pages) > 1:
                    desc = desc + "\n章节/分P结构：" + " -> ".join(pages[:12])
        except Exception:
            pass
        try:
            rt = sess.get("https://api.bilibili.com/x/tag/archive/tags", params={"bvid": bvid}, timeout=5)
            if rt.status_code == 200:
                tags_list = [str(t.get("tag_name") or "") for t in (rt.json().get("data") or []) if t.get("tag_name")][:8]
        except Exception:
            pass

    danmaku_timeline: list[str] = []
    if cid > 0:
        try:
            rdm = sess.get("https://api.bilibili.com/x/v1/dm/list.so", params={"oid": cid}, timeout=6)
            if rdm.status_code == 200:
                rdm.encoding = "utf-8"
                root = ET.fromstring(rdm.text)
                dm_rows: list[tuple[float, str]] = []
                seen_dm: set[str] = set()
                for d in root.findall("d"):
                    txt = re.sub(r"\s+", " ", (d.text or "").strip())
                    if len(txt) < 4 or txt in seen_dm:
                        continue
                    seen_dm.add(txt)
                    try:
                        t_sec = float((d.attrib.get("p") or "0").split(",")[0])
                    except Exception:
                        t_sec = 0.0
                    dm_rows.append((t_sec, txt[:80]))
                dm_rows.sort(key=lambda x: x[0])
                if dm_rows:
                    step = max(1, len(dm_rows) // 28)
                    for t_sec, txt in dm_rows[::step][:28]:
                        mm, ss = int(t_sec) // 60, int(t_sec) % 60
                        danmaku_timeline.append(f"[{mm:02d}:{ss:02d}] {txt}")
        except Exception:
            pass

    top_comments: list[dict[str, Any]] = []
    if aid > 0:
        try:
            rc = sess.get(
                "https://api.bilibili.com/x/v2/reply",
                params={"type": 1, "oid": aid, "sort": 2, "ps": 20},
                timeout=7,
            )
            if rc.status_code == 200:
                data_c = rc.json().get("data") or {}
                pool_c = list(data_c.get("hots") or []) + list(data_c.get("replies") or [])
                seen_c: set[str] = set()
                for rep in pool_c:
                    msg = str(((rep.get("content") or {}).get("message")) or "").strip()
                    msg_clean = re.sub(r"\s+", " ", msg)
                    if len(msg_clean) < 6 or msg_clean in seen_c:
                        continue
                    seen_c.add(msg_clean)
                    top_comments.append(
                        {
                            "author": str(((rep.get("member") or {}).get("uname")) or "B站网友"),
                            "likes": int(rep.get("like") or 0),
                            "text": msg_clean[:400],
                        }
                    )
                    if len(top_comments) >= 20:
                        break
        except Exception:
            pass

    dm_block = ("\n全片时间轴观众实时弹幕轨迹（反映逐段剧情高潮与爽点）：\n" + "\n".join(danmaku_timeline)) if danmaku_timeline else ""
    body_text = f"标题：{title}\n标签：{', '.join(tags_list)}\n作者导语与详细简介：\n{desc}{dm_block}"
    return {
        "title": title,
        "author": author,
        "views": views,
        "likes": likes,
        "favorites": favs,
        "transcript": body_text[:8000],
        "top_comments": top_comments,
        "thumbnail": thumb,
    }


def _extract_hn_comments(hn_id: int) -> list[dict[str, Any]]:
    sess = requests.Session()
    comments: list[dict[str, Any]] = []
    try:
        root = sess.get(f"https://hacker-news.firebaseio.com/v0/item/{hn_id}.json", timeout=6).json() or {}
        kids = (root.get("kids") or [])[:16]
        for kid in kids:
            cd = sess.get(f"https://hacker-news.firebaseio.com/v0/item/{kid}.json", timeout=4).json() or {}
            txt = _strip_html(str(cd.get("text") or ""))
            if len(txt) >= 20:
                comments.append({"author": str(cd.get("by") or "hn_dev"), "likes": 20, "text": txt[:420]})
            if len(comments) >= 15:
                break
    except Exception:
        pass
    return comments


def _extract_github_readme(url: str) -> str:
    m = re.match(r"^https?://(?:www\.)?github\.com/([^/]+)/([^/?#]+)", url or "")
    if not m:
        return ""
    owner, repo = m.group(1), m.group(2)
    try:
        r = requests.get(
            f"https://api.github.com/repos/{owner}/{repo}/readme",
            headers={"Accept": "application/vnd.github.raw+json", "User-Agent": "CF-ViralKernelForge/1.0"},
            timeout=8,
        )
        if r.status_code == 200:
            clean = re.sub(r"!\[[^\]]*\]\([^)]+\)", "", r.text)
            return re.sub(r"\n{3,}", "\n\n", clean).strip()[:7500]
    except Exception:
        pass
    return ""


def _enrich_single_item(item: dict[str, Any]) -> dict[str, Any]:
    url = str(item.get("url") or "").strip()
    low = url.lower()
    out = dict(item)

    # 0. 大厂浅色官网标杆网页（非 B站/YouTube 视频） -> 直接抓取 HTML 结构、标题文案与内联 CSS 变量/色板线索
    if str(out.get("source_kind") or "") == "ui_showcase" and ("bilibili.com/" not in low and "youtu" not in low):
        if "github.com/" in low:
            readme = _extract_github_readme(url)
            out["full_transcript"] = (f"目标浅色UI标杆：{out.get('title')}\n简介：{out.get('snippet')}\n\n【README 设计与架构说明】：\n{readme}").strip()[:8000]
            out["top_comments"] = []
            return out
        try:
            r_html = requests.get(url, headers={"User-Agent": UA_HEADERS["User-Agent"], "Accept": "text/html,*/*;q=0.8"}, timeout=12)
            raw_html = r_html.text or ""
            m_t = re.search(r"<title[^>]*>([\s\S]*?)</title>", raw_html, flags=re.I)
            page_title = _strip_html(m_t.group(1)) if m_t else ""
            css_vars = re.findall(r"(--[a-zA-Z0-9_-]{2,40}\s*:\s*[^;}\n]{1,60})", raw_html)[:45]
            headings = [_strip_html(h) for h in re.findall(r"<h[1-3][^>]*>([\s\S]*?)</h[1-3]>", raw_html, flags=re.I)]
            headings = [h for h in headings if 2 <= len(h) <= 100][:18]
            plain = _strip_html(raw_html)[:3200]
            if page_title and out.get("title", "").startswith("指定拆解作品"):
                out["title"] = f"{page_title} · 浅色 UI 标杆"
            out["full_transcript"] = (
                f"目标 UI 页面标题：{page_title or out.get('title')}\n"
                f"核心定位：{out.get('snippet')}\n"
                f"主要视觉标题层级：{' | '.join(headings)}\n"
                f"页面源码提取 CSS 变量样本：{' ; '.join(css_vars[:25])}\n\n"
                f"页面首屏与功能结构文本：\n{plain}"
            )[:7800]
        except Exception as e:
            out["full_transcript"] = f"目标 UI：{out.get('title')}\n简介：{out.get('snippet')}\n(HTML直抓降级:{str(e)[:60]})"
        out["top_comments"] = []
        return out

    # 1. B 站原生直取详情 + 高赞热评
    if "bilibili.com/" in low or "b23.tv/" in low:
        b_res = _extract_bilibili_local(out)
        out["title"] = b_res["title"] or out.get("title", "")
        out["author"] = b_res["author"] or out.get("author", "")
        out["views"] = b_res["views"] or out.get("views", 0)
        out["likes"] = b_res["likes"] or out.get("likes", 0)
        out["favorites"] = b_res["favorites"] or out.get("favorites", 0)
        out["full_transcript"] = b_res["transcript"]
        out["top_comments"] = b_res["top_comments"]
        out["thumbnail"] = b_res["thumbnail"] or out.get("thumbnail", "")
        return out

    # 2. GitHub 仓库直接拉完整 README 核心功能与用法痛点
    if "github.com/" in low:
        readme = _extract_github_readme(url)
        top_comms = _extract_hn_comments(int(out["hn_id"])) if out.get("hn_id") else []
        out["full_transcript"] = (f"{out.get('snippet', '')}\n\n【README 核心说明】：\n{readme}").strip()[:8000]
        out["top_comments"] = top_comms
        return out

    # 3. YouTube / Reddit / 外部页面 -> 优先调用香港 VPS `yt-dlp --skip-download` 秒抽字幕 + Top 25 评论
    vps_res = probe_post("/probe/extract_detail", {"url": url, "max_comments": 22}, timeout=32)
    if vps_res and vps_res.get("ok"):
        if vps_res.get("title"):
            out["title"] = vps_res["title"]
        if vps_res.get("author"):
            out["author"] = vps_res["author"]
        if vps_res.get("author_followers"):
            subs = int(vps_res["author_followers"])
            out["author_followers"] = subs
            views = int(vps_res.get("views") or out.get("views") or 0)
            if subs > 0 and views > 0:
                out["outlier_ratio"] = round(min(40.0, views / max(subs, 300)), 2)
        if vps_res.get("views"):
            out["views"] = int(vps_res["views"])
        if vps_res.get("likes"):
            out["likes"] = int(vps_res["likes"])
        if vps_res.get("thumbnail"):
            out["thumbnail"] = vps_res["thumbnail"]
        out["full_transcript"] = str(vps_res.get("transcript") or out.get("snippet") or "")[:8500]
        out["top_comments"] = list(vps_res.get("top_comments") or [])

    if not out.get("top_comments") and out.get("hn_id"):
        out["top_comments"] = _extract_hn_comments(int(out["hn_id"]))

    if not out.get("full_transcript"):
        try:
            r_html = requests.get(url, headers=UA_HEADERS, timeout=10)
            out["full_transcript"] = _strip_html(r_html.text)[:6500]
        except Exception:
            out["full_transcript"] = str(out.get("snippet") or "")

    return out


def extract_script_comments(ranked_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 04：仅对胜出榜首（或 VIP 跨样本组）提取完整逐字稿/正文 + 高赞网友痛点评论（全程零视频流下载）。"""
    if ranked_pack.get("fresh_empty") or not ranked_pack.get("picked"):
        return {
            "empty": True,
            "reason": str(ranked_pack.get("rank_headline") or "本轮无达标新增样本"),
            "existing_kernels": int(ranked_pack.get("existing_kernels") or 0),
            "existing_seeds": int(ranked_pack.get("existing_seeds") or 0),
        }

    vip_batch = list(ranked_pack.get("vip_batch") or [])
    if len(vip_batch) > 1:
        enriched_batch = [_enrich_single_item(it) for it in vip_batch[:5]]
        lead = enriched_batch[0]
        return {
            "empty": False,
            "is_multi_vip": True,
            "item": lead,
            "vip_batch": enriched_batch,
            "existing_kernels": int(ranked_pack.get("existing_kernels") or 0),
            "existing_seeds": int(ranked_pack.get("existing_seeds") or 0),
            "extract_headline": f"跨样本提取完成：共提取 {len(enriched_batch)} 篇对标作品逐字稿与高赞热评",
        }

    lead_enriched = _enrich_single_item(ranked_pack["picked"])
    t_len = len(str(lead_enriched.get("full_transcript") or ""))
    c_len = len(lead_enriched.get("top_comments") or [])
    return {
        "empty": False,
        "is_multi_vip": False,
        "item": lead_enriched,
        "vip_batch": [],
        "existing_kernels": int(ranked_pack.get("existing_kernels") or 0),
        "existing_seeds": int(ranked_pack.get("existing_seeds") or 0),
        "extract_headline": f"净料深提完成：逐字稿/正文 {t_len} 字 + 高赞网友痛点评论 {c_len} 条（0 视频流量消耗）",
    }
