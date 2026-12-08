"""Deep evidence harvesting toolkit for CF-Relay news-harvester.

Responsibilities:
- URL canonicalization, primary-source classification & outbound origin tracing
- 72-hour entity/token clustering (merging multi-source coverage of the same story)
- Clean article text extraction, attributed direct-quote mining ("who said what")
- Hacker News & GitHub API community/official quote extraction
- High-res figure/chart downloading + 3-tier headless webpage screenshots (Playwright -> Chrome/Edge/Chromium -> graceful fallback)
- Respectful anti-bot boundary: never attempts to bypass CAPTCHA/Cloudflare/login walls
"""

from __future__ import annotations

import hashlib
import html as html_lib
import io
import os
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any
from urllib.parse import parse_qsl, urlencode, urljoin, urlparse, urlunparse

import requests
from bs4 import BeautifulSoup
from PIL import Image, ImageStat

USER_AGENT = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 CF-Relay-Harvester/1.0"
)

TRACKING_PARAMS = {
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "ref", "source", "fbclid", "gclid", "mc_cid", "mc_eid", "spm", "si", "s",
}

OFFICIAL_DOMAINS = (
    "openai.com",
    "anthropic.com",
    "blog.google",
    "deepmind.google",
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
    "engineering.fb.com",
    "research.google",
    "microsoft.com",
    "aws.amazon.com",
    "apple.com",
    "machinelearning.apple.com",
)

STOP_WORDS = {
    "the", "and", "for", "with", "from", "that", "this", "into", "over", "under",
    "about", "after", "before", "your", "their", "have", "has", "will", "what",
    "when", "where", "which", "while", "how", "why", "new", "now", "more", "than",
    "its", "our", "out", "can", "are", "was", "were", "been", "being", "not",
    "but", "you", "they", "who", "all", "one", "two", "using", "via", "show",
    "introducing", "announcing", "launch", "launches", "releases", "release",
    "update", "blog", "post", "paper", "model", "models", "open", "source",
}

GATE_MARKERS = (
    "just a moment",
    "attention required",
    "verify you are human",
    "cf-browser-verification",
    "enable javascript and cookies to continue",
    "access denied",
    "please verify you are a human",
    "captcha",
    "log in to x",
    "sign in to x",
)

BAD_IMAGE_HINTS = (
    "shields.io", "badge", "avatar", "gravatar", "favicon", "logo",
    "icon", "sprite", "pixel", "tracker", "1x1", "doubleclick", "analytics",
    "emoji", "smiley", "profile_images", "author",
)


def _opt_env(name: str) -> str:
    val = (os.environ.get(name) or "").strip()
    return "" if val.lower() in ("", "none", "off", "null", "-") else val


def make_session() -> requests.Session:
    s = requests.Session()
    s.headers.update({"User-Agent": USER_AGENT, "Accept-Language": "en-US,en;q=0.9,zh-CN;q=0.8"})
    proxy = _opt_env("CF_HTTP_PROXY")
    if proxy:
        s.proxies.update({"http": proxy, "https": proxy})
    return s


def canonicalize_url(raw_url: str) -> str:
    raw = (raw_url or "").strip()
    if not raw:
        return ""
    try:
        p = urlparse(raw)
        if p.scheme not in ("http", "https") or not p.netloc:
            return raw
        scheme = "https"
        host = p.netloc.lower()
        if host.startswith("www."):
            host = host[4:]
        if host.endswith(":80") or host.endswith(":443"):
            host = host.rsplit(":", 1)[0]
        path = re.sub(r"/{2,}", "/", p.path or "/")
        if path != "/" and path.endswith("/"):
            path = path[:-1]
        kept_qs = [
            (k, v)
            for k, v in parse_qsl(p.query, keep_blank_values=False)
            if k.lower() not in TRACKING_PARAMS and not k.lower().startswith("utm_")
        ]
        kept_qs.sort()
        return urlunparse((scheme, host, path, "", urlencode(kept_qs), ""))
    except Exception:
        return raw


