"""Room 05 · 免下视频直抽『原作品全片 9 宫格真实时间轴分镜雪碧图』（一眼看透人家的动画、构图与字幕做法）。"""

from __future__ import annotations

import asyncio
import base64
import datetime as dt
import io
import json
import os
import re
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

ROOT_DIR = Path(__file__).resolve().parent.parent
REDLINES_PATH = ROOT_DIR / "config" / "redlines" / "redline_rules.json"
OUT_DIR = ROOT_DIR / "out"

FONT_CANDS = [
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
]

UA_HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
        "(KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Referer": "https://www.bilibili.com/",
}


def _load_font(size: int) -> Any:
    for p in FONT_CANDS:
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _fmt_mmss(sec: int) -> str:
    sec = max(0, int(sec))
    return f"{sec // 60:02d}:{sec % 60:02d}"


def _fmt_views(v: int) -> str:
    return f"{v / 10000.0:.1f}万播放" if v >= 10000 else f"{v}播放"


def _compose_bili_storyboard_9grid(bvid: str, dest_png: Path, title: str, views: int) -> tuple[bool, int]:
    """调用 B 站官方 videoshot 接口（无需下载 1MB 视频），从开场黄金3秒到结尾均匀抽取 9 帧 480x270 高清画面拼成 3×3 做法拉片板。"""
    sess = requests.Session()
    sess.headers.update(UA_HEADERS)
    try:
        spi = sess.get("https://api.bilibili.com/x/frontend/finger/spi", timeout=5).json()
        if spi.get("data"):
            sess.cookies.set("buvid3", str(spi["data"].get("b_3") or ""))
            sess.cookies.set("buvid4", str(spi["data"].get("b_4") or ""))
    except Exception:
        pass
    r = sess.get("https://api.bilibili.com/x/player/videoshot", params={"bvid": bvid, "index": 1}, timeout=8)
    if r.status_code != 200:
        return (False, 0)
    data = r.json().get("data") or {}
    img_urls = data.get("image") or []
    indices = data.get("index") or []
    x_len = int(data.get("img_x_len") or 10)
    y_len = int(data.get("img_y_len") or 10)
    tile_w = int(data.get("img_x_size") or 160)
    tile_h = int(data.get("img_y_size") or 90)
    if not img_urls or tile_w <= 0 or tile_h <= 0:
        return (False, 0)

    per_sheet = x_len * y_len
    sheets: list[Image.Image] = []
    for u in img_urls[:4]:
        full_u = ("https:" + u) if str(u).startswith("//") else str(u)
        ri = sess.get(full_u, timeout=8)
        if ri.status_code == 200 and len(ri.content) > 2048:
            sheets.append(Image.open(io.BytesIO(ri.content)).convert("RGB"))
    if not sheets:
        return (False, 0)

    max_frames = min(len(indices) if indices else len(sheets) * per_sheet, len(sheets) * per_sheet)
    if max_frames < 3:
        return (False, 0)

    # 均匀取 9 个代表性时间点（避开 00:00 纯黑渐入帧与片尾纯黑渐出帧）
    lo = min(max_frames - 1, max(1, int(max_frames * 0.04))) if max_frames >= 12 else 0
    hi = max(lo, min(max_frames - 1, int(max_frames * 0.94))) if max_frames >= 12 else (max_frames - 1)
    pick_idxs = []
    for k in range(9):
        pos = min(max_frames - 1, int(round(lo + k * (hi - lo) / 8.0)))
        pick_idxs.append(pos)

    W, H = 1440, 860
    header_h = 54
    pad = 12
    cell_w = (W - pad * 4) // 3
    cell_h = (H - header_h - pad * 4) // 3

    canvas = Image.new("RGB", (W, H), (20, 22, 30))
    draw = ImageDraw.Draw(canvas)
    f_head = _load_font(18)
    f_tag = _load_font(15)

    draw.rectangle([0, 0, W, header_h], fill=(30, 32, 46))
    badge = f"全片 9 宫格真实分镜拉片  ·  {_fmt_views(views)}"
    draw.rounded_rectangle([14, 11, 14 + draw.textbbox((0, 0), badge, font=f_head)[2] + 22, 43], radius=7, fill=(79, 70, 229))
    draw.text((25, 14), badge, font=f_head, fill=(255, 255, 255))
    short_t = title[:36] + ("…" if len(title) > 36 else "")
    draw.text((W - draw.textbbox((0, 0), short_t, font=f_tag)[2] - 18, 17), short_t, font=f_tag, fill=(205, 210, 228))

    extracted = 0
    for slot_i, f_idx in enumerate(pick_idxs):
        s_no = f_idx // per_sheet
        in_s = f_idx % per_sheet
        if s_no >= len(sheets):
            continue
        row_i = in_s // x_len
        col_i = in_s % x_len
        sheet_img = sheets[s_no]
        cx0, cy0 = col_i * tile_w, row_i * tile_h
        if cx0 + tile_w > sheet_img.width or cy0 + tile_h > sheet_img.height:
            continue
        crop = sheet_img.crop((cx0, cy0, cx0 + tile_w, cy0 + tile_h)).resize((cell_w, cell_h), Image.Resampling.LANCZOS)

        gx = pad + (slot_i % 3) * (cell_w + pad)
        gy = header_h + pad + (slot_i // 3) * (cell_h + pad)
        canvas.paste(crop, (gx, gy))
        draw.rectangle([gx, gy, gx + cell_w, gy + cell_h], outline=(72, 76, 98), width=2)

        ts_sec = int(indices[f_idx]) if f_idx < len(indices) else slot_i * 15
        role_lbl = "黄金3s钩子" if slot_i == 0 else ("收尾闭环" if slot_i == 8 else f"镜#{slot_i+1}")
        lbl = f"{_fmt_mmss(ts_sec)} · {role_lbl}"
        lbw = draw.textbbox((0, 0), lbl, font=f_tag)[2] + 16
        draw.rounded_rectangle([gx + 8, gy + 8, gx + 8 + lbw, gy + 34], radius=6, fill=(18, 19, 27))
        draw.text((gx + 16, gy + 11), lbl, font=f_tag, fill=(244, 246, 255))
        extracted += 1

    if extracted < 3:
        return (False, 0)
    dest_png.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(str(dest_png), format="PNG", optimize=True)
    return (True, extracted)


def _compose_youtube_4grid(vid: str, dest_png: Path, title: str, views: int) -> bool:
    """拉取 YouTube 官方 CDN 的封面 + 片头/片中/片尾 3 张内部抽帧（hqdefault/hq1/hq2/hq3），零视频下载拼出 2×2 画面做法图。"""
    urls = [
        ("封面视觉钩子", f"https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
        ("前段开场画面", f"https://i.ytimg.com/vi/{vid}/hq1.jpg"),
        ("中段核心画面", f"https://i.ytimg.com/vi/{vid}/hq2.jpg"),
        ("后段高潮画面", f"https://i.ytimg.com/vi/{vid}/hq3.jpg"),
    ]
    frames: list[tuple[str, Image.Image]] = []
    for lbl, u in urls:
        try:
            r = requests.get(u, timeout=7)
            if r.status_code == 200 and len(r.content) > 2048:
                frames.append((lbl, Image.open(io.BytesIO(r.content)).convert("RGB")))
        except Exception:
            continue
    if len(frames) < 2:
        return False

    W, H = 1280, 760
    header_h = 54
    pad = 16
    cw = (W - pad * 3) // 2
    ch = (H - header_h - pad * 3) // 2
    canvas = Image.new("RGB", (W, H), (20, 22, 30))
    draw = ImageDraw.Draw(canvas)
    f_head = _load_font(18)
    f_tag = _load_font(16)

    draw.rectangle([0, 0, W, header_h], fill=(30, 32, 46))
    badge = f"YouTube 原片多段画面做法抽帧  ·  {_fmt_views(views)}"
    draw.rounded_rectangle([14, 11, 14 + draw.textbbox((0, 0), badge, font=f_head)[2] + 22, 43], radius=7, fill=(79, 70, 229))
    draw.text((25, 14), badge, font=f_head, fill=(255, 255, 255))

    for idx, (lbl, im) in enumerate(frames[:4]):
        gx = pad + (idx % 2) * (cw + pad)
        gy = header_h + pad + (idx // 2) * (ch + pad)
        canvas.paste(im.resize((cw, ch), Image.Resampling.LANCZOS), (gx, gy))
        draw.rectangle([gx, gy, gx + cw, gy + ch], outline=(72, 76, 98), width=2)
        lbw = draw.textbbox((0, 0), lbl, font=f_tag)[2] + 18
        draw.rounded_rectangle([gx + 10, gy + 10, gx + 10 + lbw, gy + 38], radius=6, fill=(18, 19, 27))
        draw.text((gx + 19, gy + 13), lbl, font=f_tag, fill=(244, 246, 255))

    dest_png.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(str(dest_png), format="PNG", optimize=True)
    return True


BROWSER_CANDS = [
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
]

UI_DOM_EXTRACT_JS = r"""
(() => {
  const rgbToHex = (c) => {
    if (!c) return '';
    const m = c.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/i);
    if (!m) return '';
    if (m[4] !== undefined && parseFloat(m[4]) < 0.08) return '';
    const toH = (n) => Math.max(0, Math.min(255, parseInt(n, 10))).toString(16).padStart(2, '0');
    return '#' + toH(m[1]) + toH(m[2]) + toH(m[3]);
  };
  const topN = (map, n) => [...map.entries()].sort((a, b) => b[1] - a[1]).slice(0, n).map(x => x[0]);
  const bgMap = new Map(), fgMap = new Map(), bdMap = new Map(), radMap = new Map(), shdMap = new Map(), fontMap = new Map();
  const sample = Array.from(document.querySelectorAll('body, header, nav, aside, main, section, button, a, input, div')).slice(0, 320);
  for (const el of sample) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden') continue;
    const bg = rgbToHex(cs.backgroundColor);
    if (bg) bgMap.set(bg, (bgMap.get(bg) || 0) + 1);
    const fg = rgbToHex(cs.color);
    if (fg) fgMap.set(fg, (fgMap.get(fg) || 0) + 1);
    if (parseFloat(cs.borderTopWidth) > 0) {
      const bd = rgbToHex(cs.borderTopColor);
      if (bd) bdMap.set(bd, (bdMap.get(bd) || 0) + 1);
    }
    if (cs.borderRadius && cs.borderRadius !== '0px' && !cs.borderRadius.includes('%')) {
      radMap.set(cs.borderRadius.split(' ')[0], (radMap.get(cs.borderRadius.split(' ')[0]) || 0) + 1);
    }
    if (cs.boxShadow && cs.boxShadow !== 'none') {
      shdMap.set(cs.boxShadow.slice(0, 72), (shdMap.get(cs.boxShadow.slice(0, 72)) || 0) + 1);
    }
    if (cs.fontFamily) {
      const ff = cs.fontFamily.split(',')[0].replace(/["']/g, '').trim();
      if (ff) fontMap.set(ff, (fontMap.get(ff) || 0) + 1);
    }
  }
  const bodyCs = getComputedStyle(document.body);
  const h1 = document.querySelector('h1');
  const h1Cs = h1 ? getComputedStyle(h1) : null;
  const nav = document.querySelector('aside, nav');
  const navCs = nav ? getComputedStyle(nav) : null;
  const rootVars = {};
  try {
    const rs = getComputedStyle(document.documentElement);
    for (const sheet of Array.from(document.styleSheets).slice(0, 6)) {
      let rules = [];
      try { rules = Array.from(sheet.cssRules || []); } catch (_) { continue; }
      for (const r of rules) {
        if (r.selectorText && r.selectorText.includes(':root') && r.style) {
          for (let i = 0; i < r.style.length && Object.keys(rootVars).length < 36; i++) {
            const p = r.style[i];
            if (p && p.startsWith('--')) rootVars[p] = rs.getPropertyValue(p).trim().slice(0, 48);
          }
        }
      }
    }
  } catch (_) {}
  return {
    title: document.title || '',
    body_bg: rgbToHex(bodyCs.backgroundColor) || '#ffffff',
    body_ink: rgbToHex(bodyCs.color) || '#111827',
    body_font: (bodyCs.fontFamily || '').slice(0, 90),
    body_size: bodyCs.fontSize || '14px',
    h1_size: h1Cs ? h1Cs.fontSize : '',
    h1_weight: h1Cs ? h1Cs.fontWeight : '',
    nav_bg: navCs ? rgbToHex(navCs.backgroundColor) : '',
    top_backgrounds: topN(bgMap, 6),
    top_inks: topN(fgMap, 5),
    top_borders: topN(bdMap, 4),
    top_radii: topN(radMap, 5),
    top_shadows: topN(shdMap, 3),
    top_fonts: topN(fontMap, 4),
    root_vars: rootVars
  };
})()
"""


async def _cdp_capture_light_ui(browser_bin: str, url: str, prof_dir: str, timeout_secs: int = 28) -> tuple[bytes, dict[str, Any]]:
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
            "--window-size=1440,900",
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
        for _ in range(45):
            if port_file.is_file() and port_file.stat().st_size > 0:
                break
            await asyncio.sleep(0.08)
        if not port_file.is_file():
            return (b"", {})
        port = int(port_file.read_text(encoding="utf-8").splitlines()[0].strip())
        async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=timeout_secs)) as sess:
            page_ws = ""
            for _ in range(18):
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
                return (b"", {})

            async with sess.ws_connect(page_ws, max_msg_size=32 * 1024 * 1024) as ws:
                msg_id = 0

                async def cdp(method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
                    nonlocal msg_id
                    msg_id += 1
                    cid = msg_id
                    await ws.send_json({"id": cid, "method": method, "params": params or {}})
                    while True:
                        msg = await ws.receive(timeout=14)
                        if msg.type != aiohttp.WSMsgType.TEXT:
                            raise RuntimeError("ws_closed")
                        data = json.loads(msg.data)
                        if data.get("id") == cid:
                            return data.get("result") or {}

                await cdp("Page.enable")
                await cdp("Emulation.setDeviceMetricsOverride", {"width": 1440, "height": 900, "deviceScaleFactor": 1, "mobile": False})
                # Force Light Mode explicitly!
                await cdp("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-color-scheme", "value": "light"}]})
                await cdp("Page.navigate", {"url": url})
                await asyncio.sleep(4.2)

                # Gently dismiss cookie banners and force light class if site toggles dark via html class
                await cdp(
                    "Runtime.evaluate",
                    {
                        "expression": (
                            "(() => {"
                            "document.documentElement.classList.remove('dark');"
                            "if (document.documentElement.getAttribute('data-theme')==='dark') document.documentElement.setAttribute('data-theme','light');"
                            "document.querySelectorAll('[id*=\"cookie\" i],[class*=\"cookie\" i],[class*=\"consent\" i]').forEach(e=>{if(e.getBoundingClientRect().height<260)e.style.display='none';});"
                            "})()"
                        )
                    },
                )
                await asyncio.sleep(0.8)

                ev = await cdp("Runtime.evaluate", {"expression": UI_DOM_EXTRACT_JS, "returnByValue": True})
                dom_tokens = ((ev.get("result") or {}).get("value")) or {}
                if not isinstance(dom_tokens, dict):
                    dom_tokens = {}

                # Check for 404 / empty error pages so we never deconstruct a broken URL
                body_check = await cdp("Runtime.evaluate", {"expression": "(document.body.innerText||'').trim().slice(0,220)", "returnByValue": True})
                body_head = str(((body_check.get("result") or {}).get("value")) or "").lower()
                if "this page could not be found" in body_head or (len(body_head) < 40 and "404" in body_head):
                    return (b"", {"error": "http_404_page"})

                shot = await cdp("Page.captureScreenshot", {"format": "png", "fromSurface": True})
                png_bytes = base64.b64decode(shot.get("data") or "") if shot.get("data") else b""
                return (png_bytes, dom_tokens)
    finally:
        try:
            proc.terminate()
            proc.wait(timeout=3)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass


