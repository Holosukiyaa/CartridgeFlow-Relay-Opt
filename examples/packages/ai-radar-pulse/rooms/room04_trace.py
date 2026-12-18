"""Room 03 · 顺藤摸瓜溯源「一手发源地（Origin）」并提取「哪位名人/核心当事人说了什么原话（Verbatim Quotes）」。

执行逻辑：
1. 若线索是媒体报道 / 博客 / HN 热帖 / 名人引用帖，自动访问页面解析正文外链，优先穿透定位到官方实验室首发页、arXiv/HF 原始论文、GitHub 首发仓库/Release 页或大佬直发原帖作为 `origin_url`。
2. 多渠道采集真实人物原话（保留姓名、头衔/身份、原文原句、原话固定链接）：
   - 名人直发原帖（`vip_quote`）
   - 一手页面与报道页面内的 `<blockquote>` 与 `"..." said/wrote <Name>` 直接引语
   - GitHub Release 作者发布声明
   - Hacker News 实时讨论帖最高赞一线评论/作者亲自回帖（支持通过 Algolia 反查任意一手 URL 的 HN 讨论串）
"""

from __future__ import annotations

import html as html_lib
import re
from typing import Any
from urllib.parse import urljoin, urlparse

import requests
from bs4 import BeautifulSoup

from rooms.room02_redline import canonicalize_url

USER_AGENT = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 CartridgeFlow-OriginTracer/2.0"
)

OFFICIAL_DOMAINS = (
    "openai.com",
    "anthropic.com",
    "blog.google",
    "deepmind.google",
    "research.google",
    "ai.meta.com",
    "mistral.ai",
    "x.ai",
    "deepseek.com",
    "huggingface.co",
    "qwenlm.github.io",
    "pytorch.org",
    "nvidia.com",
    "blogs.nvidia.com",
    "developer.nvidia.com",
    "blog.cloudflare.com",
    "microsoft.com",
    "machinelearning.apple.com",
    "blog.comma.ai",
    "go.dev",
)

GATE_MARKERS = (
    "just a moment",
    "attention required",
    "verify you are human",
    "cf-browser-verification",
    "cf-turnstile",
    "enable javascript and cookies to continue",
    "please verify you are a human",
    "g-recaptcha",
    "hcaptcha",
)

BAD_IMG_HINTS = (
    "shields.io", "badge", "avatar", "gravatar", "favicon", "logo",
    "icon", "sprite", "pixel", "tracker", "1x1", "emoji", "profile_images",
)


def classify_url_tier(url: str) -> tuple[str, int, str]:
    """返回 (类型标签, 一手优先级 1~5, 规范域名)。5=最高一手发源地。"""
    cu = canonicalize_url(url)
    try:
        p = urlparse(cu)
        host = p.netloc.lower()
        path = p.path.strip("/")
    except Exception:
        return ("外部网页", 2, "")

    if not host:
        return ("外部网页", 1, "")
    if host == "bsky.app" and "/post/" in cu:
        return ("名人社交原帖 (Bluesky)", 5, host)
    if host in ("x.com", "twitter.com") and "/status/" in cu:
        return ("社交平台原帖 (X)", 5, host)
    if host in ("arxiv.org", "ar5iv.labs.arxiv.org"):
        return ("arXiv 原始论文首发页", 5, host)
    if host == "huggingface.co":
        if path.startswith("papers/"):
            return ("HuggingFace 论文首发页", 5, host)
        if path.startswith("blog/"):
            return ("HuggingFace 官方博客首发", 5, host)
        return ("HuggingFace 模型/数据集首发仓", 5, host)
    if host == "github.com":
        parts = path.split("/")
        if len(parts) >= 2 and parts[0] not in ("topics", "trending", "explore", "search", "login", "orgs"):
            if "/releases" in cu:
                return (f"GitHub 官方 Release ({parts[0]}/{parts[1]})", 5, host)
            return (f"GitHub 一手开源仓 ({parts[0]}/{parts[1]})", 5, host)
    if any(host == d or host.endswith("." + d) for d in OFFICIAL_DOMAINS):
        return (f"官方一手首发 ({host})", 5, host)
    if host == "news.ycombinator.com":
        return ("Hacker News 社区原帖", 2, host)
    if any(m in host for m in ("techcrunch.com", "theverge.com", "arstechnica.com", "wired.com", "venturebeat.com")):
        return (f"科技媒体报道 ({host})", 2, host)
    return (f"独立博客 / 一线原文 ({host})", 3, host)


