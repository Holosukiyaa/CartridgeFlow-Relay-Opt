"""Room 05 · 无头浏览器 CDP 净版实拍一手网页证据截图（自动折叠广告位与 Cookie 弹窗，零留白黑框）+ Decision 2 视觉验真。

铁律：
1. 通过本机无头 Chrome/Edge 的 CDP 协议（`CREATE_NO_WINDOW` 后台静默无弹窗）：
   - 在网络层直接拦截 `doubleclick / googlesyndication / taboola / criteo` 等慢速广告追踪脚本（提速 2 倍）；
   - 在页面渲染完后注入 **净版去广告样式 + `Advertisement` 占位框祖先自动折叠脚本**，彻底消灭外媒顶栏/正文里灰扑扑的空白「Advertisement」大框与 Cookie 遮挡条，让新闻主图、标题和导语第一段直接顶满画面！
2. 严守反爬合规红线：若检出反爬/验证码拦截页（`gated`），绝不强闯，诚实改拍公开可达的报道/讨论佐证页。
3. 顶部拼接 48px 取证水印栏（真实访问 URL + 发布距今小时数 + 精确取证时间），并由 `Gemini Decision 2` 多模态看图检验视觉红线。
"""

from __future__ import annotations

import asyncio
import base64
import concurrent.futures
import datetime as dt
import io
import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

import aiohttp
import requests
from PIL import Image, ImageDraw, ImageFont, ImageStat

from rooms.decision_client import audit_screenshot_with_decision2
from rooms.room02_redline import canonicalize_url

ROOT_DIR = Path(__file__).resolve().parent.parent
REDLINES_PATH = ROOT_DIR / "config" / "redlines" / "redline_rules.json"
OUT_DIR = ROOT_DIR / "out"
PROFILES_ROOT = ROOT_DIR / "data" / "_browser_profiles"

BROWSER_CANDS = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]

FONT_CANDS = [
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
]

BLOCKED_AD_URLS = [
    "*doubleclick.net*", "*googlesyndication.com*", "*googletagmanager.com*",
    "*google-analytics.com*", "*rubiconproject.com*", "*criteo.com*",
    "*taboola.com*", "*outbrain.com*", "*amazon-adsystem.com*",
    "*adnxs.com*", "*moatads.com*", "*adsafeprotected.com*",
    "*tinypass.com*", "*piano.io*", "*onetrust.com*", "*cookielaw.org*",
]

AD_SLOT_COLLAPSE_JS = r"""
(() => {
  const css = `
    .ad-unit, .ad-slot, .ad-wrapper, .ad-container, .ad-banner, .ad-leaderboard, .ad-placeholder,
    .wp-block-tc-ads-ad-slot, [class*="tc-ads" i], [class*="ad-slot" i], [class*="ad-unit" i],
    [class*="ad_unit" i], [class*="ad-wrapper" i], [class*="ad_wrapper" i], [class*="leaderboard-ad" i],
    [class*="ad-zone" i], [class*="ad-box" i], [class*="advert" i]:not(article):not(main):not(body),
    [data-ad-unit], [data-ad-slot], [data-ad], [data-google-query-id], [data-testid*="ad-" i],
    [id^="div-gpt-ad" i], [id^="google_ads" i], .duet--ad, [class*="duet--ad" i],
    ins.adsbygoogle, iframe[src*="safeframe"], iframe[id*="google_ads" i],
    aside[aria-label*="advertisement" i], [aria-label="Advertisement" i], [aria-label="Sponsored" i],
    #onetrust-consent-sdk, [id*="sp_message_container" i], [class*="cookie-banner" i],
    [class*="consent-banner" i], [class*="gdpr-banner" i], [class*="paywall-banner" i] {
      display: none !important;
      height: 0 !important;
      min-height: 0 !important;
      max-height: 0 !important;
      margin: 0 !important;
      padding: 0 !important;
      border: 0 !important;
      overflow: hidden !important;
    }
  `;
  let style = document.getElementById('__cf_ad_clean');
  if (!style) {
    style = document.createElement('style');
    style.id = '__cf_ad_clean';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }

  const AD_LABELS = new Set([
    'advertisement', 'advertising', 'sponsored', 'ad', 'ads',
    '广告', '赞助内容', 'paid content', 'promoted'
  ]);
  const all = Array.from(document.querySelectorAll('div, section, aside, span, p, figure'));
  let collapsed = 0;
  for (const el of all) {
    if (!el.isConnected) continue;
    const txt = (el.innerText || el.textContent || '').trim().toLowerCase();
    if (AD_LABELS.has(txt)) {
      let target = el;
      let cur = el.parentElement;
      while (cur && cur !== document.body && cur !== document.documentElement) {
        if (cur.querySelector('h1, article, main, nav, header')) break;
        const curTxt = (cur.innerText || '').trim();
        if (curTxt.length > 48) break;
        const rect = cur.getBoundingClientRect();
        if (rect.height > 720) break;
        target = cur;
        cur = cur.parentElement;
      }
      target.style.setProperty('display', 'none', 'important');
      target.style.setProperty('height', '0px', 'important');
      target.style.setProperty('min-height', '0px', 'important');
      target.style.setProperty('margin', '0px', 'important');
      target.style.setProperty('padding', '0px', 'important');
      collapsed++;
    }
  }

  // 折叠 <h1> 上方残留的纯空白广告占位条（无标题/无正文/无图片，高度 >= 85px）
  const h1 = document.querySelector('h1');
  const h1Top = h1 ? h1.getBoundingClientRect().top : 560;
  for (const box of Array.from(document.querySelectorAll('div, section, aside'))) {
    if (!box.isConnected || box.querySelector('h1, article, main, nav, header, img, video, svg, canvas')) continue;
    const r = box.getBoundingClientRect();
    if (r.top >= 0 && r.bottom <= h1Top + 12 && r.height >= 85 && r.width >= 280) {
      const t = (box.innerText || '').trim().toLowerCase();
      if (t.length === 0 || AD_LABELS.has(t)) {
        box.style.setProperty('display', 'none', 'important');
        collapsed++;
      }
    }
  }

  for (const img of Array.from(document.querySelectorAll('img[loading="lazy"]')).slice(0, 8)) {
    img.loading = 'eager';
  }
  return { collapsed };
})();
"""