def classify_origin(url: str) -> tuple[str, int, str]:
    """Return (origin_type, priority_rank, canonical_key_or_host)."""
    cu = canonicalize_url(url)
    try:
        p = urlparse(cu)
        host = p.netloc.lower()
        path = p.path.strip("/")
    except Exception:
        return ("article", 2, "")

    if host == "github.com":
        parts = path.split("/")
        if len(parts) >= 2 and parts[0] not in ("topics", "trending", "explore", "search", "login", "orgs"):
            return ("github_repo", 4, f"github:{parts[0].lower()}/{parts[1].lower()}")
    if host in ("arxiv.org", "ar5iv.labs.arxiv.org"):
        m = re.search(r"(\d{4}\.\d{4,5})", path)
        if m:
            return ("arxiv_paper", 4, f"arxiv:{m.group(1)}")
    if host == "huggingface.co":
        m = re.search(r"papers/(\d{4}\.\d{4,5})", path)
        if m:
            return ("hf_paper", 4, f"arxiv:{m.group(1)}")
        return ("official_blog", 4, host)
    if any(host == d or host.endswith("." + d) for d in OFFICIAL_DOMAINS):
        return ("official_blog", 4, host)
    if host == "news.ycombinator.com":
        return ("community_post", 1, host)
    return ("article", 2, host)


def extract_entity_tokens(title: str, url: str = "") -> list[str]:
    tokens: set[str] = set()
    _, _, origin_key = classify_origin(url)
    if origin_key.startswith(("github:", "arxiv:")):
        tokens.add(origin_key)
    text = (title or "").lower()
    # Technical identifiers, product names, versions (e.g. gpt-5, qwen3, llama-4, v2.1)
    for tok in re.findall(r"[a-z][a-z0-9._-]{2,24}", text):
        clean = tok.strip("._-")
        if len(clean) >= 3 and clean not in STOP_WORDS:
            tokens.add(clean)
    # Chinese character bigrams
    for seg in re.findall(r"[\u4e00-\u9fa5]{2,}", text):
        if len(seg) <= 4:
            tokens.add(seg)
        else:
            for i in range(len(seg) - 1):
                tokens.add(seg[i : i + 2])
    return sorted(tokens)[:32]


def token_similarity(a: list[str], b: list[str]) -> float:
    sa, sb = set(a), set(b)
    if not sa or not sb:
        return 0.0
    # Instant match on identical GitHub repo or arXiv ID
    for tok in sa & sb:
        if tok.startswith(("github:", "arxiv:")):
            return 1.0
    inter = len(sa & sb)
    union = len(sa | sb)
    return inter / union if union else 0.0


def is_gated_page(html_text: str, page_title: str = "") -> bool:
    sample = f"{page_title}\n{html_text[:4000]}".lower()
    return any(marker in sample for marker in GATE_MARKERS)


def fetch_page_html(
    session: requests.Session,
    url: str,
    timeout: int = 12,
) -> tuple[str, str, str]:
    """Return (status, final_url, html_text). status in {'ok', 'gated', 'error'}."""
    try:
        resp = session.get(url, timeout=timeout, allow_redirects=True)
        if resp.status_code in (401, 403, 429, 451):
            return ("gated", resp.url, "")
        if resp.status_code >= 400:
            return ("error", resp.url, "")
        ctype = (resp.headers.get("content-type") or "").lower()
        if "html" not in ctype and "xml" not in ctype and "text" not in ctype:
            return ("error", resp.url, "")
        resp.encoding = resp.apparent_encoding or resp.encoding or "utf-8"
        text = resp.text[:400_000]
        if is_gated_page(text):
            return ("gated", resp.url, "")
        return ("ok", resp.url, text)
    except Exception:
        return ("error", url, "")


