"""Room 03 · Nano Banana 3 主角+温情道具锁脸定妆 & 3 路并发 12 镜国漫分镜 + 写实中文 UI 道具叠印房。"""

from __future__ import annotations

import base64
import concurrent.futures
import hashlib
import io
import math
import os
import time
from pathlib import Path
from typing import Any

import numpy as np
import requests
from PIL import Image, ImageDraw, ImageFont

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"
CACHE_DIR = OUT_DIR / "panels_cache"

FONT_BOLD = [r"C:\Windows\Fonts\msyhbd.ttc", r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf"]
FONT_REG = [r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf"]


def _load_font(size: int, bold: bool = True) -> Any:
    for p in (FONT_BOLD if bold else FONT_REG):
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _read_env_or_hkcu(var_name: str) -> str:
    val = (os.environ.get(var_name) or "").strip()
    if val:
        return val
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as rk:
            v, _ = winreg.QueryValueEx(rk, var_name)
            return str(v).strip()
    except Exception:
        return ""


def _wrap_text(draw: ImageDraw.ImageDraw, text: str, font: Any, max_w: int, max_lines: int = 2) -> list[str]:
    lines: list[str] = []
    cur = ""
    raw = str(text or "").strip()
    for ch in raw:
        test = cur + ch
        if draw.textbbox((0, 0), test, font=font)[2] <= max_w or not cur:
            cur = test
        else:
            lines.append(cur)
            if len(lines) >= max_lines:
                cur = ""
                break
            cur = ch
    if cur and len(lines) < max_lines:
        lines.append(cur)
    return lines


def _call_nano_banana(key: str, prompt: str, aspect_ratio: str, ref_paths: list[Path], out_png: Path) -> tuple[bool, str]:
    parts: list[dict[str, Any]] = []
    for rp in ref_paths[:3]:
        if rp.is_file():
            b64 = base64.b64encode(rp.read_bytes()).decode("ascii")
            mime = "image/png" if rp.suffix.lower() == ".png" else "image/jpeg"
            parts.append({"inlineData": {"mimeType": mime, "data": b64}})
    parts.append({"text": f"{prompt}\n[Aspect ratio: {aspect_ratio}]"})

    body: dict[str, Any] = {
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {
            "responseModalities": ["IMAGE", "TEXT"],
            "imageConfig": {"aspectRatio": aspect_ratio},
        },
    }
    for model_id in ("gemini-nano-banana-3", "gemini-3.1-flash-image-preview"):
        url = f"https://generativelanguage.googleapis.com/v1beta/models/{model_id}:generateContent"
        try:
            r = requests.post(url, headers={"X-goog-api-key": key, "Content-Type": "application/json"}, json=body, timeout=90)
            if r.status_code == 429:
                continue
            if r.status_code == 200:
                for cand in r.json().get("candidates") or []:
                    for pt in ((cand.get("content") or {}).get("parts")) or []:
                        inl = pt.get("inlineData") or pt.get("inline_data")
                        if isinstance(inl, dict) and inl.get("data"):
                            raw = base64.b64decode(inl["data"])
                            Image.open(io.BytesIO(raw)).convert("RGB").save(out_png, "PNG")
                            return (True, model_id)
        except Exception:
            continue
    return (False, "failed")


def _fallback_comic_art(shot: dict[str, Any], width: int, height: int, out_png: Path) -> None:
    palettes = {
        1: ((12, 22, 46), (26, 48, 86), (96, 165, 250)),
        2: ((68, 44, 24), (124, 82, 42), (251, 191, 36)),
        3: ((28, 36, 56), (56, 66, 92), (167, 139, 250)),
        4: ((30, 38, 32), (52, 66, 52), (245, 158, 11)),
        5: ((10, 18, 34), (18, 34, 62), (56, 189, 248)),
        6: ((20, 18, 24), (38, 34, 46), (226, 232, 240)),
    }
    c0, c1, acc = palettes.get(int(shot.get("act") or 2), palettes[2])
    ys = np.linspace(0, 1, height, dtype=np.float32)[:, None]
    arr = np.zeros((height, width, 3), dtype=np.uint8)
    for ch in range(3):
        arr[:, :, ch] = np.clip(c0[ch] * (1 - ys) + c1[ch] * ys, 0, 255).astype(np.uint8)
    img = Image.fromarray(arr, mode="RGB")
    draw = ImageDraw.Draw(img, "RGBA")
    cx, cy = width // 2, int(height * 0.45)
    for r, a in ((int(width * 0.44), 32), (int(width * 0.28), 48)):
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(acc[0], acc[1], acc[2], a))
    img.convert("RGB").save(out_png, "PNG")


def _apply_diegetic_ui_overlay(src_png: Path, dst_png: Path, shot: dict[str, Any], width: int, height: int) -> None:
    """将写实中国生活 UI 道具卡片（急诊账单/微信弹窗/点赞爆棚/支付弹窗）叠印到安全区（不压主角脸、不撞底部字幕）。"""
    im = Image.open(str(src_png)).convert("RGB")
    # Center-crop resize to exact target aspect without distortion
    target_ratio = width / float(height)
    cur_ratio = im.width / float(im.height)
    if cur_ratio > target_ratio:
        new_w = int(round(im.height * target_ratio))
        x0 = (im.width - new_w) // 2
        im = im.crop((x0, 0, x0 + new_w, im.height))
    else:
        new_h = int(round(im.width / target_ratio))
        y0 = (im.height - new_h) // 2
        im = im.crop((0, y0, im.width, y0 + new_h))
    im = im.resize((width, height), Image.Resampling.LANCZOS)

    draw = ImageDraw.Draw(im, "RGBA")
    is_v = height > width

    # Subtle top & bottom film scrim so UI badges and subtitles always stay razor-legible
    for k in range(180):
        a = int(165 * (k / 180.0))
        draw.line([(0, height - 180 + k), (width, height - 180 + k)], fill=(8, 10, 16, a))

    ui = shot.get("ui_overlay") or {}
    u_type = str(ui.get("type") or "")
    title = str(ui.get("title") or "").strip()
    body = str(ui.get("body") or "").strip()
    big = str(ui.get("big") or ui.get("amount") or "").strip()

    # Keep overlay compact and anchored in top-safe band (y = 8%..22%) so protagonist's face & scene center shine!
    if u_type in ("alert_glitch", "score_freeze", "checkout", "wechat_ending", "social_burst", "knife_cut") and (title or big or body):
        f_big = _load_font(44 if is_v else 42, bold=True)
        f_med = _load_font(26 if is_v else 24, bold=True)
        f_sm = _load_font(22 if is_v else 20, bold=False)

        cw = int(width * (0.86 if is_v else 0.44))
        cx0 = (width - cw) // 2 if is_v else (width - cw - 52)
        cy0 = int(height * (0.105 if is_v else 0.08))

        if u_type in ("alert_glitch", "score_freeze"):
            ch = 162
            bd = (239, 68, 68, 250) if u_type == "alert_glitch" else (56, 189, 248, 250)
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=18, fill=(11, 20, 42, 232), outline=bd, width=3)
            draw.text((cx0 + 26, cy0 + 18), title, font=f_sm, fill=(186, 230, 253, 245))
            if u_type == "alert_glitch":
                draw.text((cx0 + 24, cy0 + 50), big or title, font=f_big, fill=(244, 63, 94, 210))
                draw.text((cx0 + 28, cy0 + 50), big or title, font=f_big, fill=(34, 211, 238, 210))
            draw.text((cx0 + 26, cy0 + 50), big or title, font=f_big, fill=(255, 255, 255, 255))
            draw.text((cx0 + 26, cy0 + 114), body[:30], font=f_sm, fill=(226, 232, 240, 235))

        elif u_type == "wechat_ending":
            ch = 158
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=20, fill=(248, 250, 252, 238), outline=(34, 197, 94, 240), width=3)
            draw.rounded_rectangle([cx0 + 20, cy0 + 20, cx0 + 58, cy0 + 58], radius=10, fill=(34, 197, 94, 255))
            draw.text((cx0 + 39, cy0 + 39), "微", font=f_med, fill=(255, 255, 255, 255), anchor="mm")
            draw.text((cx0 + 72, cy0 + 24), title or "微信消息", font=f_med, fill=(15, 23, 42, 255))
            for li, ln in enumerate(_wrap_text(draw, body, f_sm, cw - 48, max_lines=2)):
                draw.text((cx0 + 22, cy0 + 74 + li * 34), ln, font=f_sm, fill=(51, 65, 85, 255))

        elif u_type == "checkout":
            ch = 148
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=18, fill=(255, 255, 255, 236), outline=(220, 38, 38, 240), width=3)
            draw.text((cx0 + 24, cy0 + 18), title, font=f_sm, fill=(51, 65, 85, 255))
            draw.text((cx0 + 24, cy0 + 52), big, font=f_big, fill=(220, 38, 38, 255))
            draw.text((cx0 + cw - 24, cy0 + 106), str(ui.get("status") or "已支付"), font=f_sm, fill=(220, 38, 38, 230), anchor="ra")

        elif u_type == "social_burst":
            ch = 122
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=18, fill=(24, 16, 26, 224), outline=(244, 63, 94, 240), width=3)
            draw.text((cx0 + 24, cy0 + 18), f"热榜 · {title}", font=f_med, fill=(251, 113, 133, 255))
            draw.text((cx0 + 24, cy0 + 66), body[:32], font=f_sm, fill=(241, 245, 249, 240))

        elif u_type == "knife_cut":
            ch = 116
            draw.rounded_rectangle([cx0, cy0, cx0 + cw, cy0 + ch], radius=16, fill=(36, 12, 18, 224), outline=(248, 113, 113, 235), width=3)
            draw.text((cx0 + 24, cy0 + 18), title, font=f_med, fill=(254, 202, 202, 255))
            draw.text((cx0 + 24, cy0 + 62), body[:32], font=f_sm, fill=(255, 255, 255, 245))

    im.save(str(dst_png), format="PNG", optimize=True)