def _find_browser() -> str | None:
    for name in ("chrome", "google-chrome", "msedge", "chromium"):
        w = shutil.which(name)
        if w and os.path.isfile(w):
            return w
    for p in BROWSER_CANDS:
        if os.path.isfile(p):
            return p
    return None


def _load_font(size: int) -> Any:
    for p in FONT_CANDS:
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _stamp_forensic_bar(png_path: Path, badge_text: str, target_url: str, age_hours: float) -> bool:
    """在真实网页截图上方拼接 48px 取证信息头（不遮挡网页首屏 1 像素）。"""
    if not png_path.is_file() or png_path.stat().st_size < 4096:
        return False
    try:
        raw = png_path.read_bytes()
        web_img = Image.open(io.BytesIO(raw)).convert("RGB")
        w, h = web_img.size
        if w < 600 or h < 360:
            return False
        stat = ImageStat.Stat(web_img)
        if max(stat.stddev) < 4.0:
            return False

        bar_h = 48
        canvas = Image.new("RGB", (w, h + bar_h), (24, 25, 34))
        canvas.paste(web_img, (0, bar_h))
        draw = ImageDraw.Draw(canvas)

        f_bold = _load_font(17)
        f_meta = _load_font(15)

        bb = draw.textbbox((0, 0), badge_text, font=f_bold)
        bw = (bb[2] - bb[0]) + 22
        draw.rounded_rectangle([14, 10, 14 + bw, 38], radius=7, fill=(32, 118, 80))
        draw.text((25, 13), badge_text, font=f_bold, fill=(255, 255, 255))

        now_str = dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        right_txt = f"发布于 {age_hours:.1f}h 前  ·  实拍取证 {now_str}"
        rb = draw.textbbox((0, 0), right_txt, font=f_meta)
        rw = rb[2] - rb[0]
        draw.text((w - rw - 16, 14), right_txt, font=f_meta, fill=(178, 184, 204))

        avail_url_w = max(180, w - (14 + bw + 18) - rw - 36)
        disp_url = target_url
        while len(disp_url) > 24 and draw.textbbox((0, 0), disp_url, font=f_meta)[2] > avail_url_w:
            disp_url = disp_url[:-4] + "…"
        draw.text((14 + bw + 14, 14), disp_url, font=f_meta, fill=(235, 237, 245))
        draw.line([(0, bar_h - 1), (w, bar_h - 1)], fill=(64, 68, 90), width=1)

        canvas.save(str(png_path), format="PNG", optimize=True)
        return True
    except Exception:
        return False