def _compose_light_ui_forensics_board(raw_png: bytes, dom_tokens: dict[str, Any], dest_png: Path, title: str, url: str) -> tuple[bool, list[str]]:
    if not raw_png or len(raw_png) < 4096:
        return (False, [])
    web_img = Image.open(io.BytesIO(raw_png)).convert("RGB")
    stat = ImageStat.Stat(web_img)
    if max(stat.stddev) < 4.0:
        return (False, [])

    # Quantize top dominant pixel swatches from actual rendered screenshot
    small = web_img.resize((360, 225), Image.Resampling.BILINEAR).quantize(colors=8, method=Image.Quantize.MEDIANCUT)
    pal = small.getpalette() or []
    counts = sorted(small.getcolors() or [], reverse=True)
    pixel_hexes: list[str] = []
    for _, idx in counts[:8]:
        r, g, b = pal[idx * 3 : idx * 3 + 3]
        hx = f"#{r:02x}{g:02x}{b:02x}"
        if hx not in pixel_hexes:
            pixel_hexes.append(hx)

    # Merge DOM-extracted colors + pixel swatches for crisp swatch bar
    swatches: list[tuple[str, str]] = []
    for lbl, hx in [
        ("画布底色", str(dom_tokens.get("body_bg") or (pixel_hexes[0] if pixel_hexes else "#ffffff"))),
        ("侧栏/次层", str(dom_tokens.get("nav_bg") or ((dom_tokens.get("top_backgrounds") or ["#f6f7f9"])[min(1, len(dom_tokens.get("top_backgrounds") or []) - 1)]))),
        ("描边细线", str((dom_tokens.get("top_borders") or ["#e4e4e7"])[0])),
        ("主墨色", str(dom_tokens.get("body_ink") or "#18181b")),
    ]:
        if re.match(r"^#[0-9a-fA-F]{6}$", hx):
            swatches.append((lbl, hx.upper()))
    for hx in pixel_hexes:
        if len(swatches) >= 7:
            break
        if all(hx.upper() != s[1] for s in swatches):
            swatches.append(("实拍色阶", hx.upper()))

    W, H_WEB = 1440, 900
    head_h, foot_h = 48, 92
    web_fit = web_img.resize((W, H_WEB), Image.Resampling.LANCZOS)
    board = Image.new("RGB", (W, head_h + H_WEB + foot_h), (249, 250, 251))
    board.paste(web_fit, (0, head_h))
    draw = ImageDraw.Draw(board)
    f_b = _load_font(17)
    f_s = _load_font(14)

    # Crisp light-mode forensic header bar
    draw.rectangle([0, 0, W, head_h], fill=(255, 255, 255))
    draw.line([(0, head_h - 1), (W, head_h - 1)], fill=(228, 228, 231), width=1)
    tag = "浅色 UI 实拍取证 · Light Mode 1440×900"
    tw = draw.textbbox((0, 0), tag, font=f_b)[2] + 22
    draw.rounded_rectangle([16, 9, 16 + tw, 39], radius=7, fill=(24, 24, 27))
    draw.text((27, 13), tag, font=f_b, fill=(255, 255, 255))
    short_u = (url[:68] + "…") if len(url) > 68 else url
    draw.text((28 + tw, 15), f"{title[:28]}  |  {short_u}", font=f_s, fill=(82, 82, 91))

    # Bottom real swatch + computed typography/radius telemetry bar
    fy = head_h + H_WEB
    draw.rectangle([0, fy, W, fy + foot_h], fill=(250, 250, 250))
    draw.line([(0, fy), (W, fy)], fill=(228, 228, 231), width=1)

    sx = 18
    for lbl, hx in swatches[:7]:
        rgb = tuple(int(hx[i : i + 2], 16) for i in (1, 3, 5))
        draw.rounded_rectangle([sx, fy + 16, sx + 132, fy + 76], radius=8, fill=(255, 255, 255), outline=(228, 228, 231), width=1)
        draw.rounded_rectangle([sx + 10, fy + 26, sx + 48, fy + 66], radius=6, fill=rgb, outline=(212, 212, 216), width=1)
        draw.text((sx + 56, fy + 27), lbl, font=f_s, fill=(113, 113, 122))
        draw.text((sx + 56, fy + 48), hx, font=f_s, fill=(24, 24, 27))
        sx += 142

    fonts = ", ".join((dom_tokens.get("top_fonts") or [dom_tokens.get("body_font") or "Inter"])[:2])
    radii = ", ".join((dom_tokens.get("top_radii") or ["6px", "8px"])[:3])
    meta_x = max(sx + 10, W - 410)
    draw.text((meta_x, fy + 22), f"字体：{fonts[:34]}", font=f_s, fill=(39, 39, 42))
    draw.text((meta_x, fy + 48), f"正文 {dom_tokens.get('body_size','14px')} / 标题 {dom_tokens.get('h1_size','24px')} · 圆角 {radii[:24]}", font=f_s, fill=(113, 113, 122))

    dest_png.parent.mkdir(parents=True, exist_ok=True)
    board.save(str(dest_png), format="PNG", optimize=True)
    return (True, pixel_hexes)