def extract_article_bundle(page_url: str, html_text: str) -> dict[str, Any]:
    """Extract clean prose, author, outbound primary links, direct quotes, and candidate figures."""
    soup = BeautifulSoup(html_text, "html.parser")
    page_title = (soup.title.get_text(" ", strip=True) if soup.title else "")[:200]
    author = ""
    for meta_sel in (
        ("meta", {"name": "author"}),
        ("meta", {"property": "article:author"}),
        ("meta", {"name": "twitter:creator"}),
    ):
        tag = soup.find(*meta_sel)
        if tag and tag.get("content"):
            author = str(tag["content"]).strip()[:80]
            break

    og_image = ""
    og_tag = soup.find("meta", {"property": "og:image"}) or soup.find("meta", {"name": "twitter:image"})
    if og_tag and og_tag.get("content"):
        og_image = urljoin(page_url, str(og_tag["content"]).strip())

    # Remove non-content chrome before inspecting body
    for noise in soup.select("script, style, noscript, iframe, nav, footer, header, aside, form, svg"):
        noise.decompose()

    main = soup.find("article") or soup.find("main") or soup.body or soup

    # 1. Trace stronger primary origin links cited inside body (GitHub / arXiv / HuggingFace / official labs)
    traced_primary = ""
    traced_type = ""
    cur_type, cur_rank, _ = classify_origin(page_url)
    if cur_rank < 4:
        for a in main.find_all("a", href=True)[:80]:
            href = urljoin(page_url, str(a["href"]).strip())
            if not href.startswith(("http://", "https://")):
                continue
            otype, orank, okey = classify_origin(href)
            if orank >= 4 and (otype in ("github_repo", "arxiv_paper", "hf_paper") or okey in OFFICIAL_DOMAINS):
                traced_primary = canonicalize_url(href)
                traced_type = otype
                break

    # 2. Extract attributed direct quotes
    quotes: list[dict[str, Any]] = []
    seen_q: set[str] = set()

    def add_quote(speaker: str, role: str, text: str, score: int = 10) -> None:
        clean = " ".join(text.split()).strip(" \"'“”‘’")
        if len(clean) < 24 or len(clean) > 480:
            return
        key = clean[:80].lower()
        if key in seen_q:
            return
        seen_q.add(key)
        quotes.append({
            "speaker": speaker.strip()[:70] or (author or urlparse(page_url).netloc),
            "role_or_channel": role.strip()[:70],
            "quote_text": clean,
            "permalink": page_url,
            "score": score,
        })

    # 2a. Blockquotes
    for bq in main.find_all("blockquote")[:8]:
        txt = bq.get_text(" ", strip=True)
        cite = bq.find("cite")
        speaker = cite.get_text(" ", strip=True) if cite else (author or urlparse(page_url).netloc)
        if cite:
            txt = txt.replace(speaker, "").strip(" —–-")
        add_quote(speaker, "一手原文引用", txt, score=25)

    # 2b. Paragraphs: clean prose + direct-speech regex extraction
    paragraphs: list[str] = []
    p_en_post = re.compile(
        r'["“]([^"”]{28,340})["”][,.]?\s*(?:said|wrote|explained|noted|added|stated|told\s+\w+)\s+([A-Z][A-Za-z.\-\']+(?:\s+[A-Z][A-Za-z.\-\']+){0,3})'
    )
    p_en_pre = re.compile(
        r'([A-Z][A-Za-z.\-\']+(?:\s+[A-Z][A-Za-z.\-\']+){0,2})\s+(?:said|wrote|posted|announced|noted|explained)(?:\s+that)?[,:\s]+["“]([^"”]{28,340})["”]'
    )
    p_zh = re.compile(
        r'([\u4e00-\u9fa5A-Za-z0-9·]{2,18})(?:表示|称|说|指出|写道|透露)[：:，,]?\s*“([^”]{18,300})”'
    )
    for p in main.find_all("p")[:40]:
        ptxt = p.get_text(" ", strip=True)
        if len(ptxt) < 35:
            continue
        paragraphs.append(ptxt)
        for m in p_en_post.finditer(ptxt):
            add_quote(m.group(2), "文中直接引语", m.group(1), score=30)
        for m in p_en_pre.finditer(ptxt):
            add_quote(m.group(1), "文中直接引语", m.group(2), score=30)
        for m in p_zh.finditer(ptxt):
            add_quote(m.group(1), "文中直接引语", m.group(2), score=30)

    # If this is an official announcement and no explicit quotation marks appeared, keep lead statement as official quote
    if not quotes and paragraphs and cur_rank >= 4:
        lead = " ".join(paragraphs[:2])[:380]
        add_quote(author or urlparse(page_url).netloc, "官方原文声明", lead, score=20)

    # 3. Candidate high-resolution figures/charts inside article
    fig_candidates: list[dict[str, str]] = []
    seen_img: set[str] = set()

    def add_img(img_url: str, caption: str, kind: str) -> None:
        full = urljoin(page_url, img_url.strip())
        if not full.startswith(("http://", "https://")):
            return
        low = full.lower()
        if low in seen_img or low.endswith((".svg", ".ico", ".gif")) or any(b in low for b in BAD_IMAGE_HINTS):
            return
        seen_img.add(low)
        fig_candidates.append({"url": full, "caption": caption[:200], "kind": kind})

    for img in main.find_all("img")[:25]:
        src = img.get("src") or img.get("data-src") or img.get("data-original") or ""
        if not src or str(src).startswith("data:"):
            continue
        alt = str(img.get("alt") or "").strip()
        fig_parent = img.find_parent("figure")
        cap = ""
        if fig_parent:
            fc = fig_parent.find("figcaption")
            if fc:
                cap = fc.get_text(" ", strip=True)
        add_img(str(src), cap or alt or page_title, "figure")

    if og_image:
        add_img(og_image, f"{page_title}（官方头图）", "og")

    clean_text = "\n\n".join(paragraphs)[:6000]
    return {
        "page_title": page_title,
        "author": author,
        "clean_text": clean_text,
        "traced_primary_url": traced_primary,
        "traced_primary_type": traced_type,
        "quotes": quotes[:6],
        "fig_candidates": fig_candidates[:8],
    }