async def _cdp_capture_adfree(browser_bin: str, url: str, dest_png: Path, prof_dir: str, timeout_secs: int) -> bool:
    child_env = os.environ.copy()
    child_env["TEMP"] = prof_dir
    child_env["TMP"] = prof_dir
    child_env["LOCALAPPDATA"] = prof_dir
    proc = subprocess.Popen(
        [
            browser_bin,
            "--headless=new",
            "--disable-gpu",
            "--no-first-run",
            "--no-default-browser-check",
            "--hide-scrollbars",
            "--mute-audio",
            "--window-size=1360,880",
            "--remote-debugging-port=0",
            f"--user-data-dir={prof_dir}",
            "about:blank",
        ],
        env=child_env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        creationflags=0x08000000 if os.name == "nt" else 0,
    )
    try:
        port_file = Path(prof_dir) / "DevToolsActivePort"
        for _ in range(40):
            if port_file.is_file() and port_file.stat().st_size > 0:
                break
            await asyncio.sleep(0.08)
        if not port_file.is_file():
            return False
        port = int(port_file.read_text(encoding="utf-8").splitlines()[0].strip())

        client_timeout = aiohttp.ClientTimeout(total=timeout_secs)
        async with aiohttp.ClientSession(timeout=client_timeout) as sess:
            page_ws = ""
            for _ in range(15):
                try:
                    async with sess.get(f"http://127.0.0.1:{port}/json/list") as r:
                        targets = await r.json()
                    hit = next((t.get("webSocketDebuggerUrl") for t in targets if t.get("type") == "page"), "")
                    if hit:
                        page_ws = hit
                        break
                except Exception:
                    pass
                await asyncio.sleep(0.1)
            if not page_ws:
                return False

            async with sess.ws_connect(page_ws, max_msg_size=32 * 1024 * 1024) as ws:
                msg_id = 0

                async def cdp(method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
                    nonlocal msg_id
                    msg_id += 1
                    cid = msg_id
                    await ws.send_json({"id": cid, "method": method, "params": params or {}})
                    while True:
                        msg = await ws.receive(timeout=10)
                        if msg.type != aiohttp.WSMsgType.TEXT:
                            raise RuntimeError(f"ws_closed:{msg.type}")
                        data = json.loads(msg.data)
                        if data.get("id") == cid:
                            return data.get("result") or {}

                await cdp("Page.enable")
                await cdp("Network.enable")
                await cdp("Network.setBlockedURLs", {"urls": BLOCKED_AD_URLS})
                await cdp(
                    "Emulation.setDeviceMetricsOverride",
                    {"width": 1360, "height": 880, "deviceScaleFactor": 1, "mobile": False},
                )
                await cdp("Page.addScriptToEvaluateOnNewDocument", {"source": AD_SLOT_COLLAPSE_JS})
                await cdp("Page.navigate", {"url": url})

                load_deadline = time.time() + min(6.0, timeout_secs * 0.55)
                while time.time() < load_deadline:
                    try:
                        msg = await ws.receive(timeout=max(0.2, load_deadline - time.time()))
                        if msg.type == aiohttp.WSMsgType.TEXT:
                            ev = json.loads(msg.data)
                            if ev.get("method") == "Page.loadEventFired":
                                break
                    except asyncio.TimeoutError:
                        break

                await asyncio.sleep(0.45)
                await cdp("Runtime.evaluate", {"expression": AD_SLOT_COLLAPSE_JS, "returnByValue": True})
                await asyncio.sleep(0.22)
                shot = await cdp("Page.captureScreenshot", {"format": "png"})
                b64 = shot.get("data") or ""
                if not b64:
                    return False
                dest_png.write_bytes(base64.b64decode(b64))
                return True
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except Exception:
            proc.kill()


def _capture_single_url(
    browser_bin: str,
    url: str,
    dest_png: Path,
    badge_text: str,
    age_hours: float,
    timeout_secs: int = 16,
) -> dict[str, Any]:
    if not url or not url.startswith(("http://", "https://")):
        return {"ok": False, "reason": "empty_url", "url": url}

    PROFILES_ROOT.mkdir(parents=True, exist_ok=True)
    dest_png.parent.mkdir(parents=True, exist_ok=True)
    prof_dir = tempfile.mkdtemp(prefix="shot-", dir=str(PROFILES_ROOT))
    try:
        # 优先使用 CDP 净版截图引擎（彻底折叠广告位占位框与 Cookie 弹窗）
        cdp_ok = False
        try:
            cdp_ok = asyncio.run(_cdp_capture_adfree(browser_bin, url, dest_png, prof_dir, timeout_secs))
        except Exception:
            cdp_ok = False

        # 若 CDP 偶发未连接成功，回退 CLI 直出兜底
        if not cdp_ok or not dest_png.is_file():
            child_env = os.environ.copy()
            child_env["TEMP"] = prof_dir
            child_env["TMP"] = prof_dir
            child_env["LOCALAPPDATA"] = prof_dir
            cmd = [
                browser_bin,
                "--headless=new",
                "--disable-gpu",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--hide-scrollbars",
                "--mute-audio",
                "--window-size=1360,880",
                "--timeout=7500",
                f"--user-data-dir={prof_dir}",
                f"--screenshot={dest_png}",
                url,
            ]
            subprocess.run(
                cmd,
                env=child_env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                timeout=timeout_secs,
                check=False,
                creationflags=0x08000000 if os.name == "nt" else 0,
            )

        if _stamp_forensic_bar(dest_png, badge_text, url, age_hours):
            return {
                "ok": True,
                "path": str(dest_png),
                "url": url,
                "engine": f"{Path(browser_bin).name}+cdp-adfree" if cdp_ok else Path(browser_bin).name,
            }
        dest_png.unlink(missing_ok=True)
        return {"ok": False, "reason": "blank_or_failed", "url": url}
    except Exception as e:
        dest_png.unlink(missing_ok=True)
        return {"ok": False, "reason": f"timeout_or_err:{str(e)[:48]}", "url": url}
    finally:
        shutil.rmtree(prof_dir, ignore_errors=True)


def _download_origin_figure(url: str, dest_png: Path, age_hours: float, origin_url: str) -> dict[str, Any]:
    try:
        r = requests.get(
            url,
            headers={"User-Agent": "Mozilla/5.0 CartridgeFlow-FigureFetcher/2.0"},
            timeout=7,
        )
        if r.status_code != 200 or len(r.content) < 4096 or len(r.content) > 6 * 1024 * 1024:
            return {"ok": False, "reason": "http_or_size"}
        img = Image.open(io.BytesIO(r.content)).convert("RGB")
        w, h = img.size
        if w < 420 or h < 220 or max(w / max(1, h), h / max(1, w)) > 5.0:
            return {"ok": False, "reason": "small_or_banner"}
        dest_png.parent.mkdir(parents=True, exist_ok=True)
        img.save(str(dest_png), format="PNG")
        _stamp_forensic_bar(dest_png, "原页高清图表证据", origin_url, age_hours)
        return {"ok": True, "path": str(dest_png), "url": url, "engine": "origin_figure"}
    except Exception:
        dest_png.unlink(missing_ok=True)
        return {"ok": False, "reason": "download_err"}


def capture_web_evidence(traced_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 05：无头浏览器 CDP 净版去广告位实拍一手网页 + Decision 2 视觉红线验真。"""
    if traced_pack.get("empty"):
        return traced_pack

    item = dict(traced_pack["item"])
    browser_bin = _find_browser()
    ts_tag = dt.datetime.now().strftime("%Y%m%d_%H%M%S")
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    age_hours = float(item.get("age_hours") or 1.0)

    origin_url = str(item.get("origin_url") or item.get("url") or "").strip()
    disc_url = str(item.get("discovery_url") or "").strip()
    discuss_url = str(item.get("discussion_url") or "").strip()
    quotes = list(item.get("quotes") or [])
    quote_url = str(quotes[0].get("quote_url") or "").strip() if quotes else ""

    primary_target = origin_url
    primary_badge = "一手发源地实拍证据"
    gated_note = ""
    orig_st = str(item.get("origin_fetch_status") or "ok")
    if orig_st != "ok" or any(h in origin_url.lower() for h in ("//x.com/", "//twitter.com/")):
        if orig_st == "gated" or any(h in origin_url.lower() for h in ("//x.com/", "//twitter.com/")):
            gated_note = f"原帖 {origin_url} 存在登录墙/反爬门禁，合规未强闯，已实拍公开一手报道/讨论佐证页"
        for alt in (disc_url, discuss_url, quote_url):
            if alt and canonicalize_url(alt) != canonicalize_url(origin_url) and not any(
                h in alt.lower() for h in ("//x.com/", "//twitter.com/")
            ):
                primary_target = alt
                primary_badge = "公开权威报道/讨论实拍证据"
                break

    secondary_target = ""
    secondary_badge = "人物原话 / 热议现场实拍"
    for cand in (quote_url, discuss_url, disc_url):
        if (
            cand
            and canonicalize_url(cand) != canonicalize_url(primary_target)
            and not any(h in cand.lower() for h in ("//x.com/", "//twitter.com/"))
        ):
            secondary_target = cand
            if "news.ycombinator.com" in cand:
                secondary_badge = "HN 开发者原话热议实拍"
            elif "bsky.app" in cand:
                secondary_badge = "名人直发原帖实拍证据"
            break

    p_shot_file = OUT_DIR / f"evidence_origin_{ts_tag}.png"
    s_shot_file = OUT_DIR / f"evidence_quote_{ts_tag}.png"

    primary_res: dict[str, Any] = {"ok": False, "reason": "no_browser"}
    secondary_res: dict[str, Any] = {"ok": False, "reason": "none"}

    if browser_bin:
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
            fut_p = ex.submit(_capture_single_url, browser_bin, primary_target, p_shot_file, primary_badge, age_hours)
            fut_s = (
                ex.submit(_capture_single_url, browser_bin, secondary_target, s_shot_file, secondary_badge, age_hours)
                if secondary_target
                else None
            )
            primary_res = fut_p.result()
            if fut_s:
                secondary_res = fut_s.result()

        if not primary_res.get("ok") and disc_url and canonicalize_url(disc_url) != canonicalize_url(primary_target):
            primary_res = _capture_single_url(browser_bin, disc_url, p_shot_file, "公开信源网页实拍证据", age_hours)

        if primary_res.get("ok") and REDLINES_PATH.is_file():
            try:
                red_cfg = json.loads(REDLINES_PATH.read_text(encoding="utf-8"))
                vis_inst = str(red_cfg.get("visual_redline_instructions") or "").strip()
                if vis_inst:
                    vis_ok, vis_prob, _ = audit_screenshot_with_decision2(Path(primary_res["path"]), vis_inst)
                    item["visual_redline_prob"] = vis_prob
                    if not vis_ok:
                        gated_note = f"主截图触发 Decision 2 视觉红线（可读率 {vis_prob*100:.0f}%，疑似弹窗遮挡/拦截页），自动切公开佐证页"
                        if secondary_res.get("ok"):
                            primary_res = dict(secondary_res)
                            secondary_res = {"ok": False, "reason": "promoted_to_primary"}
                        elif disc_url and canonicalize_url(disc_url) != canonicalize_url(primary_target):
                            primary_res = _capture_single_url(browser_bin, disc_url, p_shot_file, "视觉红线切换·公开佐证页", age_hours)
            except Exception:
                pass

    if not secondary_res.get("ok"):
        for fig_u in (item.get("figure_urls") or [])[:3]:
            fig_res = _download_origin_figure(fig_u, s_shot_file, age_hours, origin_url)
            if fig_res.get("ok"):
                secondary_res = fig_res
                break

    item["origin_screenshot_path"] = str(primary_res.get("path") or "")
    item["secondary_evidence_path"] = str(secondary_res.get("path") or "")
    item["evidence_browser"] = str(primary_res.get("engine") or (Path(browser_bin).name if browser_bin else "none"))
    vis_tag = f"（Decision 2 视觉验真 {float(item.get('visual_redline_prob', 1.0))*100:.0f}% 通过·已净除广告位）" if "visual_redline_prob" in item else "（已净除广告位）"
    item["evidence_note"] = gated_note or (f"一手网页首屏净版实拍成功{vis_tag}" if primary_res.get("ok") else f"截图未成功({primary_res.get('reason')})")

    return {
        "empty": False,
        "item": item,
        "evidence_status": item["evidence_note"],
        "origin_url": origin_url,
        "origin_screenshot_path": item["origin_screenshot_path"],
        "secondary_evidence_path": item["secondary_evidence_path"],
        "leaderboard_top10": traced_pack.get("leaderboard_top10", []),
        "existing_db_count": traced_pack.get("existing_db_count", 0),
        "stats": traced_pack.get("stats", {}),
    }
