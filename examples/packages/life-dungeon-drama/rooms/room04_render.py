"""Room 04 · 动态成片房 (render_final_video)."""

from __future__ import annotations

import math
import re
import shutil
import subprocess
from datetime import datetime
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw

from .common import HERE, _find_binary, _load_cjk_font, _wrap_text_lines

def _split_subtitle_beats(text: str, max_chars: int = 34) -> list[str]:
    """Split a narration shot into punchy short-drama subtitle beats (never truncating any word!)."""
    clean = (text or "").strip()
    if not clean:
        return []
    # First split by major Chinese sentence endings
    raw_sents = [s.strip() for s in re.split(r"(?<=[。！？；])", clean) if s.strip()]
    beats: list[str] = []
    for sent in raw_sents:
        if len(sent) <= max_chars:
            beats.append(sent)
            continue
        # Further split long sentence by commas/colons and re-group cleanly
        clauses = [c.strip() for c in re.split(r"(?<=[，、：])", sent) if c.strip()]
        buf = ""
        for cl in clauses:
            if buf and len(buf) + len(cl) > max_chars:
                beats.append(buf)
                buf = cl
            else:
                buf += cl
        if buf:
            beats.append(buf)
    # Merge tiny orphan trailing beat (<6 chars) with previous beat if feasible
    merged: list[str] = []
    for b in beats:
        if merged and len(b) < 6 and len(merged[-1]) + len(b) <= max_chars + 8:
            merged[-1] += b
        else:
            merged.append(b)
    return merged


def _render_subtitle_overlay(
    text: str,
    act_label: str,
    width: int,
    height: int,
    out_png: Path,
    top_title: str = "",
) -> None:
    img = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    is_v = height > width
    f_sub = _load_cjk_font(max(30, int(width * 0.044)) if is_v else max(30, int(height * 0.046)), bold=True)
    max_w = int(width * 0.86)

    # Subtle opening episode pill on Shot 1 top-left
    if top_title:
        f_tag = _load_cjk_font(max(24, int(width * 0.028)), bold=True)
        tb = draw.textbbox((0, 0), top_title, font=f_tag)
        tw, th = tb[2] - tb[0], tb[3] - tb[1]
        px, py = 24, 14
        x0, y0 = 44, int(height * 0.055)
        draw.rounded_rectangle(
            [x0, y0, x0 + tw + px * 2, y0 + th + py * 2],
            radius=14,
            fill=(14, 16, 26, 206),
            outline=(245, 158, 11, 210),
            width=2,
        )
        draw.text((x0 + px, y0 + py - 2), top_title, font=f_tag, fill=(254, 243, 199, 255))

    # Balanced subtitle wrapping (avoid 1-char orphan tail like "哥。")
    clean = (text or "").strip()
    if not clean:
        img.save(out_png)
        return
    raw_lines = _wrap_text_lines(draw, clean, f_sub, max_w, max_lines=3)
    if len(raw_lines) >= 2 and len(raw_lines[-1]) <= 3:
        per = math.ceil(len(clean) / len(raw_lines))
        lines = [clean[i : i + per] for i in range(0, len(clean), per)][:3]
    else:
        lines = raw_lines

    sizes = []
    for ln in lines:
        bb = draw.textbbox((0, 0), ln, font=f_sub)
        sizes.append((bb[2] - bb[0], bb[3] - bb[1]))
    pad_x, pad_y, gap = 32, 20, 14
    box_w = min(width - 40, max(w for w, _ in sizes) + pad_x * 2)
    box_h = sum(h for _, h in sizes) + gap * (len(lines) - 1) + pad_y * 2
    bx0 = (width - box_w) // 2
    by0 = int(height * (0.835 if is_v else 0.845)) - box_h // 2

    draw.rounded_rectangle(
        [bx0, by0, bx0 + box_w, by0 + box_h],
        radius=18,
        fill=(10, 12, 20, 204),
        outline=(255, 255, 255, 56),
        width=2,
    )
    y = by0 + pad_y
    for ln, (lw, lh) in zip(lines, sizes):
        tx = (width - lw) // 2
        draw.text((tx + 2, y + 2), ln, font=f_sub, fill=(0, 0, 0, 230))
        draw.text((tx, y), ln, font=f_sub, fill=(255, 252, 245, 255))
        y += lh + gap

    img.save(out_png)


def _fmt_srt(sec: float) -> str:
    ms = max(0, int(round(sec * 1000)))
    h, rem = divmod(ms, 3_600_000)
    m, rem = divmod(rem, 60_000)
    s, ms_rem = divmod(rem, 1000)
    return f"{h:02d}:{m:02d}:{s:02d},{ms_rem:03d}"


