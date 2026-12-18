"""Room 05 · ffprobe 硬核验收成片 + 回写上游 arsenal.db 消料台账 + 生成发布文案与时间轴 MD。"""

from __future__ import annotations

import datetime as dt
import json
import shutil
import sqlite3
import subprocess
import time
from pathlib import Path
from typing import Any

ROOT_DIR = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT_DIR / "data"
OUT_DIR = ROOT_DIR / "out"
EPISODES_DB = DATA_DIR / "c2v_episodes.db"


def _ffprobe_check(mp4_path: Path) -> dict[str, Any]:
    ffp = shutil.which("ffprobe") or "ffprobe"
    r = subprocess.run(
        [ffp, "-v", "error", "-show_format", "-show_streams", "-of", "json", str(mp4_path)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=20,
    )
    if r.returncode != 0:
        raise RuntimeError(f"ffprobe 核验失败：{r.stderr[:400]}")
    info = json.loads(r.stdout)
    v_stream = next((s for s in (info.get("streams") or []) if s.get("codec_type") == "video"), None)
    a_stream = next((s for s in (info.get("streams") or []) if s.get("codec_type") == "audio"), None)
    if not v_stream or not a_stream:
        raise RuntimeError(f"成片缺流：video={bool(v_stream)} audio={bool(a_stream)}")
    fmt = info.get("format") or {}
    dur = float(fmt.get("duration") or v_stream.get("duration") or 0.0)
    size_mb = round(mp4_path.stat().st_size / (1024.0 * 1024.0), 2)
    if dur < 8.0 or size_mb < 0.2:
        raise RuntimeError(f"成片异常过短或损坏：dur={dur:.1f}s size={size_mb}MB")
    return {
        "width": int(v_stream.get("width") or 0),
        "height": int(v_stream.get("height") or 0),
        "vcodec": str(v_stream.get("codec_name") or ""),
        "acodec": str(a_stream.get("codec_name") or ""),
        "duration_sec": round(dur, 2),
        "size_mb": size_mb,
    }


def _open_episodes_db() -> sqlite3.Connection:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(str(EPISODES_DB), timeout=10)
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS c2v_episodes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            seed_id TEXT NOT NULL,
            title TEXT NOT NULL,
            resolution TEXT NOT NULL,
            duration_sec REAL NOT NULL,
            size_mb REAL NOT NULL,
            modules_used TEXT NOT NULL,
            video_path TEXT NOT NULL,
            cover_path TEXT NOT NULL,
            contact_sheet_path TEXT NOT NULL,
            srt_path TEXT NOT NULL,
            copy_md_path TEXT NOT NULL,
            produced_at INTEGER NOT NULL
        )
        """
    )
    con.commit()
    return con


def _fmt_mmss(sec: float) -> str:
    s = max(0, int(round(sec)))
    return f"{s // 60:02d}:{s % 60:02d}"


def verify_and_commit_episode(
    render_pack: dict[str, Any],
    pick_mode: str = "next_ready",
) -> dict[str, Any]:
    """步骤 05：ffprobe 验真、回写上游 arsenal.db 消料状态、输出发布文案 MD。"""
    if render_pack.get("empty"):
        return {
            "title": str(render_pack.get("reason") or "上游原料仓暂无待消化 C2V 原料"),
            "ledger_status": "未消耗原料",
            "remaining_ready": "0 条",
            "video_specs": "—",
            "modules_used": "—",
            "audio_summary": "—",
            "video_path": "",
            "cover_path": "",
            "contact_sheet_path": "",
            "srt_path": "",
            "copy_md_path": "",
        }

    mp4_path = Path(str(render_pack["video_path"]))
    probe = _ffprobe_check(mp4_path)
    board = render_pack["storyboard"]
    seed = render_pack["seed"]
    now_ts = int(time.time())

    # 回写上游 arsenal.db 消料台账
    mode = (pick_mode or "next_ready").strip().lower()
    arsenal_db = Path(str(render_pack.get("arsenal_db_path") or ""))
    ledger_status = "试片模式（未扣减库存）"
    remaining_ready = int(render_pack.get("remaining_ready_before") or 0)

    if render_pack.get("from_warehouse") and arsenal_db.is_file():
        con_up = sqlite3.connect(str(arsenal_db), timeout=10)
        try:
            if mode != "preview_no_mark":
                con_up.execute(
                    "UPDATE feedstock_items SET status = 'produced' WHERE seed_id = ?",
                    (str(seed["seed_id"]),),
                )
                con_up.commit()
                ledger_status = f"已消化原料 #{str(seed['seed_id'])[:8]}（arsenal.db 状态已更新为 produced）"
            c2v_filter = "(recommended_pipeline LIKE '%C2V%' OR recommended_pipeline LIKE '%代码%' OR recommended_pipeline LIKE '%动画%')"
            remaining_ready = int(
                con_up.execute(f"SELECT COUNT(*) FROM feedstock_items WHERE status = 'ready' AND {c2v_filter}").fetchone()[0]
            )
        finally:
            con_up.close()
    elif not render_pack.get("from_warehouse"):
        ledger_status = "自定义选题直出（不占用原料仓）"

    # 写出可直接发布的视频文案 + 章节时间轴 MD
    copy_md = OUT_DIR / f"c2v_publish_copy_{now_ts}.md"
    chapters = "\n".join(
        f"- `{_fmt_mmss(a['start_sec'])} - {_fmt_mmss(a['end_sec'])}` **{a['kicker']} · {a['title']}**（模块 `{a['scene']}`）"
        for a in (board.get("acts") or [])
    )
    script_lines = "\n".join(
        f"**[{a['kicker']}] {a['title']}**\n" + "\n".join(f"> {ln}" for ln in (a.get("lines") or []))
        for a in (board.get("acts") or [])
    )
    md_text = f"""# {board.get('episode_title')}