def harvest_github_evidence(
    session: requests.Session,
    repo_url: str,
    github_token: str = "",
) -> dict[str, Any]:
    """Pull exact repo metrics, owner statement, latest release notes quote, and README visual URLs."""
    m = re.match(r"^https?://(?:www\.)?github\.com/([^/]+)/([^/?#]+)", repo_url.strip())
    if not m:
        return {}
    owner, repo = m.group(1), m.group(2).removesuffix(".git")
    headers = {"Accept": "application/vnd.github+json"}
    if github_token.strip():
        headers["Authorization"] = f"Bearer {github_token.strip()}"

    out: dict[str, Any] = {"repo": f"{owner}/{repo}", "quotes": [], "fig_candidates": [], "metrics": {}}
    try:
        r = session.get(f"https://api.github.com/repos/{owner}/{repo}", headers=headers, timeout=10)
        if r.status_code == 200:
            data = r.json()
            stars = int(data.get("stargazers_count") or 0)
            forks = int(data.get("forks_count") or 0)
            desc = (data.get("description") or "").strip()
            lang = (data.get("language") or "").strip()
            out["metrics"] = {"stars": stars, "forks": forks, "language": lang}
            if desc:
                out["quotes"].append({
                    "speaker": f"{owner}/{repo}",
                    "role_or_channel": f"GitHub 开源项目简介（★{stars}）",
                    "quote_text": desc,
                    "permalink": f"https://github.com/{owner}/{repo}",
                    "score": min(100, 30 + stars // 500),
                })
            # Official GitHub OpenGraph social preview image is always crisp 1280x640!
            out["fig_candidates"].append({
                "url": f"https://opengraph.githubassets.com/1/{owner}/{repo}",
                "caption": f"GitHub 仓库卡片：{owner}/{repo}（★{stars}）",
                "kind": "og",
            })
    except Exception:
        pass

    try:
        rel = session.get(f"https://api.github.com/repos/{owner}/{repo}/releases/latest", headers=headers, timeout=10)
        if rel.status_code == 200:
            rdata = rel.json()
            tag = (rdata.get("tag_name") or "").strip()
            author = ((rdata.get("author") or {}).get("login") or owner).strip()
            body = re.sub(r"[#*`>\[\]]+", " ", (rdata.get("body") or ""))
            body = " ".join(body.split())[:360]
            if body and len(body) >= 25:
                out["quotes"].append({
                    "speaker": author,
                    "role_or_channel": f"GitHub Release {tag}",
                    "quote_text": body,
                    "permalink": rdata.get("html_url") or f"https://github.com/{owner}/{repo}/releases",
                    "score": 45,
                })
    except Exception:
        pass
    return out


def harvest_hn_quotes(
    session: requests.Session,
    hn_id: str = "",
    story_url: str = "",
    max_quotes: int = 4,
) -> tuple[str, list[dict[str, Any]]]:
    """Fetch top-level high-signal Hacker News developer comments for a story."""
    resolved_hn_id = (hn_id or "").strip()
    if not resolved_hn_id and story_url:
        # Discover matching HN discussion thread via public Algolia HN Search API
        try:
            r = session.get(
                "https://hn.algolia.com/api/v1/search",
                params={"query": story_url, "tags": "story", "hitsPerPage": 3},
                timeout=8,
            )
            if r.status_code == 200:
                hits = r.json().get("hits") or []
                cu = canonicalize_url(story_url)
                for h in hits:
                    if canonicalize_url(h.get("url") or "") == cu and int(h.get("num_comments") or 0) >= 3:
                        resolved_hn_id = str(h.get("objectID") or "")
                        break
        except Exception:
            pass

    if not resolved_hn_id:
        return ("", [])

    quotes: list[dict[str, Any]] = []
    try:
        story = session.get(
            f"https://hacker-news.firebaseio.com/v0/item/{resolved_hn_id}.json", timeout=8
        ).json()
        kids = (story or {}).get("kids") or []
        for kid in kids[:12]:
            if len(quotes) >= max_quotes:
                break
            try:
                c = session.get(
                    f"https://hacker-news.firebaseio.com/v0/item/{kid}.json", timeout=6
                ).json()
                if not c or c.get("deleted") or c.get("dead") or not c.get("text"):
                    continue
                author = str(c.get("by") or "HN用户")
                raw_html = html_lib.unescape(str(c["text"]))
                plain = BeautifulSoup(raw_html, "html.parser").get_text(" ", strip=True)
                plain = " ".join(plain.split())
                if len(plain) < 45:
                    continue
                reply_cnt = len(c.get("kids") or [])
                quotes.append({
                    "speaker": f"@{author}",
                    "role_or_channel": "Hacker News 一线评论",
                    "quote_text": plain[:420],
                    "permalink": f"https://news.ycombinator.com/item?id={kid}",
                    "score": 20 + reply_cnt * 5,
                })
            except Exception:
                continue
    except Exception:
        pass
    return (resolved_hn_id, quotes)


def download_verified_figure(
    session: requests.Session,
    img_url: str,
    dest_dir: Path,
    stem: str,
) -> dict[str, Any] | None:
    """Download image, verify real dimensions >= 360x200 via Pillow, and return asset metadata."""
    try:
        resp = session.get(img_url, timeout=12, stream=True)
        if resp.status_code != 200:
            return None
        raw = resp.raw.read(6 * 1024 * 1024 + 1, decode_content=True)
        if not raw or len(raw) > 6 * 1024 * 1024:
            return None
        img = Image.open(io.BytesIO(raw))
        w, h = img.size
        if w < 360 or h < 200:
            return None
        # Reject extreme banner/line strips
        ratio = max(w / max(h, 1), h / max(w, 1))
        if ratio > 5.5:
            return None
        digest = hashlib.sha256(raw).hexdigest()
        dest_dir.mkdir(parents=True, exist_ok=True)
        out_path = dest_dir / f"{stem}_{digest[:10]}.png"
        if not out_path.exists():
            img.convert("RGB").save(out_path, format="PNG", optimize=True)
        return {
            "hash": digest,
            "path": out_path,
            "width": w,
            "height": h,
        }
    except Exception:
        return None


def find_headless_browser() -> str | None:
    env_bin = _opt_env("CF_BROWSER_BIN")
    if env_bin and Path(env_bin).is_file():
        return env_bin
    for name in ("chromium", "chromium-browser", "google-chrome", "chrome", "msedge"):
        found = shutil.which(name)
        if found:
            return found
    win_candidates = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    for p in win_candidates:
        if Path(p).is_file():
            return p
    return None


def _verify_screenshot_png(png_path: Path) -> tuple[int, int, str] | None:
    if not png_path.is_file() or png_path.stat().st_size < 4096:
        return None
    try:
        raw = png_path.read_bytes()
        img = Image.open(io.BytesIO(raw)).convert("RGB")
        w, h = img.size
        if w < 640 or h < 360:
            return None
        stat = ImageStat.Stat(img)
        # Reject blank white/black canvases (stddev near 0 across all channels)
        if max(stat.stddev) < 4.5:
            return None
        return (w, h, hashlib.sha256(raw).hexdigest())
    except Exception:
        return None


def capture_webpage_screenshot(url: str, dest_png: Path, timeout_secs: int = 20) -> dict[str, Any]:
    """3-tier real webpage screenshotter: Playwright -> Chrome/Edge/Chromium CLI -> graceful skip."""
    dest_png.parent.mkdir(parents=True, exist_ok=True)

    # Tier 1: Playwright (if installed)
    try:
        from playwright.sync_api import sync_playwright  # type: ignore

        with sync_playwright() as p:
            browser = p.chromium.launch(headless=True, args=["--no-sandbox", "--disable-gpu"])
            try:
                page = browser.new_page(viewport={"width": 1280, "height": 720}, user_agent=USER_AGENT)
                page.goto(url, wait_until="domcontentloaded", timeout=timeout_secs * 1000)
                page.wait_for_timeout(1200)
                title = page.title() or ""
                body_head = page.evaluate("() => (document.body?.innerText || '').slice(0, 1200)")
                if is_gated_page(str(body_head), title):
                    return {"status": "gated_skipped", "engine": "playwright"}
                # Hide common cookie consent banners without touching main content
                page.add_style_tag(
                    content="[id*='cookie' i],[class*='cookie' i],[id*='consent' i],[class*='consent' i]{display:none!important;}"
                )
                page.screenshot(path=str(dest_png), full_page=False)
            finally:
                browser.close()
        verified = _verify_screenshot_png(dest_png)
        if verified:
            w, h, digest = verified
            return {"status": "ok", "engine": "playwright", "width": w, "height": h, "hash": digest}
        dest_png.unlink(missing_ok=True)
    except ImportError:
        pass
    except Exception:
        dest_png.unlink(missing_ok=True)

    # Tier 2: Local Chrome / Edge / Chromium headless CLI
    browser_bin = find_headless_browser()
    if not browser_bin:
        return {"status": "no_browser", "engine": "none"}

    tmp_profile = tempfile.mkdtemp(prefix="cf-shot-", dir=str(dest_png.parent))
    try:
        child_env = os.environ.copy()
        child_env.setdefault("TEMP", tmp_profile)
        child_env.setdefault("TMP", tmp_profile)
        child_env.setdefault("LOCALAPPDATA", tmp_profile)
        cmd = [
            browser_bin,
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-extensions",
            "--disable-background-networking",
            "--hide-scrollbars",
            "--mute-audio",
            "--window-size=1280,720",
            "--virtual-time-budget=6500",
            f"--user-data-dir={tmp_profile}",
            f"--screenshot={dest_png}",
        ]
        proxy = _opt_env("CF_HTTP_PROXY")
        if proxy:
            cmd.append(f"--proxy-server={proxy}")
        cmd.append(url)
        creationflags = 0x08000000 if os.name == "nt" else 0
        subprocess.run(
            cmd,
            env=child_env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=timeout_secs,
            check=False,
            creationflags=creationflags,
        )
        verified = _verify_screenshot_png(dest_png)
        if verified:
            w, h, digest = verified
            return {
                "status": "ok",
                "engine": Path(browser_bin).name,
                "width": w,
                "height": h,
                "hash": digest,
            }
        dest_png.unlink(missing_ok=True)
        return {"status": "capture_failed", "engine": Path(browser_bin).name}
    except Exception:
        dest_png.unlink(missing_ok=True)
        return {"status": "capture_timeout", "engine": Path(browser_bin).name}
    finally:
        shutil.rmtree(tmp_profile, ignore_errors=True)


def prune_old_evidence_files(conn: Any, evidence_dir: Path, keep_days: int = 30) -> int:
    """Protect 50G VPS disk: prune unused evidence image files older than `keep_days`, keep SQLite text forever."""
    cutoff = int(time.time()) - keep_days * 86400
    rows = conn.execute(
        """
        SELECT a.id, a.local_rel_path
        FROM evidence_assets a
        JOIN story_clusters c ON c.cluster_id = a.cluster_id
        WHERE a.created_at < ? AND (c.used_in_video IS NULL OR c.used_in_video = '')
          AND c.editorial_flag != 'pinned'
        """,
        (cutoff,),
    ).fetchall()
    removed = 0
    for row in rows:
        p = evidence_dir / row["local_rel_path"]
        try:
            if p.is_file():
                p.unlink()
                removed += 1
        except OSError:
            pass
    return removed