def _render_animated_shot(
    ffmpeg: str,
    panel_png: Path,
    beat_overlays: list[tuple[Path, float, float]],
    dur: float,
    camera: str,
    target_w: int,
    target_h: int,
    out_seg: Path,
) -> None:
    """Fast silky-smooth 24fps dynamic pan/zoom using oversized scale + animated crop + timed beat subtitles."""
    ov_w = int(target_w * 1.09)
    ov_h = int(target_h * 1.09)
    if ov_w % 2:
        ov_w += 1
    if ov_h % 2:
        ov_h += 1
    d_safe = max(0.5, dur)
    if camera == "pan_right":
        cx = f"(iw-{target_w})*(t/{d_safe:.3f})"
        cy = f"(ih-{target_h})/2"
    elif camera == "pan_left":
        cx = f"(iw-{target_w})*(1-t/{d_safe:.3f})"
        cy = f"(ih-{target_h})/2"
    elif camera == "static_hold":
        cx = f"(iw-{target_w})/2"
        cy = f"(ih-{target_h})/2"
    else:
        # Subtle vertical push-down tension drift
        cx = f"(iw-{target_w})/2"
        cy = f"(ih-{target_h})*(0.2+0.6*(t/{d_safe:.3f}))"

    cmd = [ffmpeg, "-nostdin", "-y", "-loop", "1", "-t", f"{dur:.3f}", "-i", str(panel_png)]
    for b_png, _, _ in beat_overlays:
        cmd.extend(["-loop", "1", "-t", f"{dur:.3f}", "-i", str(b_png)])

    flt_parts = [
        f"[0:v]scale={ov_w}:{ov_h}:force_original_aspect_ratio=increase,"
        f"crop={ov_w}:{ov_h},"
        f"crop={target_w}:{target_h}:x='{cx}':y='{cy}',"
        f"fps=24,setsar=1,format=rgba[v0]"
    ]
    cur = "v0"
    for bi, (_, bt0, bt1) in enumerate(beat_overlays, 1):
        nxt = f"v{bi}"
        flt_parts.append(
            f"[{cur}][{bi}:v]overlay=0:0:enable='between(t,{bt0:.3f},{bt1:.3f})':shortest=1[{nxt}]"
        )
        cur = nxt
    flt_parts.append(f"[{cur}]format=yuv420p[vout]")
    flt = ";".join(flt_parts)

    cmd.extend([
        "-filter_complex", flt,
        "-map", "[vout]",
        "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p",
        "-r", "24",
        str(out_seg),
    ])
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0 or not out_seg.is_file():
        raise RuntimeError(f"FFmpeg 渲染分镜失败：{proc.stderr[-500:]}")