def _compose_12panel_contact_sheet(panel_paths: list[Path], out_png: Path, title: str, is_v: bool) -> None:
    imgs = [Image.open(str(p)).convert("RGB") for p in panel_paths[:12] if p.is_file()]
    if not imgs:
        return
    cols = 4
    rows = math.ceil(len(imgs) / cols)
    tw = 260 if is_v else 360
    th = int(tw * imgs[0].height / max(1, imgs[0].width))
    gap = 12
    hdr = 52
    W = cols * tw + (cols + 1) * gap
    H = hdr + rows * th + (rows + 1) * gap
    sheet = Image.new("RGB", (W, H), (16, 18, 26))
    draw = ImageDraw.Draw(sheet)
    f_hdr = _load_font(20, bold=True)
    f_lbl = _load_font(15, bold=True)
    draw.rectangle([0, 0, W, hdr], fill=(26, 30, 44))
    draw.text((16, 13), f"人生副本 V2 · 12 镜锁脸国漫分镜验收表 · 《{title}》", font=f_hdr, fill=(251, 191, 36))
    for i, im in enumerate(imgs):
        r, c = divmod(i, cols)
        gx = gap + c * (tw + gap)
        gy = hdr + gap + r * (th + gap)
        sheet.paste(im.resize((tw, th), Image.Resampling.LANCZOS), (gx, gy))
        draw.rectangle([gx, gy, gx + tw, gy + th], outline=(76, 84, 108), width=2)
        tag = f"S{i+1:02d}"
        draw.rounded_rectangle([gx + tw - 54, gy + th - 28, gx + tw - 6, gy + th - 6], radius=6, fill=(10, 12, 20))
        draw.text((gx + tw - 44, gy + th - 26), tag, font=f_lbl, fill=(251, 191, 36))
    sheet.save(str(out_png), format="PNG", optimize=True)


