"""Serious editorial 1080p 24FPS broadcast renderer with segmented chapter index.

Design principles (refined from real broadcast editorial feedback):
1. Zero-jitter static crisp evidence screenshots (no pixel-crawl Ken Burns shaking)
   + dedicated FULL-SCREEN EVIDENCE FOCUS window during every story's fact beat
   so viewers can comfortably read terminal text, dashboards, and UI details.
2. Restrained, authoritative newsroom tone (calm matte palette, clean hairline rules,
   no drifting neon blobs, no bouncing VU equalizers, no jumpy spring cards — clean crossfades).
3. True horizontal SIDE-BY-SIDE comparison on the quote/take beat (Left vs Right aligned
   symmetrically across a center hairline, with full-width Editorial Verdict below) so viewers
   can directly weigh contrasting voices instead of scanning diagonally.
4. Persistent proportional Segmented Chapter Progress Index Bar at top showing exact
   broadcast position, vector checkmarks on finished chapters, active fill & remaining time.
"""

from __future__ import annotations

import math
import os
import re
import subprocess
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

import numpy as np
from PIL import Image, ImageDraw, ImageFont

# ==================== Cross-platform Typography ====================

_FONT_CACHE: dict[tuple[str, int], ImageFont.FreeTypeFont] = {}
_MASK_CACHE: dict[tuple[int, int, int], Image.Image] = {}


def _resolve_font_paths() -> tuple[list[Path], list[Path], list[Path]]:
    win_fonts = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "Fonts"
    linux_dirs = [
        Path("/usr/share/fonts/opentype/noto"),
        Path("/usr/share/fonts/truetype/noto"),
        Path("/usr/share/fonts/truetype/wqy"),
        Path("/usr/share/fonts/truetype/dejavu"),
        Path("/usr/share/fonts/truetype/liberation"),
        Path("/usr/local/share/fonts"),
    ]
    bold_cands = [
        win_fonts / "msyhbd.ttc",
        win_fonts / "Dengb.ttf",
        win_fonts / "NotoSansSC-VF.ttf",
        win_fonts / "simhei.ttf",
    ]
    reg_cands = [
        win_fonts / "msyh.ttc",
        win_fonts / "Deng.ttf",
        win_fonts / "NotoSansSC-VF.ttf",
        win_fonts / "simhei.ttf",
    ]
    mono_cands = [
        win_fonts / "consolab.ttf",
        win_fonts / "bahnschrift.ttf",
        win_fonts / "consola.ttf",
        win_fonts / "msyhbd.ttc",
    ]
    for d in linux_dirs:
        if d.is_dir():
            for name in ("NotoSansCJK-Bold.ttc", "NotoSansSC-Bold.otf", "NotoSansSC-Bold.ttf", "wqy-zenhei.ttc"):
                bold_cands.append(d / name)
            for name in ("NotoSansCJK-Regular.ttc", "NotoSansSC-Regular.otf", "NotoSansSC-Regular.ttf", "wqy-microhei.ttc", "wqy-zenhei.ttc"):
                reg_cands.append(d / name)
            for name in ("DejaVuSansMono-Bold.ttf", "LiberationMono-Bold.ttf", "NotoSansMono-Bold.ttf"):
                mono_cands.append(d / name)
    return bold_cands, reg_cands, mono_cands


_BOLD_CANDS, _REG_CANDS, _MONO_CANDS = _resolve_font_paths()


def _font(size: int, style: str = "regular") -> ImageFont.FreeTypeFont:
    key = (style, size)
    if key in _FONT_CACHE:
        return _FONT_CACHE[key]
    cands = _BOLD_CANDS if style == "bold" else (_MONO_CANDS if style == "mono" else _REG_CANDS)
    for p in cands:
        if p.is_file():
            try:
                f = ImageFont.truetype(str(p), size=size)
                _FONT_CACHE[key] = f
                return f
            except Exception:
                continue
    f = ImageFont.load_default()
    _FONT_CACHE[key] = f
    return f


def _rounded_mask(w: int, h: int, radius: int) -> Image.Image:
    key = (w, h, radius)
    cached = _MASK_CACHE.get(key)
    if cached is not None:
        return cached
    m = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle((0, 0, w - 1, h - 1), radius=radius, fill=255)
    _MASK_CACHE[key] = m
    return m


def _wrap_text(
    draw: ImageDraw.ImageDraw,
    text: str,
    font: ImageFont.FreeTypeFont,
    max_w: int,
    max_lines: int = 3,
) -> list[str]:
    clean = " ".join((text or "").replace("\n", " ").split())
    if not clean:
        return []
    tokens = re.findall(r"[A-Za-z0-9@._/+#%-]+[?!.,:;]?|\s+|.", clean)
    lines: list[str] = []
    cur = ""
    for tok in tokens:
        if not cur and tok.isspace():
            continue
        cand = cur + tok
        if draw.textlength(cand, font=font) <= max_w:
            cur = cand
        elif not cur:
            for ch in tok:
                if draw.textlength(cur + ch, font=font) <= max_w:
                    cur += ch
                else:
                    if cur:
                        lines.append(cur.rstrip())
                        if len(lines) >= max_lines:
                            break
                    cur = ch
            if len(lines) >= max_lines:
                break
        else:
            lines.append(cur.rstrip())
            if len(lines) >= max_lines:
                last = lines[-1]
                while last and draw.textlength(last + "…", font=font) > max_w:
                    last = last[:-1]
                lines[-1] = last + "…"
                return lines
            cur = "" if tok.isspace() else tok
    if cur and len(lines) < max_lines:
        lines.append(cur.rstrip())
    return lines[:max_lines]


def _fmt_tc(sec: float) -> str:
    s = max(0, int(round(sec)))
    return f"{s // 60:02d}:{s % 60:02d}"


def _short_host(url: str) -> str:
    try:
        p = urlparse(url)
        host = (p.netloc or "").replace("www.", "")
        path = (p.path or "").strip("/")
        if path:
            parts = path.split("/")[:2]
            return f"{host}/{'/'.join(parts)}"[:48]
        return host[:48] or url[:48]
    except Exception:
        return (url or "")[:48]


def _rgba(rgb: list[int] | tuple[int, int, int], alpha: int) -> tuple[int, int, int, int]:
    return (int(rgb[0]), int(rgb[1]), int(rgb[2]), max(0, min(255, int(alpha))))


def _blend(c1: tuple[int, int, int], c2: tuple[int, int, int], a: float) -> tuple[int, int, int]:
    a = max(0.0, min(1.0, a))
    return (
        int(c1[0] * (1.0 - a) + c2[0] * a),
        int(c1[1] * (1.0 - a) + c2[1] * a),
        int(c1[2] * (1.0 - a) + c2[2] * a),
    )


def _contrast_ink(rgb: tuple[int, int, int]) -> tuple[int, int, int]:
    lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
    return (12, 16, 24) if lum > 142 else (248, 250, 252)


def _smoothstep(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return t * t * (3.0 - 2.0 * t)


# ==================== Pre-baked Static Studio & Evidence Plates ====================


def _build_newsroom_bg(w: int, h: int, tpl: dict[str, Any]) -> Image.Image:
    """Calm, serious matte editorial background — zero neon orbs, subtle micro-grain prevents banding."""
    yy = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None, None]
    top = np.array(tpl["bg_top"], dtype=np.float32)[None, None, :]
    bot = np.array(tpl["bg_bottom"], dtype=np.float32)[None, None, :]
    arr = np.broadcast_to(top * (1.0 - yy) + bot * yy, (h, w, 3)).copy()

    # Subtle matte editorial micro-grain (+-1.8 RGB)
    rng = np.random.default_rng(20261207)
    noise = rng.uniform(-1.8, 1.8, size=(h, w, 1)).astype(np.float32)
    arr = np.clip(arr + noise, 0, 255).astype(np.uint8)
    return Image.fromarray(arr, mode="RGB")


def _prepare_static_evidence_plate(
    img_path: Path,
    target_w: int,
    target_h: int,
    bg_rgb: tuple[int, int, int],
    border_rgb: tuple[int, int, int],
) -> Image.Image | None:
    """Pre-bake a rock-steady, razor-sharp 1:1 LANCZOS static evidence image (ZERO jitter!).

    Uses a calm solid matte frame + crisp aspect-preserved LANCZOS resize so every pixel
    of code, terminal output, and chart labels stays 100% sharp and readable.
    """
    if not img_path.is_file():
        return None
    try:
        src = Image.open(img_path).convert("RGB")
    except Exception:
        return None

    sw, sh = src.size
    canvas = Image.new("RGB", (target_w, target_h), bg_rgb)
    pad_x = max(12, int(target_w * 0.018))
    pad_y = max(10, int(target_h * 0.02))
    avail_w = max(32, target_w - pad_x * 2)
    avail_h = max(32, target_h - pad_y * 2)

    scale = min(avail_w / max(1, sw), avail_h / max(1, sh))
    # Never upscale tiny images past 1.8x to keep text clean
    scale = min(scale, 1.8)
    fw = max(16, int(round(sw * scale)))
    fh = max(16, int(round(sh * scale)))
    fg = src.resize((fw, fh), Image.Resampling.LANCZOS)

    fx = (target_w - fw) // 2
    fy = (target_h - fh) // 2
    canvas.paste(fg, (fx, fy))
    d = ImageDraw.Draw(canvas)
    d.rectangle((fx, fy, fx + fw - 1, fy + fh - 1), outline=border_rgb, width=1)
    return canvas