def _capture_light_ui_cdp_forensics(url: str, dest_png: Path, title: str) -> tuple[bool, dict[str, Any], str]:
    browser_bin = next((b for b in BROWSER_CANDS if os.path.isfile(b)), "")
    if not browser_bin:
        return (False, {}, "本机未找到 Edge/Chrome 浏览器")
    prof_dir = tempfile.mkdtemp(prefix="cf-ui-cdp-")
    try:
        import concurrent.futures as _cf
        with _cf.ThreadPoolExecutor(max_workers=1) as _ex:
            raw_png, dom_tokens = _ex.submit(
                lambda: asyncio.run(_cdp_capture_light_ui(browser_bin, url, prof_dir, timeout_secs=28))
            ).result(timeout=34)
        ok, px_hex = _compose_light_ui_forensics_board(raw_png, dom_tokens, dest_png, title, url)
        if ok:
            dom_tokens["pixel_swatches"] = px_hex
            return (True, dom_tokens, f"CDP 强制浅色模式实拍 1440×900 界面 + 实测 {len(px_hex)} 组色阶与 DOM CSS 参数")
        return (False, dom_tokens, "CDP 页面截屏为空白或加载超时")
    except Exception as e:
        return (False, {}, f"CDP 浅色实拍异常：{str(e)[:120]}")
    finally:
        shutil.rmtree(prof_dir, ignore_errors=True)


