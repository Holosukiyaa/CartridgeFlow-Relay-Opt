"""Room 04 · 调用 Node 22 + 无头 Chrome Canvas 2D frame(t) 渲染 1080p MP4、封面与 6 格视觉验收接触表。"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import time
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

from rooms.room03_voice import ensure_ffmpeg_bin

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"
RENDER_SCRIPT = ROOT_DIR / "render_c2v.mjs"

FONT_CANDS = [r"C:\Windows\Fonts\msyhbd.ttc", r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf"]


def _load_font(size: int) -> Any:
    for p in FONT_CANDS:
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _ensure_node_bin() -> str:
    found = shutil.which("node")
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or Path.home())
    for c in (
        home / "tools/node-v22.23.5-win-x64/node.exe",
        Path("C:/Program Files/nodejs/node.exe"),
    ):
        if c.is_file():
            return str(c)
    raise RuntimeError("未找到可用的 node (v22+)，请检查 PATH。")


def _compose_contact_sheet(stills_dir: Path, dest_png: Path, title: str, is_vert: bool) -> bool:
    pngs = sorted(stills_dir.glob("*.png"))
    if not pngs:
        return False

    cols, rows = 3, 2
    cw = 360 if is_vert else 460
    ch = 640 if is_vert else 260
    pad = 16
    hdr = 56
    W = cols * cw + (cols + 1) * pad
    H = hdr + rows * ch + (rows + 1) * pad

    canvas = Image.new("RGB", (W, H), (14, 18, 28))
    draw = ImageDraw.Draw(canvas)
    f_hdr = _load_font(20)
    f_lbl = _load_font(15)

    draw.rectangle([0, 0, W, hdr], fill=(24, 30, 46))
    draw.text((18, 15), f"C2V 确定性 frame(t) 成片 6 格视觉验收接触表 · {title[:36]}", font=f_hdr, fill=(245, 197, 66))

    for i, fp in enumerate(pngs[:6]):
        im = Image.open(str(fp)).convert("RGB").resize((cw, ch), Image.Resampling.LANCZOS)
        gx = pad + (i % cols) * (cw + pad)
        gy = hdr + pad + (i // cols) * (ch + pad)
        canvas.paste(im, (gx, gy))
        draw.rectangle([gx, gy, gx + cw, gy + ch], outline=(72, 82, 108), width=2)
        lbl = fp.stem
        lbw = draw.textbbox((0, 0), lbl, font=f_lbl)[2] + 16
        # Place tile badge at bottom-right so it never covers the top-left act header/title
        draw.rounded_rectangle([gx + cw - lbw - 8, gy + ch - 30, gx + cw - 8, gy + ch - 6], radius=6, fill=(10, 14, 22))
        draw.text((gx + cw - lbw, gy + ch - 28), lbl, font=f_lbl, fill=(245, 197, 66))

    dest_png.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(str(dest_png), format="PNG", optimize=True)
    return True


def render_c2v_video(
    timed_plan: dict[str, Any],
    aspect_ratio: str = "16:9",
    theme: str = "obsidian-gold",
) -> dict[str, Any]:
    """步骤 04：并发调用 Chrome Canvas 2D frame(t) 逐帧渲染 1080p MP4、封面图与 6 格抽帧接触表。"""
    if timed_plan.get("empty"):
        return timed_plan

    node_bin = _ensure_node_bin()
    ffmpeg_bin = ensure_ffmpeg_bin()
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    is_vert = (aspect_ratio or "16:9").strip() == "9:16"
    width, height = (1080, 1920) if is_vert else (1920, 1080)
    fps = 30
    ts = int(time.time())

    spec = dict(timed_plan["storyboard"])
    spec["width"] = width
    spec["height"] = height
    spec["fps"] = fps
    spec["theme"] = (theme or "obsidian-gold").strip()

    spec_path = OUT_DIR / f"c2v_spec_{ts}.json"
    spec_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")

    mp4_path = OUT_DIR / f"c2v_episode_{ts}.mp4"
    cover_path = OUT_DIR / f"c2v_cover_{ts}.png"
    stills_dir = OUT_DIR / f"stills_{ts}"
    sheet_path = OUT_DIR / f"c2v_contact_sheet_{ts}.png"

    cmd = [
        node_bin,
        str(RENDER_SCRIPT),
        "--spec", str(spec_path),
        "--audio", str(timed_plan["audio_wav_path"]),
        "--out", str(mp4_path),
        "--cover", str(cover_path),
        "--stills", str(stills_dir),
        "--width", str(width),
        "--height", str(height),
        "--fps", str(fps),
        "--workers", "4",
        "--ffmpeg", ffmpeg_bin,
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=240)
    if res.returncode != 0:
        raise RuntimeError(f"C2V 渲染失败（exit={res.returncode}）：\n{res.stderr[-1200:]}")

    render_meta = {}
    for ln in reversed((res.stdout or "").splitlines()):
        ln = ln.strip()
        if ln.startswith("{"):
            try:
                render_meta = json.loads(ln)
                break
            except Exception:
                pass

    _compose_contact_sheet(stills_dir, sheet_path, str(spec.get("episode_title") or ""), is_vert)
    shutil.rmtree(stills_dir, ignore_errors=True)

    out = dict(timed_plan)
    out["spec_path"] = str(spec_path)
    out["video_path"] = str(mp4_path)
    out["cover_path"] = str(cover_path)
    out["contact_sheet_path"] = str(sheet_path)
    out["render_meta"] = render_meta
    out["resolution"] = f"{width}x{height}@{fps}fps"
    out["render_headline"] = (
        f"1080p 成片渲染完成：{width}x{height}@{fps}fps / 编码 {render_meta.get('encoder', 'h264')} / 耗时 {render_meta.get('render_sec', '?')}s"
    )
    return out