def _make_cover_thumb(img_path: Path, tw: int, th: int, bg_rgb: tuple[int, int, int]) -> Image.Image | None:
    if not img_path.is_file():
        return None
    try:
        src = Image.open(img_path).convert("RGB")
        sw, sh = src.size
        canvas = Image.new("RGB", (tw, th), bg_rgb)
        scale = min((tw - 10) / max(1, sw), (th - 10) / max(1, sh))
        fw, fh = max(16, int(round(sw * scale))), max(16, int(round(sh * scale)))
        fg = src.resize((fw, fh), Image.Resampling.LANCZOS)
        canvas.paste(fg, ((tw - fw) // 2, (th - fh) // 2))
        return canvas
    except Exception:
        return None


# ==================== Restrained Broadcast UI Primitives ====================


def _draw_panel(
    draw: ImageDraw.ImageDraw,
    box: tuple[int, int, int, int],
    fill_rgb: tuple[int, int, int],
    border_rgb: tuple[int, int, int],
    radius: int = 10,
    border_w: int = 1,
) -> None:
    draw.rounded_rectangle(box, radius=radius, fill=_rgba(fill_rgb, 255), outline=_rgba(border_rgb, 210), width=border_w)


def _draw_header_and_chapter_index(
    draw: ImageDraw.ImageDraw,
    W: int,
    is_landscape: bool,
    global_frame: int,
    total_frames: int,
    fps: int,
    chapters: list[dict[str, Any]],
    active_chapter_idx: int,
    phase: str,
    date_label: str,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
    item_idx: int = 0,
    total_items: int = 0,
) -> None:
    """Restrained newsroom top bar + persistent proportional Segmented Chapter Progress Index."""
    is_light = bool(tpl.get("is_light"))
    surface = tuple(tpl["surface_card"])
    elevated = tuple(tpl["surface_elevated"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    acc_q = tuple(tpl["accent_quote"])
    acc_live = tuple(tpl["accent_live"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])
    muted = tuple(tpl["text_muted"])
    track = tuple(tpl["progress_track"])
    done_c = tuple(tpl["progress_done"])
    act_c = tuple(tpl["progress_active"])

    t_sec = global_frame / float(fps)
    total_sec = total_frames / float(fps)
    pad = 48 if is_landscape else 36

    # ---- Calm Authoritative Top Bar ----
    hdr_h = 68 if is_landscape else 86
    draw.rectangle((0, 0, W, hdr_h), fill=_rgba(surface, 255))
    draw.line((0, hdr_h, W, hdr_h), fill=_rgba(border, 190), width=1)

    # Left: Dignified Crimson Bar + Brand Title (no pulsing neon dots)
    by0 = 16 if is_landscape else 22
    bh = 36 if is_landscape else 42
    draw.rectangle((pad, by0 + 4, pad + 6, by0 + bh - 4), fill=_rgba(acc_live, 255))
    badge_txt = tpl.get("brand_badge", "前沿科技观察 · AI DAILY")
    draw.text((pad + 18, by0 + 6), badge_txt, font=fonts["badge"], fill=fg1)
    bw = int(draw.textlength(badge_txt, font=fonts["badge"])) + 26

    phase_map = {
        "intro": ("今日导览", acc),
        "fact": ("一手事实与实证", acc),
        "take": ("观点对照与判断", acc_q),
        "outro": ("本期复盘", acc_live),
    }
    p_lbl, p_col = phase_map.get(phase, ("新闻播报", acc))
    if item_idx > 0 and total_items > 0:
        p_lbl = f"第 {item_idx:02d}/{total_items:02d} 条 · {p_lbl}"
    if is_landscape:
        px = pad + bw + 18
        draw.line((px - 10, by0 + 8, px - 10, by0 + bh - 8), fill=_rgba(border, 180), width=1)
        pw = int(draw.textlength(p_lbl, font=fonts["small"])) + 24
        draw.rounded_rectangle((px, by0 + 2, px + pw, by0 + bh - 2), radius=6, fill=_rgba(p_col, 32), outline=_rgba(p_col, 155), width=1)
        draw.text((px + 12, by0 + 7), p_lbl, font=fonts["small"], fill=p_col if not is_light else fg1)

    # Right: Clean Date + Precision Timecode (no bouncing VU equalizer)
    tc_txt = f"{_fmt_tc(t_sec)} / {_fmt_tc(total_sec)}"
    tc_w = int(draw.textlength(tc_txt, font=fonts["mono"])) + 24
    rx = W - pad - tc_w
    draw.rounded_rectangle((rx, by0 + 2, W - pad, by0 + bh - 2), radius=6, fill=_rgba(elevated, 255), outline=_rgba(border, 165), width=1)
    draw.text((rx + 12, by0 + 8), tc_txt, font=fonts["mono"], fill=fg1)
    if is_landscape:
        dw = int(draw.textlength(date_label, font=fonts["small"]))
        draw.text((rx - dw - 24, by0 + 8), date_label, font=fonts["small"], fill=fg2)

    # ---- Persistent Proportional Segmented Chapter Progress Index Dock ----
    dock_y = hdr_h + 10
    dock_h = 48 if is_landscape else 82
    dock_w = W - pad * 2
    n_ch = max(1, len(chapters))
    gap = 6
    avail_w = dock_w - gap * (n_ch - 1)
    min_w = 122 if is_landscape else 90
    raw_weights = [max(1, ch["end_frame"] - ch["start_frame"]) for ch in chapters]
    total_wt = float(sum(raw_weights) or 1)
    seg_widths = [max(min_w, int(round(avail_w * (wt / total_wt)))) for wt in raw_weights]
    diff = avail_w - sum(seg_widths)
    if diff != 0:
        order = sorted(range(n_ch), key=lambda i: seg_widths[i], reverse=(diff < 0))
        k = 0
        while diff != 0 and k < 4000:
            ti = order[k % n_ch]
            if diff > 0:
                seg_widths[ti] += 1
                diff -= 1
            elif seg_widths[ti] > min_w:
                seg_widths[ti] -= 1
                diff += 1
            k += 1

    if is_landscape:
        sx = pad
        for idx, (ch, sw) in enumerate(zip(chapters, seg_widths)):
            is_done = idx < active_chapter_idx
            is_active = idx == active_chapter_idx
            ch_span = max(1, ch["end_frame"] - ch["start_frame"])
            local_prog = 1.0 if is_done else (max(0.0, min(1.0, (global_frame - ch["start_frame"]) / float(ch_span))) if is_active else 0.0)

            bg_c = elevated if is_active else track
            bd_c = act_c if is_active else (done_c if is_done else border)
            draw.rounded_rectangle(
                (sx, dock_y, sx + sw, dock_y + dock_h),
                radius=7,
                fill=_rgba(bg_c, 255),
                outline=_rgba(bd_c, 235 if is_active else 145),
                width=2 if is_active else 1,
            )

            if local_prog > 0.005:
                fw = max(6, int(round((sw - 4) * local_prog)))
                fill_c = act_c if is_active else done_c
                draw.rounded_rectangle((sx + 2, dock_y + 2, sx + 2 + fw, dock_y + dock_h - 2), radius=5, fill=_rgba(fill_c, 52 if is_active else 40))
                # Clean solid precision progress bar along bottom edge
                bar_h = 4 if is_active else 2
                draw.rectangle((sx + 2, dock_y + dock_h - bar_h - 1, sx + 2 + fw, dock_y + dock_h - 1), fill=_rgba(fill_c, 255 if is_active else 195))

            lbl = ch["label"]
            label_font = fonts["idx_bold"] if is_active else fonts["idx"]
            label_col = fg1 if is_active else (fg2 if is_done else muted)
            tx_lbl = sx + 12
            if is_done:
                ck_y = dock_y + 21
                draw.line([(sx + 12, ck_y), (sx + 16, ck_y + 4), (sx + 23, ck_y - 4)], fill=_rgba(act_c, 235), width=2)
                tx_lbl = sx + 30
            elif is_active:
                draw.rectangle((sx + 11, dock_y + 15, sx + 15, dock_y + 29), fill=_rgba(acc_live, 255))
                tx_lbl = sx + 23

            avail_lbl_w = (sx + sw - 12) - tx_lbl
            disp = lbl
            while len(disp) > 2 and draw.textlength(disp, font=label_font) > avail_lbl_w:
                disp = disp[:-1]
            rem_sec = max(0, int(math.ceil((ch["end_frame"] - global_frame) / float(fps))))
            rem_txt = f"-{rem_sec}s"
            show_rem = is_active and sw >= 175 and (draw.textlength(disp, font=label_font) + draw.textlength(rem_txt, font=fonts["tiny"]) + 20 < avail_lbl_w)
            draw.text((tx_lbl, dock_y + 11), disp, font=label_font, fill=label_col)
            if show_rem:
                rw = draw.textlength(rem_txt, font=fonts["tiny"])
                draw.text((sx + sw - rw - 10, dock_y + 13), rem_txt, font=fonts["tiny"], fill=fg2)
            sx += sw + gap
    else:
        act_ch = chapters[min(active_chapter_idx, n_ch - 1)]
        rem_sec = max(0, int(math.ceil((act_ch["end_frame"] - global_frame) / float(fps))))
        _draw_panel(draw, (pad, dock_y, W - pad, dock_y + dock_h), surface, border, radius=10, border_w=1)
        now_txt = f"正在播报 · {act_ch['label']}"
        draw.rectangle((pad + 14, dock_y + 14, pad + 19, dock_y + 38), fill=_rgba(acc_live, 255))
        draw.text((pad + 28, dock_y + 14), now_txt, font=fonts["idx_bold"], fill=fg1)
        right_info = f"{p_lbl} · -{rem_sec}s"
        rw = draw.textlength(right_info, font=fonts["tiny"])
        draw.text((W - pad - 16 - rw, dock_y + 16), right_info, font=fonts["tiny"], fill=fg2)

        bar_y = dock_y + 52
        bar_h = 14
        inner_w = dock_w - 28 - gap * (n_ch - 1)
        sx = pad + 14
        for idx, ch in enumerate(chapters):
            sw = max(36, int(round(inner_w * ((ch["end_frame"] - ch["start_frame"]) / total_wt))))
            if idx == n_ch - 1:
                sw = max(24, (W - pad - 14) - sx)
            is_done = idx < active_chapter_idx
            is_active = idx == active_chapter_idx
            c_span = max(1, ch["end_frame"] - ch["start_frame"])
            lp = 1.0 if is_done else (max(0.0, min(1.0, (global_frame - ch["start_frame"]) / float(c_span))) if is_active else 0.0)
            draw.rounded_rectangle((sx, bar_y, sx + sw, bar_y + bar_h), radius=4, fill=_rgba(track, 255))
            if lp > 0.01:
                fw = max(6, int(round(sw * lp)))
                fc = act_c if is_active else done_c
                draw.rounded_rectangle((sx, bar_y, sx + fw, bar_y + bar_h), radius=4, fill=_rgba(fc, 255))
            sx += sw + gap


def _draw_static_viewport(
    frame: Image.Image,
    draw: ImageDraw.ImageDraw,
    box: tuple[int, int, int, int],
    plates: list[Image.Image],
    captions: list[str],
    source_url: str,
    img_idx: int,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
    badge_text: str,
    headline_hint: str = "",
) -> None:
    """Crisp, zero-jitter static evidence showcase with clean newsroom header & caption bar."""
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    is_light = bool(tpl.get("is_light"))
    surface = tuple(tpl["surface_card"])
    elevated = tuple(tpl["surface_elevated"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    _draw_panel(draw, box, surface, border, radius=10, border_w=1)

    chrome_h = 40
    draw.rectangle((x0 + 1, y0 + 1, x1 - 1, y0 + chrome_h), fill=_rgba(elevated, 255))
    draw.line((x0 + 1, y0 + chrome_h, x1 - 1, y0 + chrome_h), fill=_rgba(border, 180), width=1)

    # Clean source URL & badge
    badge_lbl = f"已核验 · {badge_text}"
    bw = int(draw.textlength(badge_lbl, font=fonts["tiny"])) + 20
    draw.rounded_rectangle((x0 + 14, y0 + 8, x0 + 14 + bw, y0 + chrome_h - 8), radius=5, fill=_rgba(acc, 36), outline=_rgba(acc, 165), width=1)
    draw.text((x0 + 24, y0 + 11), badge_lbl, font=fonts["tiny"], fill=acc if not is_light else fg1)

    url_x = x0 + 26 + bw
    url_txt = f"SOURCE  |  {_short_host(source_url)}"
    if headline_hint:
        url_txt = f"{url_txt}    —    {headline_hint}"
    max_uw = (x1 - 92) - url_x
    u_disp = url_txt
    while len(u_disp) > 6 and draw.textlength(u_disp, font=fonts["tiny"]) > max(80, max_uw):
        u_disp = u_disp[:-1]
    draw.text((url_x, y0 + 11), u_disp, font=fonts["tiny"], fill=fg2)

    if len(plates) > 1:
        cnt_s = f"图 {img_idx + 1} / {len(plates)}"
        cw = draw.textlength(cnt_s, font=fonts["tiny"])
        draw.text((x1 - 16 - cw, y0 + 11), cnt_s, font=fonts["tiny"], fill=fg1)

    cap_h = 38
    ix0, iy0 = x0 + 8, y0 + chrome_h + 6
    iw, ih = w - 16, h - chrome_h - cap_h - 12
    if plates and 0 <= img_idx < len(plates):
        plate = plates[img_idx]
        if plate.size != (iw, ih):
            plate = plate.resize((iw, ih), Image.Resampling.LANCZOS)
        frame.paste(plate, (ix0, iy0))
        cap_txt = captions[img_idx] if img_idx < len(captions) else _short_host(source_url)
    else:
        draw.rectangle((ix0, iy0, ix0 + iw, iy0 + ih), fill=_rgba(elevated, 255))
        draw.text((ix0 + 28, iy0 + ih // 2 - 14), f"一手来源：{_short_host(source_url)}", font=fonts["body"], fill=fg2)
        cap_txt = _short_host(source_url)

    # Solid opaque caption strip
    draw.rectangle((x0 + 2, y1 - cap_h, x1 - 2, y1 - 2), fill=_rgba(surface, 255))
    draw.line((x0 + 1, y1 - cap_h, x1 - 1, y1 - cap_h), fill=_rgba(border, 120), width=1)
    c_disp = cap_txt
    while len(c_disp) > 6 and draw.textlength(c_disp, font=fonts["tiny"]) > (w - 36):
        c_disp = c_disp[:-1]
    draw.text((x0 + 16, y1 - cap_h + 9), c_disp, font=fonts["tiny"], fill=fg2)


def _render_subtitle_patch(
    W: int,
    H: int,
    is_landscape: bool,
    text: str,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> tuple[Image.Image, Image.Image, tuple[int, int]] | None:
    """Clean, dignified newsroom subtitle bar (zero neon border clutter)."""
    if not text:
        return None
    sub_bg = tuple(tpl["subtitle_bg"])
    sub_fg = tuple(tpl["subtitle_text"])
    border = tuple(tpl["card_border"])
    dummy = ImageDraw.Draw(Image.new("RGB", (1, 1)))
    max_w = (W - 220) if is_landscape else (W - 104)
    lines = _wrap_text(dummy, text, fonts["subtitle"], max_w, max_lines=2)
    if not lines:
        return None
    line_h = 44 if is_landscape else 46
    pad_x = 32 if is_landscape else 26
    pad_y = 12 if is_landscape else 14
    widest = max(int(dummy.textlength(ln, font=fonts["subtitle"])) for ln in lines)
    box_w = min(W - 80, widest + pad_x * 2)
    box_h = len(lines) * line_h + pad_y * 2
    bx0 = (W - box_w) // 2
    by0 = (H - 28 - box_h) if is_landscape else (H - 168 - box_h)

    patch = Image.new("RGBA", (box_w + 4, box_h + 4), (0, 0, 0, 0))
    pd = ImageDraw.Draw(patch, "RGBA")
    pd.rounded_rectangle((0, 0, box_w, box_h), radius=8, fill=_rgba(sub_bg, 232), outline=_rgba(border, 145), width=1)
    for i, ln in enumerate(lines):
        lw = pd.textlength(ln, font=fonts["subtitle"])
        lx = (box_w - lw) / 2.0
        ly = pad_y + i * line_h
        pd.text((lx, ly), ln, font=fonts["subtitle"], fill=sub_fg)
    return patch.convert("RGB"), patch.getchannel("A"), (bx0, by0)


def _pick_subtitle_at(cues: list[dict[str, Any]], local_sec: float) -> str:
    for c in cues:
        if float(c["start"]) - 0.04 <= local_sec <= float(c["end"]) + 0.10:
            return str(c["text"])
    return ""


# ==================== Serious Editorial Stage Builders ====================


def _build_intro_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    script_data: dict[str, Any],
    items: list[dict[str, Any]],
    thumbs: dict[int, Image.Image | None],
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    surface = tuple(tpl["surface_card"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    acc_live = tuple(tpl["accent_live"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    pad = 48 if is_landscape else 36
    top_y = 166 if is_landscape else 238

    eyebrow = script_data.get("opening_subtitle") or "一手出处 · 人物原话全核验"
    draw.text((pad, top_y), eyebrow, font=fonts["small"], fill=acc)

    ty = top_y + 38
    for ln in _wrap_text(draw, script_data.get("episode_title", ""), fonts["hero"], W - pad * 2, max_lines=2 if is_landscape else 3):
        draw.text((pad, ty), ln, font=fonts["hero"], fill=fg1)
        ty += 72 if is_landscape else 68

    draw.rectangle((pad, ty + 8, pad + 120, ty + 12), fill=_rgba(acc_live, 255))
    draw.line((pad + 132, ty + 10, W - pad, ty + 10), fill=_rgba(border, 150), width=1)

    grid_y = ty + 32
    if is_landscape:
        if len(items) > 4:
            # High-density 3x4 newsroom index ticker grid (shows all 12 items cleanly on open!)
            cols, gap_x, gap_y = 3, 18, 14
            shown = items[:12]
            rows_n = max(1, (len(shown) + cols - 1) // cols)
            card_w = (W - pad * 2 - gap_x * (cols - 1)) // cols
            card_h = min(132, max(98, (916 - grid_y - gap_y * (rows_n - 1)) // rows_n))
            for idx, it in enumerate(shown):
                r_i, c_i = divmod(idx, cols)
                cx = pad + c_i * (card_w + gap_x)
                cy = grid_y + r_i * (card_h + gap_y)
                _draw_panel(draw, (cx, cy, cx + card_w, cy + card_h), surface, border, radius=8, border_w=1)
                draw.rectangle((cx + 1, cy + 12, cx + 5, cy + card_h - 12), fill=_rgba(acc, 235))
                draw.text((cx + 16, cy + 12), f"{int(it['index']):02d}  |  {it.get('tag', '')}", font=fonts["tiny"], fill=acc)
                src_s = str(it.get("source_name") or "")[:16]
                sw_s = draw.textlength(src_s, font=fonts["tiny"])
                draw.text((cx + card_w - 14 - sw_s, cy + 12), src_s, font=fonts["tiny"], fill=fg2)
                hy = cy + 40
                for hl in _wrap_text(draw, it.get("headline", ""), fonts["small"], card_w - 30, max_lines=2):
                    draw.text((cx + 16, hy), hl, font=fonts["small"], fill=fg1)
                    hy += 28
        else:
            cols, gap_x, gap_y = 2, 24, 20
            card_w = (W - pad * 2 - gap_x) // cols
            card_h = 192
            for idx, it in enumerate(items[:4]):
                r_i, c_i = divmod(idx, cols)
                cx = pad + c_i * (card_w + gap_x)
                cy = grid_y + r_i * (card_h + gap_y)
                _draw_panel(draw, (cx, cy, cx + card_w, cy + card_h), surface, border, radius=10, border_w=1)
                th = thumbs.get(int(it["index"]))
                tx = cx + 18
                if th is not None:
                    tw, thh = th.size
                    frame.paste(th, (cx + 16, cy + (card_h - thh) // 2))
                    draw.rectangle((cx + 16, cy + (card_h - thh) // 2, cx + 16 + tw - 1, cy + (card_h - thh) // 2 + thh - 1), outline=_rgba(border, 160), width=1)
                    tx = cx + 16 + tw + 20
                draw.text((tx, cy + 18), f"{int(it['index']):02d}  |  {it.get('tag', '')}", font=fonts["small"], fill=acc)
                avail_w = (cx + card_w - 18) - tx
                hy = cy + 54
                for hl in _wrap_text(draw, it.get("headline", ""), fonts["body_bold"], avail_w, max_lines=2):
                    draw.text((tx, hy), hl, font=fonts["body_bold"], fill=fg1)
                    hy += 36
                m_fit = _wrap_text(draw, str(it.get("metric_badge") or it.get("source_name") or ""), fonts["tiny"], avail_w, max_lines=1)
                if m_fit:
                    draw.text((tx, cy + card_h - 34), m_fit[0], font=fonts["tiny"], fill=fg2)
    else:
        shown = items[:12] if len(items) > 4 else items[:4]
        card_w = W - pad * 2
        card_h = 92 if len(shown) > 4 else 196
        for idx, it in enumerate(shown):
            cy = grid_y + idx * (card_h + (10 if len(shown) > 4 else 18))
            if cy + card_h > H - 220:
                break
            _draw_panel(draw, (pad, cy, pad + card_w, cy + card_h), surface, border, radius=10, border_w=1)
            if len(shown) > 4:
                draw.text((pad + 16, cy + 12), f"{int(it['index']):02d} | {it.get('tag', '')}", font=fonts["tiny"], fill=acc)
                h1 = _wrap_text(draw, it.get("headline", ""), fonts["small"], card_w - 32, max_lines=1)
                if h1:
                    draw.text((pad + 16, cy + 44), h1[0], font=fonts["small"], fill=fg1)
            else:
                th = thumbs.get(int(it["index"]))
                tx = pad + 18
                if th is not None:
                    tw, thh = th.size
                    frame.paste(th, (pad + 16, cy + (card_h - thh) // 2))
                    tx = pad + 16 + tw + 18
                draw.text((tx, cy + 18), f"{int(it['index']):02d}  |  {it.get('tag', '')}", font=fonts["small"], fill=acc)
                avail_w = (pad + card_w - 18) - tx
                hy = cy + 54
                for hl in _wrap_text(draw, it.get("headline", ""), fonts["body_bold"], avail_w, max_lines=2):
                    draw.text((tx, hy), hl, font=fonts["body_bold"], fill=fg1)
                    hy += 36
                m_fit = _wrap_text(draw, str(it.get("metric_badge") or ""), fonts["tiny"], avail_w, max_lines=1)
                if m_fit:
                    draw.text((tx, cy + card_h - 34), m_fit[0], font=fonts["tiny"], fill=fg2)
    return frame


def _build_stinger_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    it: dict[str, Any],
    total_items: int,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    """Clean, calm broadcast chapter title card (zero oversized flashy numerals)."""
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    acc = tuple(tpl["accent_primary"])
    acc_live = tuple(tpl["accent_live"])
    border = tuple(tpl["card_border"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    pad = 120 if is_landscape else 56
    cy = H // 2 - 40
    eye = f"BRIEF {int(it['index']):02d} / {total_items:02d}   ·   {it.get('tag', '')}"
    draw.rectangle((pad, cy - 58, pad + 6, cy - 30), fill=_rgba(acc_live, 255))
    draw.text((pad + 20, cy - 56), eye, font=fonts["h2"], fill=acc)
    draw.line((pad, cy - 16, W - pad, cy - 16), fill=_rgba(border, 180), width=1)

    hy = cy + 10
    for ln in _wrap_text(draw, it.get("headline", ""), fonts["hero"], W - pad * 2, max_lines=2):
        draw.text((pad, hy), ln, font=fonts["hero"], fill=fg1)
        hy += 74 if is_landscape else 68

    src_line = f"一手出处：{_short_host(it.get('source_url', ''))}   ·   {it.get('metric_badge', '')}"
    sl = _wrap_text(draw, src_line, fonts["body"], W - pad * 2, max_lines=1)
    if sl:
        draw.text((pad, hy + 20), sl[0], font=fonts["body"], fill=fg2)
    return frame


def _build_fact_split_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    it: dict[str, Any],
    vp_box: tuple[int, int, int, int],
    plates: list[Image.Image],
    img_idx: int,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    """Fact Beat Part 1: Structured overview with calm crisp evidence preview + verified fact deck."""
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    surface = tuple(tpl["surface_card"])
    elevated = tuple(tpl["surface_elevated"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    _draw_static_viewport(
        frame, draw, vp_box, plates, it.get("evidence_captions") or [],
        it.get("source_url", ""), img_idx, tpl, fonts, badge_text="一手实证",
    )

    if is_landscape:
        dx0, dy0, dx1, dy1 = 1044, 152, W - 48, 914
    else:
        dx0, dy0, dx1, dy1 = 36, 774, W - 36, 1590
    dw = dx1 - dx0
    y = dy0

    # Category + metric line
    draw.text((dx0, y + 4), f"{int(it['index']):02d}  |  {it.get('tag', '')}", font=fonts["badge"], fill=acc)
    metric = str(it.get("metric_badge") or it.get("source_name") or "")
    mw_avail = dw - 190
    m_fit = _wrap_text(draw, metric, fonts["tiny"], max(80, mw_avail), max_lines=1)
    if m_fit:
        mw = draw.textlength(m_fit[0], font=fonts["tiny"])
        draw.text((dx1 - mw, y + 7), m_fit[0], font=fonts["tiny"], fill=fg2)

    y += 42
    for hl in _wrap_text(draw, it.get("headline", ""), fonts["headline"], dw, max_lines=3):
        draw.text((dx0, y), hl, font=fonts["headline"], fill=fg1)
        y += 52 if is_landscape else 48
    y += 10
    draw.line((dx0, y, dx1, y), fill=_rgba(border, 180), width=1)
    y += 22

    # Clean, calm verified fact cards
    for bi, btxt in enumerate((it.get("fact_bullets") or [])[:3]):
        blines = _wrap_text(draw, str(btxt), fonts["body"], dw - 76, max_lines=3)
        ch = max(92, 34 + len(blines) * 36)
        if y + ch > dy1 - 66:
            break
        _draw_panel(draw, (dx0, y, dx1, y + ch), surface, border, radius=8, border_w=1)
        draw.rectangle((dx0 + 1, y + 14, dx0 + 5, y + ch - 14), fill=_rgba(acc, 240))
        draw.text((dx0 + 20, y + 20), f"0{bi + 1}", font=fonts["mono"], fill=acc)
        ty = y + 18
        for bl in blines:
            draw.text((dx0 + 60, ty), bl, font=fonts["body"], fill=fg1)
            ty += 36
        y += ch + 18

    # Source footer
    src_y = dy1 - 52
    _draw_panel(draw, (dx0, src_y, dx1, dy1), elevated, border, radius=8, border_w=1)
    s_fit = _wrap_text(draw, f"核验出处：{it.get('source_name', '')}  ·  {_short_host(it.get('source_url', ''))}", fonts["tiny"], dw - 32, max_lines=1)
    if s_fit:
        draw.text((dx0 + 16, src_y + 16), s_fit[0], font=fonts["tiny"], fill=fg2)
    return frame


def _build_fact_fullscreen_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    it: dict[str, Any],
    full_box: tuple[int, int, int, int],
    full_plates: list[Image.Image],
    img_idx: int,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    """Fact Beat Part 2: FULL-SCREEN STATIC CRISP EVIDENCE FOCUS so viewers read every detail clearly."""
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    _draw_static_viewport(
        frame, draw, full_box, full_plates, it.get("evidence_captions") or [],
        it.get("source_url", ""), img_idx, tpl, fonts,
        badge_text="全屏实证细节",
        headline_hint=str(it.get("headline") or ""),
    )
    return frame


def _build_comparison_take_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    it: dict[str, Any],
    mini_thumb: Image.Image | None,
    show_verdict: bool,
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    """Take Beat: TRUE SIDE-BY-SIDE LEFT vs RIGHT QUOTE COMPARISON + Bottom Editorial Verdict."""
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    is_light = bool(tpl.get("is_light"))
    surface = tuple(tpl["surface_card"])
    elevated = tuple(tpl["surface_elevated"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    acc_q = tuple(tpl["accent_quote"])
    acc_live = tuple(tpl["accent_live"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    pad = 48 if is_landscape else 36
    q = it.get("quote") or {}
    cq = it.get("counter_quote") or {}
    verdict = str(it.get("verdict") or "")

    if is_landscape:
        # Top context strip (y=152..198)
        ctx_y = 152
        draw.text((pad, ctx_y + 6), f"{int(it['index']):02d}  ·  {it.get('headline', '')}", font=fonts["h2"], fill=fg1)
        src_r = _short_host(it.get("source_url", ""))
        sw_r = draw.textlength(src_r, font=fonts["tiny"])
        draw.text((W - pad - sw_r, ctx_y + 12), src_r, font=fonts["tiny"], fill=fg2)
        draw.line((pad, ctx_y + 48, W - pad, ctx_y + 48), fill=_rgba(border, 175), width=1)

        # Symmetric Side-by-Side Comparison Band (y=214..668, height 454px)
        cy0, cy1 = 214, 668
        mid_x = W // 2
        col_gap = 44
        lx0, lx1 = pad, mid_x - col_gap // 2
        rx0, rx1 = mid_x + col_gap // 2, W - pad
        col_w = lx1 - lx0

        # Center calm vertical divider + subtle 对照 pill
        draw.line((mid_x, cy0 + 16, mid_x, cy1 - 16), fill=_rgba(border, 180), width=1)
        draw.rounded_rectangle((mid_x - 28, (cy0 + cy1) // 2 - 18, mid_x + 28, (cy0 + cy1) // 2 + 18), radius=6, fill=_rgba(elevated, 255), outline=_rgba(border, 220), width=1)
        vs_w = draw.textlength("对照", font=fonts["tiny"])
        draw.text((mid_x - vs_w / 2, (cy0 + cy1) // 2 - 10), "对照", font=fonts["tiny"], fill=fg2)

        # ---- LEFT COLUMN: Primary / Author / Official Voice ----
        _draw_panel(draw, (lx0, cy0, lx1, cy1), elevated, border, radius=10, border_w=1)
        draw.rectangle((lx0 + 1, cy0 + 1, lx1 - 1, cy0 + 6), fill=_rgba(acc_q, 255))
        sp1 = str(q.get("speaker") or "当事人")
        init1 = (sp1.lstrip("@")[:1] or "A").upper()
        draw.rounded_rectangle((lx0 + 24, cy0 + 24, lx0 + 72, cy0 + 72), radius=8, fill=_rgba(acc_q, 240))
        iw1 = draw.textlength(init1, font=fonts["h2"])
        draw.text((lx0 + 48 - iw1 / 2, cy0 + 30), init1, font=fonts["h2"], fill=_contrast_ink(acc_q))
        draw.text((lx0 + 88, cy0 + 22), sp1, font=fonts["h2"], fill=fg1)
        draw.text((lx0 + 88, cy0 + 58), str(q.get("role") or "一手原话"), font=fonts["tiny"], fill=fg2)
        tag_l = "观点 A · 一手原话"
        tlw = int(draw.textlength(tag_l, font=fonts["tiny"])) + 20
        draw.rounded_rectangle((lx1 - 24 - tlw, cy0 + 26, lx1 - 24, cy0 + 56), radius=5, fill=_rgba(acc_q, 32), outline=_rgba(acc_q, 170), width=1)
        draw.text((lx1 - 14 - tlw, cy0 + 31), tag_l, font=fonts["tiny"], fill=acc_q if not is_light else fg1)

        draw.line((lx0 + 24, cy0 + 90, lx1 - 24, cy0 + 90), fill=_rgba(border, 130), width=1)
        ty = cy0 + 108
        for ql in _wrap_text(draw, f"“{q.get('zh', '')}”", fonts["quote"], col_w - 52, max_lines=5):
            draw.text((lx0 + 26, ty), ql, font=fonts["quote"], fill=fg1)
            ty += 42
        orig_en = str(q.get("original") or "").strip()
        if orig_en:
            oy0 = max(ty + 14, cy1 - 92)
            draw.rounded_rectangle((lx0 + 24, oy0, lx1 - 24, cy1 - 18), radius=6, fill=_rgba(surface, 255), outline=_rgba(border, 120), width=1)
            ey = oy0 + 12
            for el in _wrap_text(draw, f"Original: \"{orig_en}\"", fonts["tiny"], col_w - 76, max_lines=2):
                draw.text((lx0 + 36, ey), el, font=fonts["tiny"], fill=fg2)
                ey += 24

        # ---- RIGHT COLUMN: Counterpoint / Community Real-World Benchmark Voice ----
        _draw_panel(draw, (rx0, cy0, rx1, cy1), elevated, border, radius=10, border_w=1)
        draw.rectangle((rx0 + 1, cy0 + 1, rx1 - 1, cy0 + 6), fill=_rgba(acc, 255))
        if cq.get("zh"):
            sp2 = str(cq.get("speaker") or "社区一线")
            init2 = (sp2.lstrip("@")[:1] or "B").upper()
            draw.rounded_rectangle((rx0 + 24, cy0 + 24, rx0 + 72, cy0 + 72), radius=8, fill=_rgba(acc, 240))
            iw2 = draw.textlength(init2, font=fonts["h2"])
            draw.text((rx0 + 48 - iw2 / 2, cy0 + 30), init2, font=fonts["h2"], fill=_contrast_ink(acc))
            draw.text((rx0 + 88, cy0 + 22), sp2, font=fonts["h2"], fill=fg1)
            draw.text((rx0 + 88, cy0 + 58), str(cq.get("role") or "一线社区实测"), font=fonts["tiny"], fill=fg2)
            tag_r = "观点 B · 一线回应"
            trw = int(draw.textlength(tag_r, font=fonts["tiny"])) + 20
            draw.rounded_rectangle((rx1 - 24 - trw, cy0 + 26, rx1 - 24, cy0 + 56), radius=5, fill=_rgba(acc, 32), outline=_rgba(acc, 170), width=1)
            draw.text((rx1 - 14 - trw, cy0 + 31), tag_r, font=fonts["tiny"], fill=acc if not is_light else fg1)

            draw.line((rx0 + 24, cy0 + 90, rx1 - 24, cy0 + 90), fill=_rgba(border, 130), width=1)
            ty2 = cy0 + 108
            for ql in _wrap_text(draw, f"“{cq.get('zh', '')}”", fonts["quote"], col_w - 52, max_lines=6):
                draw.text((rx0 + 26, ty2), ql, font=fonts["quote"], fill=fg1)
                ty2 += 42
            # Subtle comparison prompt at bottom of right card
            draw.rounded_rectangle((rx0 + 24, cy1 - 74, rx1 - 24, cy1 - 18), radius=6, fill=_rgba(surface, 255), outline=_rgba(border, 120), width=1)
            draw.text((rx0 + 38, cy1 - 56), "两方并置对照：一手宣称与一线实测之间的落差，正是值得关注的核心信号。", font=fonts["tiny"], fill=fg2)
        else:
            draw.text((rx0 + 28, cy0 + 36), "核心实证要点回顾", font=fonts["h2"], fill=fg1)
            ty2 = cy0 + 96
            for b in (it.get("fact_bullets") or [])[:2]:
                for bl in _wrap_text(draw, "• " + str(b), fonts["body"], col_w - 56, max_lines=3):
                    draw.text((rx0 + 28, ty2), bl, font=fonts["body"], fill=fg2)
                    ty2 += 38
                ty2 += 12

        # ---- BOTTOM FULL-WIDTH BAND (y=690..910): Reference Thumbnail + Editorial Verdict ----
        vy0, vy1 = 690, 910
        vx0 = pad
        if mini_thumb is not None:
            tw, thh = mini_thumb.size
            _draw_panel(draw, (pad, vy0, pad + tw + 20, vy1), surface, border, radius=10, border_w=1)
            frame.paste(mini_thumb, (pad + 10, vy0 + (vy1 - vy0 - thh) // 2))
            vx0 = pad + tw + 40

        _draw_panel(draw, (vx0, vy0, W - pad, vy1), surface, acc_live if show_verdict else border, radius=10, border_w=2 if show_verdict else 1)
        draw.rectangle((vx0 + 1, vy0 + 14, vx0 + 7, vy1 - 14), fill=_rgba(acc_live if show_verdict else border, 255))
        draw.text((vx0 + 28, vy0 + 22), "编辑部判断  ·  EDITORIAL TAKE" if show_verdict else "编辑部观察  ·  分析中", font=fonts["badge"], fill=acc_live if show_verdict else fg2)
        vt_y = vy0 + 68
        body_v = verdict if show_verdict else "结合左右两方一手原话与实测差异，来看本质判断……"
        for vl in _wrap_text(draw, body_v, fonts["verdict"] if show_verdict else fonts["body"], (W - pad - vx0) - 56, max_lines=3):
            draw.text((vx0 + 28, vt_y), vl, font=fonts["verdict"] if show_verdict else fonts["body"], fill=fg1 if show_verdict else fg2)
            vt_y += 44
    else:
        # 9:16 Vertical Side-by-Side (Stacked cleanly together in one comparison container — no diagonal!)
        y = 224
        draw.text((pad, y), f"{int(it['index']):02d} · {it.get('headline', '')[:26]}", font=fonts["h2"], fill=fg1)
        y += 50
        # Quote A (top of comparison block)
        _draw_panel(draw, (pad, y, W - pad, y + 410), elevated, border, radius=10, border_w=1)
        draw.rectangle((pad + 1, y + 1, W - pad - 1, y + 6), fill=_rgba(acc_q, 255))
        draw.text((pad + 22, y + 20), f"观点 A · {q.get('speaker', '')}（{q.get('role', '')}）"[:38], font=fonts["small"], fill=acc_q if not is_light else fg1)
        ty = y + 64
        for ql in _wrap_text(draw, f"“{q.get('zh', '')}”", fonts["quote"], W - pad * 2 - 44, max_lines=6):
            draw.text((pad + 22, ty), ql, font=fonts["quote"], fill=fg1)
            ty += 44
        y += 426
        # Quote B (immediately paired below Quote A)
        if cq.get("zh"):
            _draw_panel(draw, (pad, y, W - pad, y + 340), elevated, border, radius=10, border_w=1)
            draw.rectangle((pad + 1, y + 1, W - pad - 1, y + 6), fill=_rgba(acc, 255))
            draw.text((pad + 22, y + 20), f"观点 B · {cq.get('speaker', '')}（{cq.get('role', '')}）"[:38], font=fonts["small"], fill=acc if not is_light else fg1)
            ty = y + 64
            for ql in _wrap_text(draw, f"“{cq.get('zh', '')}”", fonts["quote"], W - pad * 2 - 44, max_lines=5):
                draw.text((pad + 22, ty), ql, font=fonts["quote"], fill=fg1)
                ty += 44
            y += 358
        # Verdict below paired comparison
        _draw_panel(draw, (pad, y, W - pad, min(1570, y + 290)), surface, acc_live if show_verdict else border, radius=10, border_w=2 if show_verdict else 1)
        draw.rectangle((pad + 1, y + 14, pad + 7, min(1570, y + 290) - 14), fill=_rgba(acc_live, 255))
        draw.text((pad + 24, y + 20), "编辑部判断 · EDITORIAL TAKE", font=fonts["badge"], fill=acc_live)
        vt_y = y + 64
        for vl in _wrap_text(draw, verdict, fonts["verdict"], W - pad * 2 - 48, max_lines=4):
            draw.text((pad + 24, vt_y), vl, font=fonts["verdict"], fill=fg1)
            vt_y += 44

    return frame


def _build_outro_plate(
    base_bg: Image.Image,
    W: int,
    H: int,
    is_landscape: bool,
    script_data: dict[str, Any],
    items: list[dict[str, Any]],
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> Image.Image:
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    surface = tuple(tpl["surface_card"])
    elevated = tuple(tpl["surface_elevated"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    acc_live = tuple(tpl["accent_live"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    pad = 80 if is_landscape else 44
    y = 186 if is_landscape else 264
    draw.rectangle((pad, y + 4, pad + 6, y + 32), fill=_rgba(acc_live, 255))
    draw.text((pad + 20, y + 4), "本期复盘 · 一手出处归档", font=fonts["h2"], fill=acc)
    y += 52
    for hl in _wrap_text(draw, f"本期 {len(items)} 条一线动态，哪一条最影响你手上的项目？", fonts["hero"], W - pad * 2, max_lines=2):
        draw.text((pad, y), hl, font=fonts["hero"], fill=fg1)
        y += 72

    y += 14
    if is_landscape:
        if len(items) > 4:
            cols = 3
            gap_x, gap_y = 18, 12
            cw = (W - pad * 2 - gap_x * (cols - 1)) // cols
            ch = 58
            for idx, it in enumerate(items[:12]):
                r_i, c_i = divmod(idx, cols)
                cx = pad + c_i * (cw + gap_x)
                cy = y + r_i * (ch + gap_y)
                _draw_panel(draw, (cx, cy, cx + cw, cy + ch), surface, border, radius=7, border_w=1)
                draw.line([(cx + 14, cy + 29), (cx + 18, cy + 34), (cx + 25, cy + 24)], fill=_rgba(acc, 245), width=2)
                h1 = _wrap_text(draw, f"{int(it['index']):02d} {it.get('headline', '')}", fonts["small"], cw - 44, max_lines=1)
                if h1:
                    draw.text((cx + 34, cy + 16), h1[0], font=fonts["small"], fill=fg1)
            rows_n = (min(12, len(items)) + cols - 1) // cols
            y += rows_n * (ch + gap_y) + 14
        else:
            cw = (W - pad * 2 - 24) // 2
            for idx, it in enumerate(items[:4]):
                r_i, c_i = divmod(idx, 2)
                cx = pad + c_i * (cw + 24)
                cy = y + r_i * 92
                _draw_panel(draw, (cx, cy, cx + cw, cy + 74), surface, border, radius=8, border_w=1)
                draw.line([(cx + 18, cy + 37), (cx + 22, cy + 42), (cx + 30, cy + 32)], fill=_rgba(acc, 245), width=2)
                draw.text((cx + 42, cy + 25), it.get("index_label", "")[:10], font=fonts["small"], fill=acc)
                h1 = _wrap_text(draw, it.get("headline", ""), fonts["body"], cw - 208, max_lines=1)
                if h1:
                    draw.text((cx + 186, cy + 23), h1[0], font=fonts["body"], fill=fg1)
            y += 208
    else:
        for it in items[:6]:
            _draw_panel(draw, (pad, y, W - pad, y + 76), surface, border, radius=8, border_w=1)
            h1 = _wrap_text(draw, f"{int(it['index']):02d}  ·  {it.get('headline', '')}", fonts["body"], W - pad * 2 - 36, max_lines=1)
            if h1:
                draw.text((pad + 18, y + 22), h1[0], font=fonts["body"], fill=fg1)
            y += 88
        y += 14

    cta_h = min(195, max(136, H - y - 120)) if is_landscape else 320
    _draw_panel(draw, (pad, y, W - pad, y + cta_h), elevated, border, radius=10, border_w=1)
    draw.rectangle((pad + 1, y + 14, pad + 7, y + cta_h - 14), fill=_rgba(acc, 255))
    ty = y + 28
    for ln in _wrap_text(draw, script_data.get("outro_cta", ""), fonts["h2"], W - pad * 2 - 64, max_lines=5):
        draw.text((pad + 32, ty), ln, font=fonts["h2"], fill=fg1)
        ty += 42
    draw.text((pad + 32, y + cta_h - 38), f"{tpl.get('display_name', '')}  ·  所有一手链接与章节时间轴均已整理归档", font=fonts["tiny"], fill=fg2)
    return frame


def _render_cover_thumbnail(
    cover_out: Path,
    W: int,
    H: int,
    is_landscape: bool,
    base_bg: Image.Image,
    script_data: dict[str, Any],
    items: list[dict[str, Any]],
    thumbs: dict[int, Image.Image | None],
    tpl: dict[str, Any],
    fonts: dict[str, ImageFont.FreeTypeFont],
) -> None:
    """Restrained, authoritative editorial self-media cover thumbnail PNG."""
    frame = base_bg.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    surface = tuple(tpl["surface_card"])
    border = tuple(tpl["card_border"])
    acc = tuple(tpl["accent_primary"])
    acc_q = tuple(tpl["accent_quote"])
    acc_live = tuple(tpl["accent_live"])
    fg1 = tuple(tpl["text_primary"])
    fg2 = tuple(tpl["text_secondary"])

    pad = 64 if is_landscape else 48
    draw.rectangle((pad, 58, pad + 8, 102), fill=_rgba(acc_live, 255))
    badge = tpl.get("brand_badge", "前沿科技观察 · AI DAILY")
    draw.text((pad + 24, 60), badge, font=fonts["h2"], fill=fg1)
    bw = int(draw.textlength(badge, font=fonts["h2"])) + 36
    draw.text((pad + bw + 20, 64), f"|   {script_data.get('date_label', '')}", font=fonts["h2"], fill=fg2)

    f_cov = _font(80 if is_landscape else 70, "bold")
    ty = 148 if is_landscape else 174
    for ln in _wrap_text(draw, script_data.get("episode_title", ""), f_cov, W - pad * 2, max_lines=3):
        draw.text((pad, ty), ln, font=f_cov, fill=fg1)
        ty += 98 if is_landscape else 88

    draw.rectangle((pad, ty + 14, pad + 180, ty + 20), fill=_rgba(acc_live, 255))
    draw.line((pad + 196, ty + 17, W - pad, ty + 17), fill=_rgba(border, 175), width=2)
    draw.text((pad, ty + 38), script_data.get("opening_subtitle", ""), font=fonts["headline"], fill=acc_q if not tpl.get("is_light") else acc)

    strip_y = H - (430 if is_landscape else 720)
    cols = min(4, max(1, len(items)))
    if is_landscape:
        gap = 20
        cw = (W - pad * 2 - gap * (cols - 1)) // cols
        ch = 356
        for i, it in enumerate(items[:cols]):
            cx = pad + i * (cw + gap)
            _draw_panel(draw, (cx, strip_y, cx + cw, strip_y + ch), surface, border, radius=10, border_w=1)
            th = thumbs.get(int(it["index"]))
            if th is not None:
                fit = _make_cover_thumb_from_img(th, cw - 20, 210, tuple(tpl["bg_top"]))
                frame.paste(fit, (cx + 10, strip_y + 10))
            draw.text((cx + 14, strip_y + 234), it.get("index_label", ""), font=fonts["badge"], fill=acc)
            hl_y = strip_y + 268
            for hl in _wrap_text(draw, it.get("headline", ""), fonts["small"], cw - 28, max_lines=2):
                draw.text((cx + 14, hl_y), hl, font=fonts["small"], fill=fg1)
                hl_y += 28
    else:
        gap = 18
        cw = (W - pad * 2 - gap) // 2
        ch = 268
        for i, it in enumerate(items[:4]):
            r_i, c_i = divmod(i, 2)
            cx = pad + c_i * (cw + gap)
            cy = strip_y + r_i * (ch + gap)
            _draw_panel(draw, (cx, cy, cx + cw, cy + ch), surface, border, radius=10, border_w=1)
            th = thumbs.get(int(it["index"]))
            if th is not None:
                fit = _make_cover_thumb_from_img(th, cw - 20, 154, tuple(tpl["bg_top"]))
                frame.paste(fit, (cx + 10, cy + 10))
            draw.text((cx + 14, cy + 178), it.get("index_label", ""), font=fonts["badge"], fill=acc)
            hy = cy + 208
            for hl in _wrap_text(draw, it.get("headline", ""), fonts["tiny"], cw - 28, max_lines=2):
                draw.text((cx + 14, hy), hl, font=fonts["tiny"], fill=fg1)
                hy += 24

    cover_out.parent.mkdir(parents=True, exist_ok=True)
    frame.save(str(cover_out))


def _make_cover_thumb_from_img(src: Image.Image, tw: int, th: int, bg_rgb: tuple[int, int, int]) -> Image.Image:
    sw, sh = src.size
    canvas = Image.new("RGB", (tw, th), bg_rgb)
    scale = min(tw / max(1, sw), th / max(1, sh))
    fw, fh = max(16, int(round(sw * scale))), max(16, int(round(sh * scale)))
    canvas.paste(src.resize((fw, fh), Image.Resampling.LANCZOS), ((tw - fw) // 2, (th - fh) // 2))
    return canvas


# ==================== Main Render Pipeline ====================


def render_broadcast_mp4(
    script_data: dict[str, Any],
    audio_plan: dict[str, Any],
    tpl: dict[str, Any],
    aspect: str,
    evidence_root: Path,
    video_out: Path,
    cover_out: Path,
    ffmpeg_bin: str = "ffmpeg",
) -> dict[str, Any]:
    """Render rock-steady 1080p 24FPS editorial broadcast MP4 with full-screen evidence & side-by-side comparison."""
    is_landscape = aspect != "vertical-9x16"
    W, H = (1920, 1080) if is_landscape else (1080, 1920)
    FPS = int(audio_plan.get("fps") or 24)
    total_frames = int(audio_plan["total_frames"])
    chapters = audio_plan["chapters"]
    segments = audio_plan["segments"]
    master_wav = Path(audio_plan["master_wav"])
    items = script_data.get("items") or []
    item_by_idx = {int(it["index"]): it for it in items}

    bg_plate_rgb = tuple(tpl["bg_top"])
    border_rgb = tuple(tpl["card_border"])

    fonts = {
        "hero": _font(58 if is_landscape else 52, "bold"),
        "headline": _font(38 if is_landscape else 36, "bold"),
        "h2": _font(28 if is_landscape else 28, "bold"),
        "quote": _font(28 if is_landscape else 28, "bold"),
        "verdict": _font(30 if is_landscape else 29, "bold"),
        "body": _font(24 if is_landscape else 25, "regular"),
        "body_bold": _font(24 if is_landscape else 25, "bold"),
        "subtitle": _font(32 if is_landscape else 33, "bold"),
        "badge": _font(20 if is_landscape else 21, "bold"),
        "idx_bold": _font(19 if is_landscape else 21, "bold"),
        "idx": _font(18 if is_landscape else 19, "regular"),
        "small": _font(19 if is_landscape else 20, "bold"),
        "tiny": _font(17 if is_landscape else 18, "regular"),
        "mono": _font(19 if is_landscape else 20, "mono"),
    }

    base_bg = _build_newsroom_bg(W, H, tpl)

    # Viewport boxes: split preview + FULL-SCREEN EVIDENCE FOCUS
    split_vp_box = (48, 152, 1012, 914) if is_landscape else (36, 212, 1044, 754)
    full_vp_box = (48, 146, W - 48, 922) if is_landscape else (36, 212, W - 36, 1590)

    split_iw = (split_vp_box[2] - split_vp_box[0]) - 16
    split_ih = (split_vp_box[3] - split_vp_box[1]) - 90
    full_iw = (full_vp_box[2] - full_vp_box[0]) - 16
    full_ih = (full_vp_box[3] - full_vp_box[1]) - 90

    # Pre-bake rock-steady static LANCZOS evidence plates (both split & FULL-SCREEN!)
    split_plates: dict[int, list[Image.Image]] = {}
    full_plates: dict[int, list[Image.Image]] = {}
    intro_thumbs: dict[int, Image.Image | None] = {}
    mini_thumbs: dict[int, Image.Image | None] = {}
    cover_thumbs: dict[int, Image.Image | None] = {}
    evidence_image_count = 0

    for it in items:
        idx = int(it["index"])
        sp_list: list[Image.Image] = []
        fp_list: list[Image.Image] = []
        t_intro: Image.Image | None = None
        t_mini: Image.Image | None = None
        t_cov: Image.Image | None = None
        for rel in it.get("evidence_images") or []:
            p = Path(rel)
            if not p.is_absolute():
                p = evidence_root / rel
            sp = _prepare_static_evidence_plate(p, split_iw, split_ih, bg_plate_rgb, border_rgb)
            fp = _prepare_static_evidence_plate(p, full_iw, full_ih, bg_plate_rgb, border_rgb)
            if sp is not None and fp is not None:
                sp_list.append(sp)
                fp_list.append(fp)
                evidence_image_count += 1
                if t_intro is None:
                    t_intro = _make_cover_thumb(p, 214 if is_landscape else 184, 134 if is_landscape else 124, bg_plate_rgb)
                    t_mini = _make_cover_thumb(p, 272, 184, bg_plate_rgb)
                    t_cov = Image.open(p).convert("RGB")
        split_plates[idx] = sp_list
        full_plates[idx] = fp_list
        intro_thumbs[idx] = t_intro
        mini_thumbs[idx] = t_mini
        cover_thumbs[idx] = t_cov

    # Pre-render static scene plates (ZERO jitter, blistering fast!)
    intro_plate = _build_intro_plate(base_bg, W, H, is_landscape, script_data, items, intro_thumbs, tpl, fonts)
    outro_plate = _build_outro_plate(base_bg, W, H, is_landscape, script_data, items, tpl, fonts)

    item_plates: dict[int, dict[str, Any]] = {}
    for it in items:
        idx = int(it["index"])
        s_list = split_plates.get(idx, [])
        f_list = full_plates.get(idx, [])
        n_imgs = max(1, len(f_list))
        item_plates[idx] = {
            "stinger": _build_stinger_plate(base_bg, W, H, is_landscape, it, len(items), tpl, fonts),
            "fact_split": _build_fact_split_plate(base_bg, W, H, is_landscape, it, split_vp_box, s_list, 0, tpl, fonts),
            "fact_full": [
                _build_fact_fullscreen_plate(base_bg, W, H, is_landscape, it, full_vp_box, f_list, img_i, tpl, fonts)
                for img_i in range(n_imgs)
            ],
            "take_compare": _build_comparison_take_plate(base_bg, W, H, is_landscape, it, mini_thumbs.get(idx), False, tpl, fonts),
            "take_verdict": _build_comparison_take_plate(base_bg, W, H, is_landscape, it, mini_thumbs.get(idx), True, tpl, fonts),
        }

    # Export clean editorial cover PNG
    _render_cover_thumbnail(cover_out, W, H, is_landscape, base_bg, script_data, items, cover_thumbs, tpl, fonts)

    video_out.parent.mkdir(parents=True, exist_ok=True)
    ff_log = video_out.parent / f".ffmpeg_{video_out.stem}.log"
    ff_cmd = [
        ffmpeg_bin,
        "-y",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-vcodec",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        f"{W}x{H}",
        "-r",
        str(FPS),
        "-i",
        "pipe:0",
        "-i",
        str(master_wav),
        "-af",
        "loudnorm=I=-16:TP=-1.5:LRA=9",
        "-c:v",
        "libx264",
        "-preset",
        "superfast",
        "-crf",
        "19",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-shortest",
        "-movflags",
        "+faststart",
        str(video_out),
    ]

    fade_frames = max(3, int(round(FPS * 0.18)))

    with ff_log.open("wb") as log_fp:
        ff = subprocess.Popen(ff_cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=log_fp)
        assert ff.stdin is not None

        global_frame = 0
        sub_patch_cache: dict[str, tuple[Image.Image, Image.Image, tuple[int, int]] | None] = {}
        hdr_strip_h = 136 if is_landscape else 194
        hdr_bg_strip = base_bg.crop((0, 0, W, hdr_strip_h))
        cached_hdr_strip: Image.Image | None = None

        for seg in segments:
            n_frames = int(seg["n_frames"])
            phase = seg["phase"]
            ch_idx = int(seg["chapter_idx"])
            cues = seg["subtitles"]
            item_idx = int(seg["item_index"])
            p_bundle = item_plates.get(item_idx)

            for fi in range(n_frames):
                t_local = fi / float(FPS)
                local_prog = fi / float(max(1, n_frames - 1))

                # Select rock-steady plate with subtle, calm 0.28s cross-fade transitions
                if phase == "intro":
                    if fi < fade_frames:
                        frame = Image.blend(base_bg, intro_plate, _smoothstep(fi / float(fade_frames)))
                    else:
                        frame = intro_plate.copy()
                elif phase == "fact" and p_bundle is not None:
                    stinger_frames = int(round(FPS * 0.28))
                    split_ratio = 0.24 if n_frames < FPS * 16 else 0.32
                    split_end = max(stinger_frames + fade_frames + 8, int(round(n_frames * split_ratio)))
                    full_list: list[Image.Image] = p_bundle["fact_full"]
                    n_full = len(full_list)

                    if fi < stinger_frames:
                        frame = p_bundle["stinger"].copy()
                    elif fi < stinger_frames + fade_frames:
                        a = _smoothstep((fi - stinger_frames) / float(fade_frames))
                        frame = Image.blend(p_bundle["stinger"], p_bundle["fact_split"], a)
                    elif fi < split_end:
                        frame = p_bundle["fact_split"].copy()
                    elif fi < split_end + fade_frames:
                        a = _smoothstep((fi - split_end) / float(fade_frames))
                        frame = Image.blend(p_bundle["fact_split"], full_list[0], a)
                    else:
                        # FULL-SCREEN STATIC EVIDENCE FOCUS (cycles cleanly across all story images)
                        rem_span = max(1, n_frames - (split_end + fade_frames))
                        full_prog = (fi - (split_end + fade_frames)) / float(rem_span)
                        scaled = full_prog * n_full
                        img_i = min(n_full - 1, int(scaled))
                        sub_f = scaled - img_i
                        if img_i + 1 < n_full and sub_f > 0.90:
                            ba = _smoothstep((sub_f - 0.90) / 0.10)
                            frame = Image.blend(full_list[img_i], full_list[img_i + 1], ba)
                        else:
                            frame = full_list[img_i].copy()
                elif phase == "take" and p_bundle is not None:
                    verdict_at = int(round(n_frames * 0.44))
                    if fi < fade_frames:
                        prev_img = p_bundle["fact_full"][-1]
                        frame = Image.blend(prev_img, p_bundle["take_compare"], _smoothstep(fi / float(fade_frames)))
                    elif fi < verdict_at:
                        frame = p_bundle["take_compare"].copy()
                    elif fi < verdict_at + fade_frames:
                        a = _smoothstep((fi - verdict_at) / float(fade_frames))
                        frame = Image.blend(p_bundle["take_compare"], p_bundle["take_verdict"], a)
                    else:
                        frame = p_bundle["take_verdict"].copy()
                else:
                    if fi < fade_frames:
                        frame = Image.blend(base_bg, outro_plate, _smoothstep(fi / float(fade_frames)))
                    else:
                        frame = outro_plate.copy()

                # Persistent Header + Segmented Chapter Progress Index Dock (crisp, updated at 12Hz)
                if cached_hdr_strip is None or fi == 0 or (global_frame % 2 == 0):
                    cached_hdr_strip = hdr_bg_strip.copy()
                    hdraw = ImageDraw.Draw(cached_hdr_strip, "RGBA")
                    _draw_header_and_chapter_index(
                        hdraw, W, is_landscape, global_frame, total_frames, FPS,
                        chapters, ch_idx, phase, script_data.get("date_label", ""), tpl, fonts,
                        item_idx=item_idx, total_items=len(items),
                    )
                frame.paste(cached_hdr_strip, (0, 0))

                # SentenceBoundary-locked crisp subtitle capsule
                sub_txt = _pick_subtitle_at(cues, t_local)
                if sub_txt:
                    if sub_txt not in sub_patch_cache:
                        sub_patch_cache[sub_txt] = _render_subtitle_patch(W, H, is_landscape, sub_txt, tpl, fonts)
                    patch = sub_patch_cache[sub_txt]
                    if patch is not None:
                        p_rgb, p_a, p_pos = patch
                        frame.paste(p_rgb, p_pos, p_a)

                ff.stdin.write(frame.tobytes())
                global_frame += 1

        ff.stdin.close()
        ret = ff.wait(timeout=180)

    err_text = ff_log.read_text(encoding="utf-8", errors="ignore").strip() if ff_log.is_file() else ""
    try:
        ff_log.unlink(missing_ok=True)
    except Exception:
        pass
    if ret != 0 or not video_out.is_file():
        raise RuntimeError(f"FFmpeg 广播成片导出失败 (code={ret}): {err_text[-400:]}")

    return {
        "video_spec": f"{W}x{H} @ {FPS}fps (H.264 CRF19 · -16 LUFS)",
        "duration_sec": round(total_frames / float(FPS), 1),
        "evidence_image_count": evidence_image_count,
        "video_path": str(video_out),
        "cover_path": str(cover_out),
    }