def capture_hook_evidence(extracted_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 05：视频类免下视频抽9宫格分镜；浅色 UI 标杆则用 CDP 强制浅色模式实拍 1440×900 界面 + 真实色阶与 DOM CSS 提取。"""
    if extracted_pack.get("empty"):
        return extracted_pack

    item = dict(extracted_pack["item"])
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    ts = int(time.time())
    url = str(item.get("url") or "")
    is_ui_web = str(item.get("source_kind") or "") == "ui_showcase" and ("bilibili.com/" not in url.lower() and "youtu" not in url.lower())
    dest_png = OUT_DIR / (f"ui_light_forensics_{ts}.png" if is_ui_web else f"storyboard_evidence_{ts}.png")

    views = int(item.get("views") or 0)
    title = str(item.get("title") or "")
    ok = False
    note = "未抽帧"

    if is_ui_web and url.startswith("http"):
        ok, dom_tokens, note = _capture_light_ui_cdp_forensics(url, dest_png, title)
        item["ui_dom_tokens"] = dom_tokens
        if ok:
            item["origin_screenshot_path"] = str(dest_png)
            item["evidence_note"] = note
            out_pack = dict(extracted_pack)
            out_pack["item"] = item
            return out_pack

    m_bv = re.search(r"(BV[0-9A-Za-z]+)", url)
    m_yt = re.search(r"(?:v=|youtu\.be/)([0-9A-Za-z_-]{11})", url)

    if m_bv:
        ok, n_frames = _compose_bili_storyboard_9grid(m_bv.group(1), dest_png, title, views)
        if ok:
            note = f"已免下视频直抽原片 {n_frames} 宫格全时间轴真实分镜板（0 视频流量）"

    if not ok and m_yt:
        ok = _compose_youtube_4grid(m_yt.group(1), dest_png, title, views)
        if ok:
            note = "已提取 YouTube 原片封面+片头/片中/片尾 4 宫格画面做法板"

    if not ok and item.get("thumbnail"):
        try:
            r_th = requests.get(str(item["thumbnail"]), timeout=8)
            if r_th.status_code == 200 and len(r_th.content) > 2048:
                Image.open(io.BytesIO(r_th.content)).convert("RGB").save(str(dest_png), format="PNG")
                ok = True
                note = "已保存原作品高清封面图"
        except Exception:
            pass

    if ok and dest_png.is_file():
        red_cfg = json.loads(REDLINES_PATH.read_text(encoding="utf-8"))
        audit_screenshot_with_decision2(dest_png, str(red_cfg.get("visual_redline_instructions") or ""))

    item["origin_screenshot_path"] = str(dest_png) if (ok and dest_png.is_file()) else ""
    item["evidence_note"] = note

    out_pack = dict(extracted_pack)
    out_pack["item"] = item
    return out_pack