> **画幅与核验**：`{probe['width']}x{probe['height']}` · `{probe['duration_sec']}s` · `{probe['size_mb']} MB` · 视频 `{probe['vcodec']}` / 音频 `{probe['acodec']}`（`-14 LUFS` 标准化）
> **消化原料**：`{seed.get('seed_id')}`（来自母版：《{seed.get('parent_title') or 'C2V 机制动画'}》）
> **生成时间**：{dt.datetime.now().strftime('%Y-%m-%d %H:%M')}

## 一、推荐发布标题与简介

- **主标题**：{board.get('episode_title')}
- **封面大字**：{board.get('cover_headline')} / {board.get('cover_subline')}
- **简介文案**：
  {seed.get('opening_hook')}
  本期用 100% 程序化确定性代码动画（`frame(t)`）带你推演完整机制：{seed.get('twist_payoff')}
- **推荐标签**：`#科普动画` `#博弈论` `#底层逻辑` `#可视化` `#认知升级`

## 二、章节时间轴（可直接粘进 B 站 / YouTube 简介）
{chapters}

## 三、完整解说词脚本
{script_lines}
"""
    copy_md.write_text(md_text, encoding="utf-8")

    # 写入本卡带成片台账
    mods_str = " → ".join(render_pack.get("modules_used") or [])
    con_ep = _open_episodes_db()
    try:
        con_ep.execute(
            """
            INSERT INTO c2v_episodes (
                seed_id, title, resolution, duration_sec, size_mb, modules_used,
                video_path, cover_path, contact_sheet_path, srt_path, copy_md_path, produced_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                str(seed.get("seed_id") or ""),
                str(board.get("episode_title") or ""),
                f"{probe['width']}x{probe['height']}",
                probe["duration_sec"],
                probe["size_mb"],
                mods_str,
                str(mp4_path),
                str(render_pack["cover_path"]),
                str(render_pack["contact_sheet_path"]),
                str(render_pack["srt_path"]),
                str(copy_md),
                now_ts,
            ),
        )
        con_ep.commit()
    finally:
        con_ep.close()

    return {
        "title": str(board.get("episode_title") or ""),
        "ledger_status": ledger_status,
        "remaining_ready": f"还剩 {remaining_ready} 条未消化 2D C2V 原料",
        "video_specs": f"{probe['width']}x{probe['height']} · {probe['duration_sec']}s · {probe['size_mb']}MB ({probe['vcodec']}/{probe['acodec']})",
        "modules_used": mods_str,
        "audio_summary": f"{render_pack.get('voice_summary', '')} + 立体声脉冲底噪/音效 (-14 LUFS)",
        "video_path": str(mp4_path),
        "cover_path": str(render_pack["cover_path"]),
        "contact_sheet_path": str(render_pack["contact_sheet_path"]),
        "srt_path": str(render_pack["srt_path"]),
        "copy_md_path": str(copy_md),
    }