def _is_gated_html(html_text: str) -> bool:
    head = (html_text or "")[:4500].lower()
    return any(m in head for m in GATE_MARKERS)


def _fetch_html(sess: requests.Session, url: str) -> tuple[str, str, str]:
    """礼貌只读拉取 HTML；遇到反爬/验证码诚实返回 gated，绝不尝试绕过。"""
    if not url or not url.startswith(("http://", "https://")):
        return ("skip", url, "")
    try:
        r = sess.get(url, timeout=7, allow_redirects=True)
        if r.status_code in (401, 403, 429, 451):
            return ("gated", r.url, "")
        if r.status_code >= 400:
            return ("error", r.url, "")
        ctype = (r.headers.get("Content-Type") or "").lower()
        if "html" not in ctype and "text" not in ctype and "xml" not in ctype:
            return ("non_html", r.url, "")
        r.encoding = r.apparent_encoding or r.encoding or "utf-8"
        txt = r.text[:300_000]
        if _is_gated_html(txt):
            return ("gated", r.url, "")
        return ("ok", r.url, txt)
    except Exception:
        return ("error", url, "")


def _parse_page_evidence(page_url: str, html_text: str) -> dict[str, Any]:
    soup = BeautifulSoup(html_text, "html.parser")
    page_title = (soup.title.get_text(" ", strip=True) if soup.title else "")[:180]
    author = ""
    for sel in (
        ("meta", {"name": "author"}),
        ("meta", {"property": "article:author"}),
        ("meta", {"name": "twitter:creator"}),
    ):
        tag = soup.find(*sel)
        if tag and tag.get("content"):
            cand = str(tag["content"]).strip()
            if not cand.startswith("http"):
                author = cand[:70]
                break

    og_img = ""
    og_tag = soup.find("meta", {"property": "og:image"}) or soup.find("meta", {"name": "twitter:image"})
    if og_tag and og_tag.get("content"):
        og_img = urljoin(page_url, str(og_tag["content"]).strip())

    for noise in soup.select("script, style, noscript, iframe, nav, footer, header, aside, form, svg"):
        noise.decompose()
    main = soup.find("article") or soup.find("main") or soup.body or soup

    # 1. 查找正文里引用的一手发源地链接
    _, cur_tier, cur_host = classify_url_tier(page_url)
    outbound_origins: list[tuple[int, str, str, str]] = []
    for a in main.find_all("a", href=True)[:90]:
        href = urljoin(page_url, str(a["href"]).strip())
        if not href.startswith(("http://", "https://")):
            continue
        otype, otier, ohost = classify_url_tier(href)
        if ohost and ohost != cur_host and otier > cur_tier and otier >= 4:
            anchor_txt = a.get_text(" ", strip=True)[:80]
            outbound_origins.append((otier, canonicalize_url(href), otype, anchor_txt))

    # 2. 提取直接人物引语 (blockquote + "said/wrote" + 中文“表示/指出”)
    quotes: list[dict[str, Any]] = []
    seen_q: set[str] = set()

    def push_q(speaker: str, role: str, qtxt: str, score: int) -> None:
        clean = re.sub(r"\s+", " ", qtxt or "").strip(" \"'“”‘’")
        if len(clean) < 26 or len(clean) > 460:
            return
        k = clean[:72].lower()
        if k in seen_q:
            return
        seen_q.add(k)
        quotes.append(
            {
                "speaker": (speaker or author or cur_host).strip()[:64],
                "role": role.strip()[:72],
                "quote_text": clean,
                "quote_url": page_url,
                "priority": score,
            }
        )

    for bq in main.find_all("blockquote")[:6]:
        btxt = bq.get_text(" ", strip=True)
        cite = bq.find("cite")
        spk = cite.get_text(" ", strip=True) if cite else (author or cur_host)
        push_q(spk, "原文直接引述 (Blockquote)", btxt, 32)

    re_post = re.compile(
        r'["“]([^"”]{26,340})["”][,.]?\s*(?:said|wrote|explained|noted|added|stated|told\s+\w+|warned|argued)\s+([A-Z][A-Za-z.\-\']+(?:\s+[A-Z][A-Za-z.\-\']+){0,3})'
    )
    re_pre = re.compile(
        r'([A-Z][A-Za-z.\-\']+(?:\s+[A-Z][A-Za-z.\-\']+){0,3})\s+(?:said|wrote|posted|announced|noted|explained|warned|argued)(?:\s+that)?[,:\s]+["“]([^"”]{26,340})["”]'
    )
    re_zh = re.compile(
        r'([\u4e00-\u9fa5A-Za-z0-9·\s]{2,22})(?:表示|称|指出|写道|强调|透露)[：:，,]?\s*[“"]([^”"]{18,300})[”"]'
    )

    paras: list[str] = []
    for p in main.find_all("p")[:40]:
        pt = p.get_text(" ", strip=True)
        if len(pt) < 32:
            continue
        paras.append(pt)
        for m in re_post.finditer(pt):
            push_q(m.group(2), "报道当事人直接原话", m.group(1), 40)
        for m in re_pre.finditer(pt):
            push_q(m.group(1), "报道当事人直接原话", m.group(2), 40)
        for m in re_zh.finditer(pt):
            push_q(m.group(1), "当事人直接表态", m.group(2), 40)

    if not quotes and paras and cur_tier >= 4:
        push_q(author or cur_host, "一手官方首发声明", " ".join(paras[:2])[:360], 26)

    # 3. 提取页面内高价值图表候选
    figures: list[str] = []
    for img in main.find_all("img")[:16]:
        src = str(img.get("src") or img.get("data-src") or "").strip()
        if not src or src.startswith("data:"):
            continue
        full = urljoin(page_url, src)
        low = full.lower()
        if full.startswith(("http://", "https://")) and not low.endswith((".svg", ".ico", ".gif")) and not any(
            b in low for b in BAD_IMG_HINTS
        ):
            figures.append(full)
    if og_img and not any(b in og_img.lower() for b in BAD_IMG_HINTS):
        figures.append(og_img)

    return {
        "page_title": page_title,
        "author": author,
        "prose": "\n\n".join(paras)[:4200],
        "outbound_origins": outbound_origins,
        "quotes": quotes,
        "figures": figures[:5],
    }


