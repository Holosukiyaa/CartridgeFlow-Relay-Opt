"""Room 02 · 视觉与角色生产房 (lock_character_cast -> render_comic_panels)."""

from __future__ import annotations

import base64
import hashlib
import io
import math
from datetime import datetime
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageDraw

from .common import (
    GEMINI_BASE_URL,
    HERE,
    _load_api_config,
    _load_cjk_font,
    _resolve_gemini_key,
    _save_to_shared_media_vault,
    _wrap_text_lines,
)

ACT_PALETTES: dict[int, tuple[tuple[int, int, int], tuple[int, int, int], tuple[int, int, int]]] = {
    1: ((12, 22, 46), (26, 48, 86), (96, 165, 250)),     # Act 1: Cold CRT blue flash-forward
    2: ((72, 46, 26), (138, 92, 46), (251, 191, 36)),    # Act 2: Warm 05:30 morning amber / sweet start
    3: ((34, 42, 62), (68, 76, 102), (167, 139, 250)),   # Act 3: Stylish cool daylight / deceptive persona
    4: ((30, 38, 34), (56, 68, 56), (245, 158, 11)),     # Act 4: Oppressive exam green-olive tension
    5: ((10, 18, 36), (18, 34, 66), (56, 189, 248)),     # Act 5: Dead-cold blue reckoning screen
    6: ((22, 20, 26), (42, 38, 48), (226, 232, 240)),    # Act 6: Dimmed bedroom quiet still-life
}


def _call_gemini_image(
    key: str,
    prompt: str,
    aspect_ratio: str,
    ref_paths: list[str],
    out_png: Path,
    model: str = "",
    diag: dict[str, str] | None = None,
) -> bool:
    import httpx

    cfg = _load_api_config()
    base = str(cfg.get("base_url") or GEMINI_BASE_URL).rstrip("/")
    img_model = model or str(((cfg.get("models") or {}).get("image") or {}).get("model") or "gemini-nano-banana-3")

    parts: list[dict[str, Any]] = []
    for rp in ref_paths[:6]:
        p = Path(rp)
        if p.is_file():
            b64 = base64.b64encode(p.read_bytes()).decode("ascii")
            mime = "image/png" if p.suffix.lower() == ".png" else "image/jpeg"
            parts.append({"inlineData": {"mimeType": mime, "data": b64}})
    parts.append({"text": f"{prompt}\n[Aspect ratio: {aspect_ratio}]"})

    body: dict[str, Any] = {
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {
            "responseModalities": ["IMAGE", "TEXT"],
            "imageConfig": {"aspectRatio": aspect_ratio},
        },
    }
    url = f"{base}/models/{img_model}:generateContent"
    try:
        with httpx.Client(timeout=95.0) as client:
            hdrs = {"X-goog-api-key": key}
            r = client.post(url, headers=hdrs, json=body)
            if r.status_code >= 400 and r.status_code != 429:
                body["generationConfig"].pop("imageConfig", None)
                r = client.post(url, headers=hdrs, json=body)
            if r.status_code >= 400:
                if diag is not None:
                    diag["code"] = str(r.status_code)
                    diag["reason"] = "free_tier_quota_zero" if r.status_code == 429 else f"http_{r.status_code}"
                return False
            resp = r.json()
        for cand in resp.get("candidates") or []:
            for pt in ((cand.get("content") or {}).get("parts")) or []:
                inl = pt.get("inlineData") or pt.get("inline_data")
                if isinstance(inl, dict) and inl.get("data"):
                    raw = base64.b64decode(inl["data"])
                    im = Image.open(io.BytesIO(raw)).convert("RGB")
                    im.save(out_png, "PNG")
                    return True
    except Exception as exc:
        if diag is not None:
            diag["reason"] = str(exc)[:120]
        return False
    return False


