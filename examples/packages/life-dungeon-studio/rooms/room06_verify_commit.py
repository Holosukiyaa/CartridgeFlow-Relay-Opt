"""Room 06 · ffprobe 硬核验收成片 + 回写 dungeon_bank.db 消料台账 + 输出双轨剧本与发布文案 MD。"""

from __future__ import annotations

import datetime as dt
import json
import shutil
import sqlite3
import subprocess
import time
from pathlib import Path
from typing import Any

from rooms.room01_pickup import open_dungeon_bank

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"


def _ffprobe_audit(mp4: Path) -> dict[str, Any]:
    ffp = shutil.which("ffprobe") or "ffprobe"
    r = subprocess.run(
        [ffp, "-v", "error", "-show_format", "-show_streams", "-of", "json", str(mp4)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=20,
    )
    if r.returncode != 0:
        raise RuntimeError(f"ffprobe 验收失败：{r.stderr[:400]}")
    info = json.loads(r.stdout)
    vs = next((s for s in (info.get("streams") or []) if s.get("codec_type") == "video"), None)
    aus = next((s for s in (info.get("streams") or []) if s.get("codec_type") == "audio"), None)
    if not vs or not aus:
        raise RuntimeError(f"成片缺流：video={bool(vs)} audio={bool(aus)}")
    dur = float((info.get("format") or {}).get("duration") or vs.get("duration") or 0.0)
    mb = round(mp4.stat().st_size / (1024.0 * 1024.0), 2)
    return {
        "width": int(vs.get("width") or 0),
        "height": int(vs.get("height") or 0),
        "vcodec": str(vs.get("codec_name") or ""),
        "acodec": str(aus.get("codec_name") or ""),
        "duration_sec": round(dur, 2),
        "size_mb": mb,
    }


def _fmt_mmss(sec: float) -> str:
    s = max(0, int(round(sec)))
    return f"{s // 60:02d}:{s % 60:02d}"


def verify_and_commit_dungeon(
    video_pack: dict[str, Any],
    pick_mode: str = "next_ready",
) -> dict[str, Any]:
    """步骤 06：ffprobe 验真、回写 dungeon_bank.db 消料台账，并生成完整双轨剧本与发布文案 MD。"""
    if video_pack.get("empty"):
        return {
            "title": str(video_pack.get("reason") or "原料库已全部拍完"),
            "ledger_status": "未扣减库存",
            "remaining_ready": "0 套",
            "iron_rules_audit": "—",
            "video_specs": "—",
            "visual_engine": "—",
            "video_path": "",
            "cover_path": "",
            "cast_anchor_path": "",
            "contact_sheet_path": "",
            "srt_path": "",
            "copy_md_path": "",
        }

    mp4 = Path(str(video_pack["video_path"]))
    probe = _ffprobe_audit(mp4)
    mat = video_pack["material"]
    script = video_pack["script"]
    now_ts = int(time.time())
    mode = (pick_mode or "next_ready").strip().lower()

    # Write dual-track script & publish copy MD
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    copy_md = OUT_DIR / f"dungeon_publish_copy_{now_ts}.md"
    timeline_by_id = {t["id"]: t for t in (video_pack.get("timeline") or [])}

    table_rows = []
    vo_lines = []
    for sh in script.get("shots") or []:
        tm = timeline_by_id.get(sh["id"]) or {}
        tc = f"{_fmt_mmss(tm.get('start_sec', 0))}–{_fmt_mmss(tm.get('end_sec', 0))}"
        vo_lines.append(f"- **[{sh['id'].upper()} · 第{sh['act']}幕 {sh['act_name']}]** {sh['narration']}")
        table_rows.append(
            f"| {sh['id'].upper()} | `{tc}` | 第{sh['act']}幕 {sh['act_name']} | {sh['narration']} | {sh['visual_en'][:72]}… | `{sh.get('bgm_mood')}` / `{sh.get('sfx')}` |"
        )

    md = f"""# {mat.get('ep_code', 'LD.01')} · {script.get('title')}

> **成片硬检**：`{probe['width']}×{probe['height']}` · `{probe['duration_sec']}s` · `{probe['size_mb']} MB` · `{probe['vcodec']}/{probe['acodec']}`（`-14 LUFS`）
> **5 大铁律质检**：{video_pack.get('iron_rules_summary')}
> **画面引擎**：{video_pack.get('visual_engine')} ｜ **声源**：{video_pack.get('voice_summary')}

## 一、推荐发布文案（抖音 / B站 / 视频号）

- **封面大字**：{script.get('cover_headline')} / {script.get('cover_subline')}
- **开场钩子**：{mat.get('hook')}
- **温情道具埋点**：{mat.get('warm_prop')}
- **推荐标签**：`#人生副本` `#现实主义短剧` `#AI漫剧` `#人间清醒` `#第二人称`

## 二、口播纯享稿（12 镜）
{chr(10).join(vo_lines)}

## 三、双轨分镜制作表
| 镜号 | 时间段 | 幕次 | 口播文案（字幕） | 锁脸画面描述 | 情绪 BGM / 音效 |
| :--- | :---: | :---: | :--- | :--- | :---: |
{chr(10).join(table_rows)}
"""
    copy_md.write_text(md, encoding="utf-8")

    # Commit consumption ledger in dungeon_bank.db (+ upstream arsenal.db if applicable)
    ledger_status = "试片模式（未扣减库存）"
    con = open_dungeon_bank()
    try:
        if mode != "preview_no_mark" and video_pack.get("source_kind") == "dungeon_bank":
            con.execute(
                "UPDATE dungeon_materials SET status = 'produced', produced_at = ?, video_path = ? WHERE material_id = ?",
                (now_ts, str(mp4), str(mat["material_id"])),
            )
            ledger_status = f"已消化高质原料 {mat.get('ep_code')}《{mat.get('title')}》（状态已更新为 produced）"
        elif mode != "preview_no_mark" and mat.get("upstream_seed_id") and mat.get("upstream_db_path"):
            up_p = Path(str(mat["upstream_db_path"]))
            if up_p.is_file():
                cu = sqlite3.connect(str(up_p), timeout=10)
                cu.execute("UPDATE feedstock_items SET status = 'produced' WHERE seed_id = ?", (str(mat["upstream_seed_id"]),))
                cu.commit()
                cu.close()
                ledger_status = f"已消化上游原料 #{str(mat['upstream_seed_id'])[:8]}"

        con.execute(
            """
            INSERT INTO dungeon_episodes (
                material_id, title, resolution, duration_sec, size_mb, visual_engine,
                iron_rules_passed, video_path, cover_path, cast_anchor_path,
                contact_sheet_path, srt_path, copy_md_path, produced_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                str(mat.get("material_id") or ""),
                str(script.get("title") or ""),
                f"{probe['width']}x{probe['height']}",
                probe["duration_sec"],
                probe["size_mb"],
                str(video_pack.get("visual_engine") or ""),
                1 if video_pack.get("iron_rules_passed") else 0,
                str(mp4),
                str(video_pack["cover_path"]),
                str(video_pack["cast_anchor_path"]),
                str(video_pack["contact_sheet_path"]),
                str(video_pack["srt_path"]),
                str(copy_md),
                now_ts,
            ),
        )
        con.commit()
        rem = int(con.execute("SELECT COUNT(*) FROM dungeon_materials WHERE status = 'ready'").fetchone()[0])
    finally:
        con.close()

    return {
        "title": f"{mat.get('ep_code', 'LD.01')} · {script.get('title')}",
        "ledger_status": ledger_status,
        "remaining_ready": f"还剩 {rem} 套高质量人生副本原料待拍",
        "iron_rules_audit": str(video_pack.get("iron_rules_summary") or ""),
        "video_specs": f"{probe['width']}×{probe['height']} · {probe['duration_sec']}s · {probe['size_mb']}MB ({probe['vcodec']}/{probe['acodec']})",
        "visual_engine": str(video_pack.get("visual_engine") or ""),
        "video_path": str(mp4),
        "cover_path": str(video_pack["cover_path"]),
        "cast_anchor_path": str(video_pack["cast_anchor_path"]),
        "contact_sheet_path": str(video_pack["contact_sheet_path"]),
        "srt_path": str(video_pack["srt_path"]),
        "copy_md_path": str(copy_md),
    }