def render_final_video(
    script_pack: dict[str, Any],
    panels_pack: dict[str, Any],
    audio_pack: dict[str, Any],
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 4: Animate all comic panels with dynamic camera motion, burn synced beat subtitles, and mux 1080p MP4."""
    ffmpeg = _find_binary("ffmpeg")
    segments = list(audio_pack.get("segments") or [])
    panels = {p["id"]: p for p in (panels_pack.get("panels") or []) if isinstance(p, dict)}
    wav_path = Path(str(audio_pack.get("wav_path") or audio_pack.get("audio_path") or ""))
    if not segments or not wav_path.is_file():
        raise RuntimeError("缺少上游音轨或时间轴数据，请先运行第 3 步。")

    target_w, target_h = (1920, 1080) if aspect_ratio == "16:9" else (1080, 1920)
    out_dir = HERE / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    work = out_dir / f".vid_work_{stamp}"
    work.mkdir(parents=True, exist_ok=True)

    seg_files: list[Path] = []
    srt_lines: list[str] = []
    srt_idx = 1
    chapters: list[dict[str, Any]] = []
    ep_badge = f"{script_pack.get('ep_code', 'EP')} · {script_pack.get('title', '人生副本')}"

    for idx, seg in enumerate(segments, 1):
        sid = seg["id"]
        pinfo = panels.get(sid)
        if not pinfo or not Path(pinfo["image_path"]).is_file():
            raise RuntimeError(f"缺少镜 {sid} 的漫画分镜图。")
        seg_dur = float(seg["duration_sec"])
        lead_in = float(seg.get("lead_in_sec") or 0.14)
        v_dur = float(seg.get("voice_dur_sec") or max(0.8, seg_dur - lead_in - 0.2))
        beats = _split_subtitle_beats(str(seg.get("text") or ""), max_chars=34)
        if not beats:
            beats = [str(seg.get("text") or "")]
        weights = [max(1, len(re.sub(r"\s+", "", b))) for b in beats]
        w_tot = float(sum(weights))
        beat_overlays: list[tuple[Path, float, float]] = []
        rel_t = max(0.0, lead_in - 0.05)
        for bi, (btxt, bw) in enumerate(zip(beats, weights), 1):
            b_dur = v_dur * (bw / w_tot)
            bt0 = rel_t
            bt1 = min(seg_dur - 0.04, rel_t + b_dur + (0.18 if bi == len(beats) else -0.02))
            if bt1 <= bt0 + 0.1:
                bt1 = min(seg_dur, bt0 + 0.35)
            sub_png = work / f"sub_{idx:02d}_{bi:02d}.png"
            _render_subtitle_overlay(
                btxt,
                f"第{seg['act']}幕 {seg['act_name']}",
                target_w,
                target_h,
                sub_png,
                top_title=(ep_badge if idx == 1 else ""),
            )
            beat_overlays.append((sub_png, bt0, bt1))
            abs_s = float(seg["start_sec"]) + bt0
            abs_e = float(seg["start_sec"]) + bt1
            srt_lines.append(f"{srt_idx}\n{_fmt_srt(abs_s)} --> {_fmt_srt(abs_e)}\n{btxt}\n")
            srt_idx += 1
            rel_t += b_dur

        seg_mp4 = work / f"seg_{idx:02d}.mp4"
        _render_animated_shot(
            ffmpeg,
            Path(pinfo["image_path"]),
            beat_overlays,
            seg_dur,
            str(pinfo.get("camera") or "zoom_in"),
            target_w,
            target_h,
            seg_mp4,
        )
        seg_files.append(seg_mp4)
        chapters.append({
            "index": idx,
            "id": sid,
            "label": seg["label"],
            "timecode": f"{seg['start_sec']:.1f}s - {seg['end_sec']:.1f}s",
            "bgm_mood": seg.get("bgm_mood"),
        })

    concat_txt = work / "concat.txt"
    concat_txt.write_text(
        "\n".join("file '{}'".format(str(p.resolve()).replace("\\", "/").replace("'", "'\\''")) for p in seg_files),
        encoding="utf-8",
    )

    ep_slug = re.sub(r"[^a-zA-Z0-9_-]", "", str(script_pack.get("episode_topic") or "ep01")) or "ep01"
    final_mp4 = out_dir / f"life_dungeon_{ep_slug}_{stamp}.mp4"
    m_proc = subprocess.run(
        [
            ffmpeg, "-nostdin", "-y",
            "-f", "concat", "-safe", "0", "-i", str(concat_txt),
            "-i", str(wav_path),
            "-map", "0:v:0", "-map", "1:a:0",
            "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2",
            "-shortest", "-movflags", "+faststart",
            str(final_mp4),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    if m_proc.returncode != 0 or not final_mp4.is_file():
        raise RuntimeError(f"FFmpeg 封装最终短剧成片失败：{m_proc.stderr[-600:]}")

    cover_png = out_dir / f"life_dungeon_{ep_slug}_{stamp}_cover.png"
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-ss", "0.2", "-i", str(final_mp4), "-vframes", "1", str(cover_png)],
        capture_output=True,
        check=False,
    )
    srt_path = out_dir / f"life_dungeon_{ep_slug}_{stamp}.srt"
    srt_path.write_text("\n".join(srt_lines), encoding="utf-8")
    shutil.rmtree(work, ignore_errors=True)

    return {
        "ok": True,
        "title": f"{script_pack.get('ep_code', 'EP')}《{script_pack.get('title', '人生副本')}》",
        "episode_title": script_pack.get("title", "人生副本"),
        "resolution": f"{target_w}x{target_h} ({aspect_ratio})",
        "duration_sec": audio_pack.get("duration_sec", 0),
        "slide_count": len(segments),
        "voice_label": audio_pack.get("voice_label", "云健 · 冷静男中音"),
        "visual_engine": panels_pack.get("visual_engine_used", "local_comic"),
        "video_path": str(final_mp4.resolve()),
        "cover_path": str(cover_png.resolve()) if cover_png.is_file() else "",
        "storyboard_path": panels_pack.get("storyboard_path", ""),
        "srt_path": str(srt_path.resolve()),
        "chapters": chapters,
        "chapters_summary": " → ".join(c["label"] for c in chapters),
    }