def _render_stylized_comic_panel(shot: dict[str, Any], bp: dict[str, Any], width: int, height: int, out_png: Path) -> None:
    """High-craft atmospheric 2D anime/comic storyboard panel with authentic Chinese in-scene UI props."""
    act = int(shot.get("act") or 2)
    c_top, c_bot, accent = ACT_PALETTES.get(act, ACT_PALETTES[2])
    if shot.get("bgm_mood") == "knife_vacuum":
        c_top, c_bot, accent = (38, 22, 28), (18, 20, 28), (248, 113, 113)

    # Vertical gradient backdrop
    arr = np.zeros((height, width, 3), dtype=np.uint8)
    ys = np.linspace(0.0, 1.0, height, dtype=np.float32)[:, None]
    for ch in range(3):
        arr[:, :, ch] = np.clip(c_top[ch] * (1.0 - ys) + c_bot[ch] * ys, 0, 255).astype(np.uint8)
    # Subtle anime halftone / paper grain
    rng = np.random.default_rng(abs(hash(shot["id"])) % 100000)
    grain = rng.integers(-6, 7, size=(height, width, 1), dtype=np.int16)
    arr = np.clip(arr.astype(np.int16) + grain, 0, 255).astype(np.uint8)
    img = Image.fromarray(arr, mode="RGB")
    draw = ImageDraw.Draw(img, "RGBA")

    # Atmospheric light cone / comic speed/focus geometry
    cx, cy = width // 2, int(height * 0.42)
    for r, a in ((int(width * 0.48), 26), (int(width * 0.34), 38), (int(width * 0.22), 54)):
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(accent[0], accent[1], accent[2], a))

    # Crisp manga panel inner frame
    pad = int(min(width, height) * 0.042)
    draw.rounded_rectangle(
        [pad, pad, width - pad, height - pad],
        radius=20,
        outline=(255, 252, 244, 58),
        width=3,
    )

    # Stylized character silhouette + prop focal visual in upper-middle frame
    sil_col = (16, 18, 26, 224)
    rim_col = (accent[0], accent[1], accent[2], 190)
    if act in (1, 5):
        # Monitor blue glow casting on protagonist seated silhouette
        mon_w, mon_h = int(width * 0.68), int(height * 0.24)
        mx0, my0 = (width - mon_w) // 2, int(height * 0.16)
        draw.rounded_rectangle([mx0, my0, mx0 + mon_w, my0 + mon_h], radius=14, fill=(14, 34, 72, 245), outline=rim_col, width=4)
        draw.rectangle([mx0 + 14, my0 + 14, mx0 + mon_w - 14, my0 + mon_h - 14], fill=(22, 62, 126, 235))
        # Seated figure head & shoulders in foreground
        draw.ellipse([cx - 64, int(height * 0.44), cx + 64, int(height * 0.44) + 128], fill=sil_col, outline=rim_col, width=3)
        draw.pieslice([cx - 140, int(height * 0.53), cx + 140, int(height * 0.74)], 180, 360, fill=sil_col)
    elif act == 2 and shot.get("bgm_mood") == "warm":
        # Warm kitchen window light + stainless lunchbox illustration
        draw.polygon([(pad + 20, pad + 20), (int(width * 0.58), pad + 20), (int(width * 0.78), int(height * 0.56)), (pad + 20, int(height * 0.52))], fill=(254, 240, 199, 32))
        bx, by = cx, int(height * 0.34)
        draw.rounded_rectangle([bx - 120, by - 58, bx + 120, by + 68], radius=22, fill=(198, 206, 214, 240), outline=(52, 58, 68, 255), width=4)
        draw.rounded_rectangle([bx - 128, by - 78, bx + 128, by - 36], radius=14, fill=(224, 230, 236, 250), outline=(52, 58, 68, 255), width=4)
        draw.arc([bx - 64, by - 122, bx + 64, by - 48], 180, 360, fill=(68, 76, 88, 255), width=8)
    elif act == 6:
        # Quiet dimmed desk horizon + dented lunchbox + glowing smartphone on right
        desk_y = int(height * 0.54)
        draw.rectangle([pad + 4, desk_y, width - pad - 4, height - pad - 4], fill=(28, 26, 34, 235))
        draw.line([(pad + 4, desk_y), (width - pad - 4, desk_y)], fill=(148, 163, 184, 95), width=3)
        # Dented lunchbox left
        draw.rounded_rectangle([int(width * 0.16), desk_y - 76, int(width * 0.42), desk_y + 6], radius=16, fill=(156, 166, 178, 220), outline=(42, 46, 56, 255), width=3)
        # Glowing smartphone right
        draw.rounded_rectangle([int(width * 0.58), desk_y - 34, int(width * 0.84), desk_y + 18], radius=10, fill=(241, 245, 249, 235), outline=(56, 189, 248, 255), width=3)
    else:
        # Expressive protagonist bust + ink rim light
        head_r = int(min(width, height) * 0.115)
        hy = int(height * 0.28)
        draw.ellipse([cx - head_r, hy - head_r, cx + head_r, hy + head_r], fill=sil_col, outline=rim_col, width=4)
        # Black-rimmed glasses signature detail
        gw = int(head_r * 0.46)
        draw.rectangle([cx - gw - 8, hy - 12, cx - 8, hy + 14], outline=(248, 250, 252, 210), width=3)
        draw.rectangle([cx + 8, hy - 12, cx + gw + 8, hy + 14], outline=(248, 250, 252, 210), width=3)
        draw.line([(cx - 8, hy), (cx + 8, hy)], fill=(248, 250, 252, 210), width=3)
        draw.pieslice([cx - int(head_r * 2.1), hy + head_r - 12, cx + int(head_r * 2.1), hy + int(head_r * 3.6)], 180, 360, fill=sil_col, outline=rim_col, width=3)

    # Top badge (Act + Shot code)
    f_tag = _load_cjk_font(max(18, int(min(width, height) * 0.026)), bold=True)
    f_big = _load_cjk_font(max(30, int(min(width, height) * 0.052)), bold=True)
    f_med = _load_cjk_font(max(22, int(min(width, height) * 0.033)), bold=True)
    f_sm = _load_cjk_font(max(17, int(min(width, height) * 0.024)), bold=False)

    act_badge = f"{bp['ep_code']} · 第{act}幕 {shot['act_name']}  #{shot['index']:02d}"
    bw = draw.textbbox((0, 0), act_badge, font=f_tag)[2] + 32
    draw.rounded_rectangle([pad + 18, pad + 18, pad + 18 + bw, pad + 60], radius=10, fill=(12, 14, 22, 195), outline=(accent[0], accent[1], accent[2], 170), width=2)
    draw.text((pad + 34, pad + 26), act_badge, font=f_tag, fill=(248, 250, 252, 245))

    # Diegetic Chinese in-scene UI / Prop Card (authentic visual anchor!)
    ui = shot.get("ui_overlay") or {}
    u_type = ui.get("type") or "prop_tag"
    card_w = int(width * 0.80)
    card_x = (width - card_w) // 2
    card_y = int(height * 0.52) if height > width else int(height * 0.44)

    if u_type in ("score_glitch", "score_freeze"):
        card_h = 178
        bg_c = (15, 29, 64, 242)
        bd_c = (239, 68, 68, 255) if u_type == "score_glitch" else (56, 189, 248, 255)
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=16, fill=bg_c, outline=bd_c, width=4)
        if u_type == "score_glitch":
            # Chromatic aberration double-stroke effect
            draw.text((cx - 3, card_y + 34), str(ui.get("title") or ""), font=f_big, fill=(244, 63, 94, 210), anchor="mt")
            draw.text((cx + 3, card_y + 34), str(ui.get("title") or ""), font=f_big, fill=(34, 211, 238, 210), anchor="mt")
        draw.text((cx, card_y + 34), str(ui.get("title") or ""), font=f_big, fill=(255, 255, 255, 255), anchor="mt")
        draw.text((cx, card_y + 118), str(ui.get("body") or ui.get("badge") or ""), font=f_med, fill=(186, 230, 253, 240), anchor="mt")
    elif u_type == "wechat_pay":
        card_h = 166
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=16, fill=(247, 156, 52, 244), outline=(255, 237, 213, 220), width=3)
        draw.text((card_x + 28, card_y + 22), str(ui.get("title") or "微信转账"), font=f_med, fill=(255, 255, 255, 255))
        draw.text((card_x + 28, card_y + 66), str(ui.get("amount") or "¥800.00"), font=f_big, fill=(255, 255, 255, 255))
        draw.text((card_x + 28, card_y + 126), f"已收款 · {ui.get('note') or ''}", font=f_sm, fill=(255, 247, 237, 235))
    elif u_type == "checkout":
        card_h = 162
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=16, fill=(255, 255, 255, 242), outline=(239, 68, 68, 235), width=3)
        draw.text((card_x + 28, card_y + 20), str(ui.get("title") or "订单确认"), font=f_med, fill=(24, 24, 27, 255))
        draw.text((card_x + 28, card_y + 68), str(ui.get("amount") or ""), font=f_big, fill=(220, 38, 38, 255))
        draw.text((card_x + card_w - 28, card_y + 122), str(ui.get("status") or "已支付"), font=f_med, fill=(220, 38, 38, 230), anchor="ra")
    elif u_type == "wechat_ending":
        card_h = 166
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=18, fill=(248, 250, 252, 242), outline=(34, 197, 94, 230), width=3)
        draw.rounded_rectangle([card_x + 22, card_y + 20, card_x + 62, card_y + 60], radius=10, fill=(34, 197, 94, 255))
        draw.text((card_x + 42, card_y + 40), "微", font=f_med, fill=(255, 255, 255, 255), anchor="mm")
        draw.text((card_x + 78, card_y + 26), str(ui.get("title") or "微信消息"), font=f_med, fill=(15, 23, 42, 255))
        msg_lines = _wrap_text_lines(draw, str(ui.get("body") or ""), f_sm, card_w - 56, max_lines=2)
        for li, ln in enumerate(msg_lines):
            draw.text((card_x + 26, card_y + 78 + li * 34), ln, font=f_sm, fill=(51, 65, 85, 255))
    elif u_type == "omr_sheet":
        card_h = 162
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=14, fill=(252, 250, 245, 244), outline=(30, 41, 59, 240), width=3)
        draw.text((card_x + 26, card_y + 18), str(ui.get("title") or "答题卡涂黑"), font=f_med, fill=(185, 28, 28, 255))
        for col_i in range(7):
            bx = card_x + 36 + col_i * ((card_w - 72) // 7)
            for opt_i, ch in enumerate(("A", "B", "C", "D")):
                by = card_y + 66 + opt_i * 22
                filled = ch == "C"
                draw.rectangle([bx, by, bx + 28, by + 15], fill=(15, 23, 42, 255) if filled else (241, 245, 249, 255), outline=(100, 116, 139, 220), width=1)
    else:
        card_h = 148
        is_knife = u_type == "knife_cut"
        bg_c = (38, 14, 20, 232) if is_knife else (18, 22, 34, 225)
        bd_c = (248, 113, 113, 235) if is_knife else (accent[0], accent[1], accent[2], 195)
        draw.rounded_rectangle([card_x, card_y, card_x + card_w, card_y + card_h], radius=16, fill=bg_c, outline=bd_c, width=3)
        draw.text((card_x + 26, card_y + 22), str(ui.get("title") or shot["act_name"]), font=f_med, fill=(255, 255, 255, 255))
        body_lines = _wrap_text_lines(draw, str(ui.get("body") or shot["visual"][:38]), f_sm, card_w - 52, max_lines=2)
        for li, ln in enumerate(body_lines):
            draw.text((card_x + 26, card_y + 68 + li * 34), ln, font=f_sm, fill=(226, 232, 240, 235))

    # Subtle bottom-safe vignette so burned subtitles pop crisply
    for k in range(180):
        alpha = int(175 * (k / 180.0))
        y = height - 180 + k
        draw.line([(0, y), (width, y)], fill=(8, 10, 16, alpha))

    img.convert("RGB").save(out_png, "PNG")


def _make_contact_sheet(panel_paths: list[Path], out_png: Path) -> None:
    imgs = [Image.open(p).convert("RGB") for p in panel_paths[:16] if p.is_file()]
    if not imgs:
        return
    cols = 4 if len(imgs) >= 4 else len(imgs)
    rows = math.ceil(len(imgs) / cols)
    tw, th = 220, int(220 * imgs[0].height / max(1, imgs[0].width))
    gap = 10
    sheet = Image.new("RGB", (cols * tw + (cols + 1) * gap, rows * th + (rows + 1) * gap), (20, 22, 30))
    for i, im in enumerate(imgs):
        r, c = divmod(i, cols)
        sheet.paste(im.resize((tw, th), Image.Resampling.LANCZOS), (gap + c * (tw + gap), gap + r * (th + gap)))
    sheet.save(out_png, "PNG")



def _build_style_prefix(script_pack: dict[str, Any]) -> str:
    return (
        "Flat warm-muted 2D Chinese realistic urban anime-comic vertical illustration, crisp dark ink linework, "
        "subtle film grain, expressive grounded indoor lighting, cinematic framing. "
        f"Keep character appearance 100% consistent with reference image: {script_pack.get('protagonist', '')}. "
        f"Recurring emotional prop: {script_pack.get('warm_prop', '')}. "
        "No speech bubbles, no text overlays, no watermarks, clean storytelling anime frame."
    )


def lock_character_cast(
    audited_script: dict[str, Any],
    visual_mode: str = "auto_gemini_or_comic",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 4 (Cast & Prop Lock): Generate or reuse protagonist + warm-prop anchor in shared media_vault."""
    key, key_src = _resolve_gemini_key()
    use_gemini = bool(key) and visual_mode in ("auto_gemini_or_comic", "gemini_banana3", "gemini_omni_hybrid")
    cache_dir = HERE / "out" / "panels_cache"
    cache_dir.mkdir(parents=True, exist_ok=True)
    style_prefix = _build_style_prefix(audited_script)

    ref_paths: list[str] = []
    gemini_diag: dict[str, str] = {}
    cache_hit = False
    engine_used = "local_skip_no_key"

    if use_gemini:
        char_hash = hashlib.sha256(
            f"char_v2|{audited_script.get('ep_code')}|{audited_script.get('protagonist')}|{audited_script.get('warm_prop')}".encode()
        ).hexdigest()[:12]
        char_png = cache_dir / f"char_anchor_{char_hash}.png"
        if char_png.is_file():
            cache_hit = True
            engine_used = "gemini-nano-banana-3 (命中定妆缓存 · $0)"
            ref_paths.append(str(char_png.resolve()))
        else:
            char_prompt = (
                f"{style_prefix} Clean medium shot portrait of the protagonist standing beside a wooden table holding "
                f"{audited_script.get('warm_prop', '')}, clear facial features, black-rimmed glasses, clothing texture clearly visible."
            )
            if _call_gemini_image(key, char_prompt, aspect_ratio, [], char_png, diag=gemini_diag):
                engine_used = "gemini-nano-banana-3"
                ref_paths.append(str(char_png.resolve()))
                _save_to_shared_media_vault(
                    "life-dungeon-cast",
                    f"cast_{audited_script.get('episode_topic', 'ep')}",
                    f"{audited_script.get('title', '人生副本')} · 主角与温情道具定妆",
                    "character",
                    char_png,
                    char_prompt,
                )
            else:
                engine_used = f"fallback ({gemini_diag.get('reason') or 'api_unavailable'})"

    return {
        "ok": True,
        "title": audited_script.get("title"),
        "protagonist": audited_script.get("protagonist"),
        "warm_prop": audited_script.get("warm_prop"),
        "engine_used": engine_used,
        "cache_hit": cache_hit,
        "gemini_key_status": key_src,
        "quota_exhausted": gemini_diag.get("reason") == "free_tier_quota_zero",
        "vault_id": "life-dungeon-cast",
        "ref_paths": ref_paths,
        "preview_path": ref_paths[0] if ref_paths else "",
        "style_prefix": style_prefix,
    }


def render_comic_panels(
    audited_script: dict[str, Any],
    cast_pack: dict[str, Any],
    visual_mode: str = "auto_gemini_or_comic",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 5 (Batch Panel Render): Render all episode panels locked to cast_pack ref_paths with prompt-hash cache."""
    shots = list(audited_script.get("shots") or [])
    if not shots:
        raise RuntimeError("上游剧本包缺少分镜列表。")

    key, key_src = _resolve_gemini_key()
    use_gemini = bool(key) and visual_mode in ("auto_gemini_or_comic", "gemini_banana3", "gemini_omni_hybrid")
    gemini_quota_exhausted = bool((cast_pack or {}).get("quota_exhausted"))
    ref_paths = [str(p) for p in ((cast_pack or {}).get("ref_paths") or []) if p and Path(str(p)).is_file()]
    style_prefix = str((cast_pack or {}).get("style_prefix") or _build_style_prefix(audited_script))

    w, h = (1280, 720) if aspect_ratio == "16:9" else (720, 1280)
    cache_dir = HERE / "out" / "panels_cache"
    cache_dir.mkdir(parents=True, exist_ok=True)
    gemini_diag: dict[str, str] = {}

    panels: list[dict[str, Any]] = []
    panel_paths: list[Path] = []
    gemini_count = 0
    cache_hits = 0

    for sh in shots:
        full_prompt = f"{style_prefix} Scene: {sh['visual']} Mood: Act {sh['act']} ({sh['act_name']})."
        mode_tag = "banana3" if (use_gemini and not gemini_quota_exhausted) else "comic"
        hsh = hashlib.sha256(f"{mode_tag}|{aspect_ratio}|{sh['id']}|{full_prompt}".encode()).hexdigest()[:12]
        out_png = cache_dir / f"{audited_script.get('episode_topic', 'ep')}_{sh['id']}_{mode_tag}_{hsh}.png"
        engine_used = "local_comic"

        if use_gemini and not gemini_quota_exhausted:
            if out_png.is_file():
                engine_used = "gemini-nano-banana-3 (cache)"
                gemini_count += 1
                cache_hits += 1
            elif _call_gemini_image(key, full_prompt, aspect_ratio, ref_paths, out_png, diag=gemini_diag):
                engine_used = "gemini-nano-banana-3"
                gemini_count += 1
            else:
                if gemini_diag.get("reason") == "free_tier_quota_zero":
                    gemini_quota_exhausted = True
                _render_stylized_comic_panel(sh, audited_script, w, h, out_png)
        else:
            _render_stylized_comic_panel(sh, audited_script, w, h, out_png)

        panel_paths.append(out_png)
        panels.append({
            "id": sh["id"],
            "index": sh["index"],
            "act": sh["act"],
            "image_path": str(out_png.resolve()),
            "engine": engine_used,
            "camera": sh.get("camera") or "zoom_in",
            "visual": sh["visual"],
        })

    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    sheet_png = HERE / "out" / f"contact_sheet_{stamp}.png"
    _make_contact_sheet(panel_paths, sheet_png)

    if gemini_count:
        v_engine_label = f"gemini-nano-banana-3 ({gemini_count}镜 · 缓存命中 {cache_hits})"
    elif gemini_quota_exhausted:
        v_engine_label = "local_stylized_comic (免费层生图限额为 0；绑计费自动升级 Nano Banana 3)"
    else:
        v_engine_label = "local_stylized_comic (填入 GEMINI_API_KEY 后自动升级 Nano Banana 3)"

    return {
        "ok": True,
        "title": audited_script.get("title"),
        "panel_count": len(panels),
        "visual_engine_used": v_engine_label,
        "gemini_panels_generated": gemini_count,
        "cache_hits": cache_hits,
        "gemini_key_status": key_src,
        "aspect_ratio": aspect_ratio,
        "preview_path": str(sheet_png.resolve()),
        "storyboard_path": str(sheet_png.resolve()),
        "panels": panels,
    }