def _fetch_hn_thread_quotes(sess: requests.Session, hn_id: str, target_url: str, submitter: str = "") -> tuple[str, list[dict[str, Any]]]:
    resolved_id = (hn_id or "").strip()
    if not resolved_id and target_url:
        try:
            r = sess.get(
                "https://hn.algolia.com/api/v1/search",
                params={"query": target_url, "tags": "story", "hitsPerPage": 3},
                timeout=5,
            )
            if r.status_code == 200:
                cu = canonicalize_url(target_url)
                for h in (r.json().get("hits") or []):
                    if canonicalize_url(h.get("url") or "") == cu and int(h.get("num_comments") or 0) >= 2:
                        resolved_id = str(h.get("objectID") or "")
                        submitter = submitter or str(h.get("author") or "")
                        break
        except Exception:
            pass
    if not resolved_id:
        return ("", [])

    quotes: list[dict[str, Any]] = []
    try:
        st = sess.get(f"https://hacker-news.firebaseio.com/v0/item/{resolved_id}.json", timeout=5).json() or {}
        submitter = submitter or str(st.get("by") or "")
        for kid in (st.get("kids") or [])[:10]:
            if len(quotes) >= 3:
                break
            c = sess.get(f"https://hacker-news.firebaseio.com/v0/item/{kid}.json", timeout=4).json() or {}
            if c.get("deleted") or c.get("dead") or not c.get("text"):
                continue
            by = str(c.get("by") or "HN开发者")
            plain = BeautifulSoup(html_lib.unescape(str(c["text"])), "html.parser").get_text(" ", strip=True)
            plain = re.sub(r"\s+", " ", plain).strip()
            if len(plain) < 40:
                continue
            is_op = bool(submitter and by == submitter)
            role = "原作者/发布者亲自回帖 (HN OP)" if is_op else f"Hacker News 高赞评论（{len(c.get('kids') or [])} 条追评）"
            quotes.append(
                {
                    "speaker": f"@{by}",
                    "role": role,
                    "quote_text": plain[:400],
                    "quote_url": f"https://news.ycombinator.com/item?id={kid}",
                    "priority": 46 if is_op else (24 + len(c.get("kids") or []) * 3),
                }
            )
    except Exception:
        pass
    return (f"https://news.ycombinator.com/item?id={resolved_id}", quotes)