def render_locked_manga_panels(
    script_pack: dict[str, Any],
    visual_mode: str = "nano_banana_3",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """步骤 03：先用 Nano Banana 3 生成主角+温情道具定妆锁脸锚点，再 3 路并发连画 12 镜并叠印写实中文 UI。"""
    if script_pack.get("empty"):
        return script_pack

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    CACHE_DIR.mkdir(parents=True, exist_ok=True)

    mat = script_pack["material"]
    script = script_pack["script"]
    shots = list(script["shots"])
    is_v = (aspect_ratio or "9:16").strip() != "16:9"
    width, height = (1080, 1920) if is_v else (1920, 1080)

    key = _read_env_or_hkcu("GEMINI_API_KEY")
    use_banana = bool(key) and (visual_mode or "nano_banana_3").strip() == "nano_banana_3"

    style_prefix = (
        "Flat warm-muted 2D Chinese realistic urban anime-comic cinematic illustration, crisp dark ink linework, "
        "grounded everyday Chinese interior lighting, subtle film grain, expressive facial emotion, rich storytelling composition. "
        f"Keep character faces, hairstyle, glasses, and clothes 100% consistent with reference image: {mat.get('protagonist', '')}. "
        f"Recurring warm anchor prop: {mat.get('warm_prop', '')}. "
        "STRICT: No speech bubbles, no text, no watermarks, no UI overlays in the raw artwork."
    )

    # 1. Generate or reuse Character + Warm Prop Lock Anchor
    cast_seed = f"v2|{mat.get('material_id', '')}|{mat.get('protagonist', '')}"
    cast_anchor_png = CACHE_DIR / f"cast_{hashlib.sha256(cast_seed.encode('utf-8')).hexdigest()[:12]}.png"
    ref_paths: list[Path] = []
    cast_engine = "local_comic_fast"
    if use_banana:
        if cast_anchor_png.is_file() and cast_anchor_png.stat().st_size > 8192:
            ref_paths.append(cast_anchor_png)
            cast_engine = "gemini-nano-banana-3 (命中定妆缓存)"
        else:
            cast_prompt = (
                f"{style_prefix} Clean character turnaround sheet and waist-up portrait of the protagonist standing beside "
                f"the spouse/family member, clearly showing {mat.get('warm_prop', '')} in crisp detail against a soft neutral room background."
            )
            ok_c, m_used = _call_nano_banana(key, cast_prompt, aspect_ratio, [], cast_anchor_png)
            if ok_c:
                ref_paths.append(cast_anchor_png)
                cast_engine = m_used
            else:
                _fallback_comic_art(shots[0], width, height, cast_anchor_png)
    else:
        _fallback_comic_art(shots[0], width, height, cast_anchor_png)

    # 2. Render all 12 locked panels (3-way concurrency with prompt-hash cache!)
    ts = int(time.time())
    comp_dir = OUT_DIR / f"panels_{ts}"
    comp_dir.mkdir(parents=True, exist_ok=True)

    def _render_one(sh: dict[str, Any]) -> dict[str, Any]:
        raw_prompt = f"{style_prefix} Shot {sh['index']}: {sh['visual_en']} (Act {sh['act']} mood: {sh['bgm_mood']})."
        tag = "nb3" if use_banana else "loc"
        h = hashlib.sha256(f"v2|{tag}|{aspect_ratio}|{sh['id']}|{raw_prompt}".encode()).hexdigest()[:12]
        raw_png = CACHE_DIR / f"{mat.get('material_id', 'ld')}_{sh['id']}_{tag}_{h}.png"
        eng = "local_comic_fast"

        if use_banana:
            if raw_png.is_file() and raw_png.stat().st_size > 8192:
                eng = "gemini-nano-banana-3 (cache)"
            else:
                ok_p, m_id = _call_nano_banana(key, raw_prompt, aspect_ratio, ref_paths, raw_png)
                if ok_p:
                    eng = m_id
                else:
                    _fallback_comic_art(sh, width, height, raw_png)
        else:
            _fallback_comic_art(sh, width, height, raw_png)

        comp_png = comp_dir / f"{sh['id']}_comp.png"
        _apply_diegetic_ui_overlay(raw_png, comp_png, sh, width, height)
        return {
            "id": sh["id"],
            "index": sh["index"],
            "act": sh["act"],
            "raw_path": str(raw_png),
            "image_path": str(comp_png),
            "engine": eng,
            "camera": sh.get("camera") or "zoom_in",
        }

    panels: list[dict[str, Any]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
        panels = list(ex.map(_render_one, shots))
    panels.sort(key=lambda x: x["index"])

    nb_cnt = sum(1 for p in panels if "banana" in p["engine"] or "gemini" in p["engine"])
    sheet_png = OUT_DIR / f"dungeon_contact_sheet_{ts}.png"
    _compose_12panel_contact_sheet([Path(p["image_path"]) for p in panels], sheet_png, str(script.get("title") or ""), is_v)

    vis_label = f"gemini-nano-banana-3 锁脸连画 ({nb_cnt}/{len(panels)}镜)" if nb_cnt else "local_comic_fast ($0 试片)"
    return {
        "empty": False,
        "visual_engine": vis_label,
        "cast_engine": cast_engine,
        "cast_anchor_path": str(cast_anchor_png),
        "contact_sheet_path": str(sheet_png),
        "panels": panels,
        "width": width,
        "height": height,
        "panels_headline": f"12 镜锁脸分镜绘制完成：{vis_label}（定妆锚点 + 12 格接触表已落盘）",
    }
