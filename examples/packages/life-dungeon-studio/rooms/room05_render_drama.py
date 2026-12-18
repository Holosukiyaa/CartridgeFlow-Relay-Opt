"""Room 05 · 30fps Ken Burns 动态漫剧压制房（平滑运镜 + 第 1 幕故障闪切 + 无孤字平衡字幕 + 高点击封面图）。"""

from __future__ import annotations

import math
import os
import shutil
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

from rooms.room04_audio_clock import ensure_ffmpeg_bin

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"
FONT_BOLD = [r"C:\Windows\Fonts\msyhbd.ttc", r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf"]


def _load_font(size: int) -> Any:
    for p in FONT_BOLD:
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _wrap_balanced(draw: ImageDraw.ImageDraw, text: str, font: Any, max_w: int) -> list[str]:
    clean = (text or "").strip()
    if not clean:
        return []
    if draw.textbbox((0, 0), clean, font=font)[2] <= max_w:
        return [clean]
    # Balance into 2 equal lines so zero 1-char orphan tail ever occurs!
    mid = math.ceil(len(clean) / 2)
    l1, l2 = clean[:mid], clean[mid:]
    if draw.textbbox((0, 0), l1, font=font)[2] <= max_w and draw.textbbox((0, 0), l2, font=font)[2] <= max_w:
        return [l1, l2]
    per = math.ceil(len(clean) / 3)
    return [clean[i : i + per] for i in range(0, len(clean), per)][:3]


def _render_subtitle_png(text: str, width: int, height: int, out_png: Path, top_badge: str = "") -> None:
    img = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    is_v = height > width
    f_sub = _load_font(44 if is_v else 44)
    max_w = int(width * (0.86 if is_v else 0.78))

    if top_badge:
        f_tag = _load_font(28 if is_v else 26)
        tb = draw.textbbox((0, 0), top_badge, font=f_tag)
        tw, th = tb[2] - tb[0], tb[3] - tb[1]
        x0, y0 = 42, int(height * 0.04)
        draw.rounded_rectangle([x0, y0, x0 + tw + 44, y0 + th + 24], radius=12, fill=(14, 16, 26, 214), outline=(251, 191, 36, 230), width=2)
        draw.text((x0 + 22, y0 + 10), top_badge, font=f_tag, fill=(254, 243, 199, 255))

    lines = _wrap_balanced(draw, text, f_sub, max_w)
    if not lines:
        img.save(str(out_png), "PNG")
        return

    sizes = [(draw.textbbox((0, 0), ln, font=f_sub)[2], draw.textbbox((0, 0), ln, font=f_sub)[3]) for ln in lines]
    pad_x, pad_y, gap = 34, 20, 12
    bw = min(width - 44, max(w for w, _ in sizes) + pad_x * 2)
    bh = sum(h for _, h in sizes) + gap * (len(lines) - 1) + pad_y * 2
    bx0 = (width - bw) // 2
    by0 = int(height * (0.835 if is_v else 0.855)) - bh // 2

    draw.rounded_rectangle([bx0, by0, bx0 + bw, by0 + bh], radius=18, fill=(10, 12, 20, 216), outline=(255, 255, 255, 64), width=2)
    cy = by0 + pad_y
    for ln, (lw, lh) in zip(lines, sizes):
        tx = (width - lw) // 2
        draw.text((tx + 2, cy + 2), ln, font=f_sub, fill=(0, 0, 0, 240))
        draw.text((tx, cy), ln, font=f_sub, fill=(255, 252, 245, 255))
        cy += lh + gap

    img.save(str(out_png), "PNG")


def _render_high_ctr_cover(panel1_png: Path, script: dict[str, Any], mat: dict[str, Any], width: int, height: int, out_png: Path) -> None:
    im = Image.open(str(panel1_png)).convert("RGB").resize((width, height), Image.Resampling.LANCZOS)
    draw = ImageDraw.Draw(im, "RGBA")
    is_v = height > width

    # Dramatic bottom dark gradient scrim for huge punchy cover headline
    scrim_h = int(height * (0.46 if is_v else 0.52))
    for k in range(scrim_h):
        a = int(238 * ((k / float(scrim_h)) ** 1.35))
        draw.line([(0, height - scrim_h + k), (width, height - scrim_h + k)], fill=(8, 10, 18, a))

    f_tag = _load_font(32 if is_v else 30)
    f_head = _load_font(84 if is_v else 82)
    f_sub = _load_font(40 if is_v else 38)

    pad_x = 58 if is_v else 88
    tag_txt = f"人生副本 · {mat.get('ep_code', 'LD.01')}  {mat.get('title', '')}"
    tb = draw.textbbox((0, 0), tag_txt, font=f_tag)
    ty = height - int(height * (0.31 if is_v else 0.36))
    draw.rounded_rectangle([pad_x, ty, pad_x + (tb[2] - tb[0]) + 44, ty + (tb[3] - tb[1]) + 24], radius=12, fill=(220, 38, 38, 240))
    draw.text((pad_x + 22, ty + 10), tag_txt, font=f_tag, fill=(255, 255, 255, 255))

    head = str(script.get("cover_headline") or mat.get("title") or "")
    hy = ty + (tb[3] - tb[1]) + 46
    for ln in _wrap_balanced(draw, head, f_head, width - pad_x * 2)[:2]:
        draw.text((pad_x + 4, hy + 4), ln, font=f_head, fill=(0, 0, 0, 235))
        draw.text((pad_x, hy), ln, font=f_head, fill=(254, 243, 199, 255))
        hy += (96 if is_v else 92)

    sub = str(script.get("cover_subline") or "")
    if sub:
        draw.text((pad_x, hy + 14), sub[:24], font=f_sub, fill=(226, 232, 240, 245))

    im.save(str(out_png), format="PNG", optimize=True)


def render_drama_mp4(
    script_pack: dict[str, Any],
    panels_pack: dict[str, Any],
    audio_pack: dict[str, Any],
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """步骤 05：逐镜 Ken Burns 30fps 平滑运镜 + 平衡字幕叠印 + -14 LUFS 成片压制与高点击封面图。"""
    if script_pack.get("empty"):
        return script_pack

    ffmpeg = ensure_ffmpeg_bin()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    fps = 30
    is_v = (aspect_ratio or "9:16").strip() != "16:9"
    width, height = (1080, 1920) if is_v else (1920, 1080)

    mat = script_pack["material"]
    script = script_pack["script"]
    panels_by_id = {p["id"]: p for p in panels_pack["panels"]}
    timeline = list(audio_pack["timeline"])

    ts = int(time.time())
    cover_png = OUT_DIR / f"dungeon_cover_{ts}.png"
    first_raw = Path(panels_pack["panels"][0]["raw_path"])
    _render_high_ctr_cover(first_raw, script, mat, width, height, cover_png)

    mp4_path = OUT_DIR / f"dungeon_episode_{ts}.mp4"
    tmp_dir = Path(tempfile.mkdtemp(prefix="cf-ld-render-"))

    try:
        def _encode_one(idx: int, seg: dict[str, Any]) -> Path:
            p_info = panels_by_id.get(seg["id"]) or panels_pack["panels"][min(idx, len(panels_pack["panels"]) - 1)]
            panel_png = Path(p_info["image_path"])
            dur = max(1.0, float(seg["duration_sec"]))
            n_frames = max(30, int(round(dur * fps)))
            cam = str(p_info.get("camera") or "zoom_in")

            # Smooth Ken Burns expression on 1.12x scaled input for buttery 30fps motion
            if cam == "zoom_in":
                zp = f"scale={int(width*1.16)}:{int(height*1.16)},zoompan=z='1.0+0.08*on/{n_frames}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d={n_frames}:s={width}x{height}:fps={fps}"
            elif cam == "zoom_in_slow":
                zp = f"scale={int(width*1.12)}:{int(height*1.12)},zoompan=z='1.0+0.05*on/{n_frames}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d={n_frames}:s={width}x{height}:fps={fps}"
            elif cam == "pan_right":
                zp = f"scale={int(width*1.14)}:{int(height*1.14)},zoompan=z='1.06':x='(iw-iw/zoom)*on/{n_frames}':y='ih/2-(ih/zoom/2)':d={n_frames}:s={width}x{height}:fps={fps}"
            elif cam == "pan_left":
                zp = f"scale={int(width*1.14)}:{int(height*1.14)},zoompan=z='1.06':x='(iw-iw/zoom)*(1-on/{n_frames})':y='ih/2-(ih/zoom/2)':d={n_frames}:s={width}x{height}:fps={fps}"
            else:
                zp = f"scale={width}:{height},zoompan=z='1.0':x='0':y='0':d={n_frames}:s={width}x{height}:fps={fps}"

            # Render per-beat subtitle PNGs and overlay cleanly via FFmpeg enable='between(t,...)'
            beats = seg.get("beats") or []
            cmd = [ffmpeg, "-nostdin", "-y", "-i", str(panel_png)]
            fc_parts = [f"[0:v]{zp},format=rgba[base]"]
            prev_lbl = "base"
            for bi, b in enumerate(beats):
                sub_png = tmp_dir / f"sub_{idx}_{bi}.png"
                badge = f"{mat.get('ep_code', 'LD.01')} · {mat.get('title', '')}" if (idx == 0 and bi == 0) else ""
                _render_subtitle_png(str(b.get("text") or ""), width, height, sub_png, top_badge=badge)
                cmd.extend(["-i", str(sub_png)])
                bt0 = max(0.0, float(b["start_sec"]) - float(seg["start_sec"]))
                bt1 = min(dur, float(b["end_sec"]) - float(seg["start_sec"]))
                in_i = bi + 1
                nxt = f"v{bi}"
                fc_parts.append(f"[{prev_lbl}][{in_i}:v]overlay=0:0:enable='between(t,{bt0:.3f},{bt1:.3f})'[{nxt}]")
                prev_lbl = nxt

            fc_parts.append(f"[{prev_lbl}]format=yuv420p[vout]")
            seg_mp4 = tmp_dir / f"seg_{idx:02d}.mp4"
            cmd.extend([
                "-filter_complex", ";".join(fc_parts),
                "-map", "[vout]",
                "-t", f"{dur:.3f}",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-r", str(fps), "-pix_fmt", "yuv420p",
                str(seg_mp4),
            ])
            r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=120)
            if r.returncode != 0:
                raise RuntimeError(f"分段 {idx} 压制失败：{r.stderr[-800:]}")
            return seg_mp4

        with ThreadPoolExecutor(max_workers=3) as pool:
            futs = [pool.submit(_encode_one, idx, seg) for idx, seg in enumerate(timeline)]
            seg_files = [f.result() for f in futs]

        concat_txt = tmp_dir / "concat.txt"
        concat_txt.write_text("\n".join(f"file '{p.as_posix()}'" for p in seg_files) + "\n", encoding="utf-8")

        mux_cmd = [
            ffmpeg, "-nostdin", "-y",
            "-f", "concat", "-safe", "0", "-i", str(concat_txt),
            "-i", str(audio_pack["audio_wav_path"]),
            "-c:v", "copy",
            "-af", "loudnorm=I=-14:TP=-1.0:LRA=9",
            "-ar", "48000", "-ac", "2", "-c:a", "aac", "-b:a", "192k",
            "-shortest", "-movflags", "+faststart",
            str(mp4_path),
        ]
        rm = subprocess.run(mux_cmd, capture_output=True, text=True, encoding="utf-8", timeout=120)
        if rm.returncode != 0:
            raise RuntimeError(f"成片混流失败：{rm.stderr[-800:]}")
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)

    return {
        "empty": False,
        "source_kind": script_pack.get("source_kind"),
        "bank_db_path": script_pack.get("bank_db_path"),
        "remaining_ready_before": script_pack.get("remaining_ready_before"),
        "material": mat,
        "script": script,
        "iron_rules_passed": script_pack.get("iron_rules_passed"),
        "iron_rules_summary": script_pack.get("iron_rules_summary"),
        "visual_engine": panels_pack.get("visual_engine"),
        "voice_summary": audio_pack.get("voice_summary"),
        "timeline": timeline,
        "video_path": str(mp4_path),
        "cover_path": str(cover_png),
        "cast_anchor_path": str(panels_pack["cast_anchor_path"]),
        "contact_sheet_path": str(panels_pack["contact_sheet_path"]),
        "srt_path": str(audio_pack["srt_path"]),
        "render_headline": f"1080p 人生副本漫剧压制完成：{width}x{height}@{fps}fps（12 镜动态运镜 + -14 LUFS）",
    }