def trace_origin_and_quotes(ranked_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 04：对关注度总榜 #1 的 24h 新闻顺藤摸瓜找出一手发源地，并挖掘名人/当事人/一线开发者原话。"""
    item = ranked_pack.get("picked")
    if not item:
        return {
            "empty": True,
            "existing_db_count": ranked_pack.get("existing_db_count", 0),
            "reason": ranked_pack.get("rank_headline", "当前无通过红线与门槛的新增 24h 新动态"),
            "leaderboard_top10": ranked_pack.get("leaderboard_top10", []),
            "stats": ranked_pack.get("stats", {}),
        }

    sess = requests.Session()
    sess.headers.update({"User-Agent": USER_AGENT, "Accept-Language": "en-US,en;q=0.9,zh-CN;q=0.8"})

    discovery_url = str(item.get("url") or "").strip()
    disc_type, disc_tier, _ = classify_url_tier(discovery_url)

    # 初始发源地候选：若大佬原帖或 HF 论文已内嵌外部一手链接，优先记录
    embedded_url = str(item.get("embedded_origin_url") or "").strip()
    origin_url = discovery_url
    origin_type = disc_type
    origin_tier = disc_tier
    trace_chain = [f"发现源：{item.get('source_name')} ({discovery_url})"]

    if embedded_url and embedded_url != discovery_url:
        etype, etier, _ = classify_url_tier(embedded_url)
        if etier >= disc_tier or item.get("source_kind") == "vip_post":
            origin_url = embedded_url
            origin_type = etype
            origin_tier = etier
            trace_chain.append(f"原帖直引发源地：{etype} ({origin_url})")

    all_quotes: list[dict[str, Any]] = []
    figures: list[str] = []
    prose_blocks: list[str] = []

    # 1. 收录名人直发原话（若是名人源或官方发版声明）
    if item.get("vip_quote"):
        all_quotes.append(
            {
                "speaker": str(item.get("vip_speaker") or item.get("author") or item.get("source_name")),
                "role": str(item.get("vip_role") or "一手发布者"),
                "quote_text": str(item["vip_quote"]),
                "quote_url": discovery_url,
                "priority": 55,
            }
        )

    # 2. 访问发现页提取正文、外链发源地与文中直接引语
    st_disc, final_disc, html_disc = _fetch_html(sess, discovery_url)
    if st_disc == "ok" and html_disc:
        parsed_disc = _parse_page_evidence(final_disc, html_disc)
        if parsed_disc["prose"]:
            prose_blocks.append(parsed_disc["prose"])
        all_quotes.extend(parsed_disc["quotes"])
        figures.extend(parsed_disc["figures"])
        if origin_tier < 5 and parsed_disc["outbound_origins"]:
            parsed_disc["outbound_origins"].sort(key=lambda x: x[0], reverse=True)
            best_otier, best_ourl, best_otype, _ = parsed_disc["outbound_origins"][0]
            origin_url = best_ourl
            origin_type = best_otype
            origin_tier = best_otier
            trace_chain.append(f"穿透报道外链锁定一手发源地：{best_otype} ({origin_url})")

    # 3. 若穿透到了不同的一手发源地网页，再访问一手发源地抓一手声明与原图
    origin_fetch_status = st_disc
    if canonicalize_url(origin_url) != canonicalize_url(discovery_url):
        st_orig, final_orig, html_orig = _fetch_html(sess, origin_url)
        origin_fetch_status = st_orig
        if st_orig == "ok" and html_orig:
            origin_url = final_orig
            parsed_orig = _parse_page_evidence(final_orig, html_orig)
            if parsed_orig["prose"]:
                prose_blocks.insert(0, f"【一手发源地原文】\n{parsed_orig['prose']}")
            for q in parsed_orig["quotes"]:
                q["priority"] = int(q.get("priority", 30)) + 12
                all_quotes.append(q)
            figures = parsed_orig["figures"] + figures

    # 4. 反查或抓取 Hacker News 讨论串中的当事人回帖 / 最高赞技术点评
    hn_thread_url, hn_quotes = _fetch_hn_thread_quotes(
        sess,
        str(item.get("hn_id") or ""),
        origin_url if origin_url != discovery_url else discovery_url,
        str(item.get("author") or ""),
    )
    if hn_thread_url:
        item["discussion_url"] = hn_thread_url
    all_quotes.extend(hn_quotes)

    # 按优先级去重排序原话
    all_quotes.sort(key=lambda q: int(q.get("priority", 0)), reverse=True)
    dedup_quotes: list[dict[str, Any]] = []
    seen_qtxt: set[str] = set()
    for q in all_quotes:
        key = q["quote_text"][:64].lower()
        if key not in seen_qtxt:
            seen_qtxt.add(key)
            dedup_quotes.append(q)
        if len(dedup_quotes) >= 4:
            break

    # 若页面为纯摘要（如论文/摘要流）仍无引号引语，用作者署名+摘要首段建立署名原话证据
    if not dedup_quotes and (item.get("snippet") or prose_blocks):
        fallback_txt = (item.get("snippet") or prose_blocks[0])[:340]
        dedup_quotes.append(
            {
                "speaker": str(item.get("author") or item.get("source_name") or "一手作者"),
                "role": f"{origin_type} 署名作者/发布方",
                "quote_text": fallback_txt,
                "quote_url": origin_url,
                "priority": 18,
            }
        )

    lead_quote = dedup_quotes[0] if dedup_quotes else {}
    enriched = dict(item)
    enriched["discovery_url"] = discovery_url
    enriched["discovery_source_name"] = str(item.get("source_name") or "")
    enriched["origin_url"] = origin_url
    enriched["origin_type"] = origin_type
    enriched["origin_host"] = urlparse(origin_url).netloc.lower()
    enriched["origin_fetch_status"] = origin_fetch_status
    enriched["trace_chain"] = trace_chain
    enriched["quotes"] = dedup_quotes
    enriched["figure_urls"] = list(dict.fromkeys(figures))[:4]
    enriched["full_excerpt"] = "\n\n".join(prose_blocks)[:3800] or str(item.get("snippet") or "")

    return {
        "empty": False,
        "item": enriched,
        "origin_type": origin_type,
        "origin_url": origin_url,
        "discovery_url": discovery_url,
        "lead_speaker": f"{lead_quote.get('speaker', '—')}（{lead_quote.get('role', '')}）",
        "lead_quote_original": lead_quote.get("quote_text", ""),
        "quotes_found_count": len(dedup_quotes),
        "trace_chain": trace_chain,
        "leaderboard_top10": ranked_pack.get("leaderboard_top10", []),
        "existing_db_count": ranked_pack.get("existing_db_count", 0),
        "stats": ranked_pack.get("stats", {}),
    }
