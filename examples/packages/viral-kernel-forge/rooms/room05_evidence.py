"""Room 05 · 免下视频直抽『原作品全片 9 宫格真实时间轴分镜雪碧图』（一眼看透人家的动画、构图与字幕做法）。"""

from __future__ import annotations

import datetime as dt
import io
import json
import os
import re
import time
from pathlib import Path
from typing import Any

import requests
from PIL import Image, ImageDraw, ImageFont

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


def capture_hook_evidence(extracted_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 05：免下视频直抽原作品全片 9 宫格分镜雪碧图（B站 videoshot / YouTube 多段抽帧），暴露真实视觉与动画做法。"""
    if extracted_pack.get("empty"):
        return extracted_pack

    item = dict(extracted_pack["item"])
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    ts = int(time.time())
    dest_png = OUT_DIR / f"storyboard_evidence_{ts}.png"

    url = str(item.get("url") or "")
    views = int(item.get("views") or 0)
    title = str(item.get("title") or "")
    ok = False
    note = "未抽帧"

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
