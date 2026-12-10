"""FastMCP server for ai-daily-brief (Original Light-First Modular Motion Library Cartridge).

Shares the exact ES module motion library (./motion_lib/) with the interactive
Motion Lab visual acceptance studio:
  1. build_deck   - Load curated modular timeline JSON or auto-route stories from news.db
  2. render_voice - 4-way concurrent edge-tts (+13%) calm news narration & exact timings
  3. export_video - Parallel headless Chrome Canvas2D (render_c2v.mjs) -> FFmpeg 1080p@24fps -14 LUFS
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import time
import wave
from datetime import datetime
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP

HERE = Path(__file__).resolve().parent
mcp = FastMCP("ai-daily-brief")

VOICES: dict[str, tuple[str, str]] = {
    "xiaoxiao": ("zh-CN-XiaoxiaoNeural", "晓晓 · 晨报女声 (+13%)"),
    "yunyang": ("zh-CN-YunyangNeural", "云扬 · 新闻男声 (+13%)"),
    "yunxi": ("zh-CN-YunxiNeural", "云希 · 沉稳男声 (+13%)"),
}

THEME_LABELS: dict[str, str] = {
    "editorial-morning": "晨报暖白 · Morning Broadsheet",
    "studio-slate": "雾蓝演播 · Cool Newsroom",
    "night-desk": "晚报深炭 · Evening Desk",
}

PAUSE_BETWEEN_SHOTS = 0.24
LEAD_IN_SEC = 0.14
TAIL_PAD_SEC = 0.55


def _env_path(key: str, fallback: Path) -> Path:
    val = (os.environ.get(key) or "").strip()
    return Path(val) if val else fallback


def _ffmpeg_bin() -> str:
    return (os.environ.get("CF_FFMPEG_BIN") or "").strip() or shutil.which("ffmpeg") or "ffmpeg"


def _node_bin() -> str:
    env_v = (os.environ.get("CF_NODE_BIN") or "").strip()
    if env_v and env_v != "none" and Path(env_v).is_file():
        return env_v
    found = shutil.which("node")
    if found:
        return found
    for cand in (
        Path.home() / "AppData/Local/nodejs/node.exe",
        Path("C:/Program Files/nodejs/node.exe"),
        Path("/usr/bin/node"),
        Path("/usr/local/bin/node"),
    ):
        if cand.is_file():
            return str(cand)
    return "node"


def _fmt_tc(sec: float) -> str:
    s = max(0, int(round(sec)))
    return f"{s // 60:02d}:{s % 60:02d}"


def _resolve_image(raw: str, evidence_dir: Path) -> str:
    if not raw:
        return ""
    p = Path(raw)
    if p.is_file():
        return str(p)
    cand = evidence_dir / raw
    return str(cand) if cand.is_file() else ""


def _resolve_script_path(script_file: str, db_path: Path, media_dir: Path) -> Path | None:
    s = (script_file or "").strip()
    if not s or s.lower() == "auto":
        return None
    for cand in (Path(s), db_path.parent / s, media_dir / s, HERE / s):
        if cand.is_file():
            return cand
    raise FileNotFoundError(f"未找到稿件文件: {script_file}")


def _query_db_clusters(db_path: Path, limit: int) -> list[dict[str, Any]]:
    if not db_path.is_file():
        return []
    conn = sqlite3.connect(str(db_path), timeout=15)
    conn.row_factory = sqlite3.Row
    try:
        rows = conn.execute(
            """
            SELECT cluster_id, headline, zh_headline, summary, key_takeaway,
                   category, primary_source_name, primary_source_url,
                   heat_score, community_score, last_seen_at
            FROM story_clusters
            WHERE editorial_flag != 'ignored'
            ORDER BY heat_score DESC, last_seen_at DESC
            LIMIT ?
            """,
            (limit,),
        ).fetchall()
        out: list[dict[str, Any]] = []
        for r in rows:
            cid = r["cluster_id"]
            imgs = [
                x["local_rel_path"]
                for x in conn.execute(
                    "SELECT local_rel_path FROM evidence_assets WHERE cluster_id = ? AND width >= 480 AND height >= 260 ORDER BY width * height DESC LIMIT 3",
                    (cid,),
                ).fetchall()
            ]
            quotes = [
                dict(x)
                for x in conn.execute(
                    "SELECT speaker, role_or_channel, quote_text, zh_translation, score FROM evidence_quotes WHERE cluster_id = ? ORDER BY score DESC, id ASC LIMIT 3",
                    (cid,),
                ).fetchall()
            ]
            item = dict(r)
            item["topic_title"] = (r["zh_headline"] or r["headline"] or "").strip()
            item["summary_zh"] = (r["key_takeaway"] or r["summary"] or "").strip()
            item["source_name"] = r["primary_source_name"] or ""
            item["canonical_url"] = r["primary_source_url"] or ""
            item["images"] = imgs
            item["quotes"] = quotes
            out.append(item)
        return out
    finally:
        conn.close()


def _auto_deck_from_db(db_path: Path, evidence_dir: Path, count: int) -> dict[str, Any]:
    clusters = _query_db_clusters(db_path, count)
    today = datetime.now().strftime("%Y-%m-%d")
    previews: list[str] = []
    for c in clusters:
        for rel in c["images"]:
            if _resolve_image(rel, evidence_dir) and rel not in previews:
                previews.append(rel)
                break
        if len(previews) >= 4:
            break

    shots: list[dict[str, Any]] = [
        {
            "id": "s01_opener",
            "kind": "morning_opener",
            "chapter": "00 开场",
            "brand_title": "AI 晨报",
            "brand_en": "MORNING TECH BRIEFING",
            "issue_label": f"{today} · {len(clusters)} 条一手精选",
            "lead_summary": f"今日整理 {len(clusters)} 条来自官方博客、GitHub 与开发者社区的一手技术动态。",
            "highlights": [{"tag": c["category"] or "要闻", "title": (c["topic_title"] or "")[:28]} for c in clusters[:3]],
            "preview_images": previews,
            "speech": f"各位好，欢迎收看 {today} AI 晨报，本期整理 {len(clusters)} 条一手前沿动态。",
        }
    ]
    sources_used: list[dict[str, Any]] = []
    # Rotate clean non-repeating templates automatically when running from raw DB
    cycle = ["metric_brief", "dossier_highlight", "comment_feed", "event_timeline"]
    for idx, c in enumerate(clusters, 1):
        title = (c["topic_title"] or "").strip()
        summary = (c["summary_zh"] or title).strip()
        parts = [p.strip() for p in re.split(r"[。；\n]+", summary) if p.strip()]
        img_rel = next((p for p in c["images"] if _resolve_image(p, evidence_dir)), "")
        score = int(round(float(c.get("community_score") or c.get("heat_score") or 0)))
        qs = c.get("quotes") or []
        if len(qs) >= 2 and idx % 3 == 0:
            kind = "comment_feed"
        elif not img_rel:
            kind = "dossier_highlight"
        else:
            kind = cycle[(idx - 1) % len(cycle)]
            if kind == "comment_feed" and len(qs) < 2:
                kind = "metric_brief"
            if kind == "event_timeline" and len(parts) < 2:
                kind = "metric_brief"

        base: dict[str, Any] = {
            "id": f"s{idx + 1:02d}",
            "kind": kind,
            "transition": "fade" if idx % 2 == 0 else "cut",
            "chapter": f"{idx:02d} {title[:8]}",
            "index_label": f"{idx:02d} / {len(clusters):02d} · {c['category'] or '要闻'}",
            "source_tag": c["source_name"] or "news.db",
            "tag": c["category"] or "AI 快讯",
            "headline": title,
            "image_path": img_rel,
            "captions": [{"zh": f"第 {idx} 条：{{{title[:14]}}}{title[14:26]}", "sub": (parts[0] if parts else title)[:48]}],
            "speech": f"第 {idx} 条，{title}。{parts[0] if parts else ''}",
        }
        if kind == "metric_brief":
            base.update({"metric_value": score, "metric_unit": "分", "metric_delta": c["source_name"] or "", "bullets": parts[:2] or [title]})
        elif kind == "dossier_highlight":
            base.update({
                "doc_header": f"SOURCE · {(c['source_name'] or 'BRIEF').upper()}",
                "doc_title": title,
                "doc_paragraphs": parts[:3] or [title],
                "highlight_lines": [0],
                "stamp_text": "一手核验",
                "points": [{"label": f"要点 0{i + 1}", "text": p} for i, p in enumerate((parts[:3] or [title]))],
            })
        elif kind == "comment_feed":
            base.update({
                "fact_summary": parts[0] if parts else title,
                "comments": [
                    {"author": q.get("speaker") or "评论", "channel": q.get("role_or_channel") or "社区", "stance": "一线原话", "tone": "brand" if i == 0 else "signal", "text": (q.get("zh_translation") or q.get("quote_text") or "")[:90]}
                    for i, q in enumerate(qs[:3])
                ],
            })
        elif kind == "event_timeline":
            base.update({
                "metric_num": str(score),
                "metric_unit": "社区热度",
                "steps": [{"stage": f"要点 0{i + 1}", "title": p[:16], "desc": p} for i, p in enumerate((parts[:3] or [title]))],
            })
        shots.append(base)
        sources_used.append({
            "index": idx,
            "cluster_id": c["cluster_id"],
            "index_label": f"{idx:02d} {title[:8]}",
            "tag": c["category"] or "要闻",
            "headline": title,
            "source_name": c["source_name"] or "",
            "source_url": c["canonical_url"] or "",
            "metric_badge": c["source_name"] or "",
            "evidence_images": c["images"][:2],
        })

    shots.append({
        "id": "s_closing",
        "kind": "takeaway_closing",
        "transition": "fade",
        "chapter": "结语",
        "index_label": "结语 · 今日速记",
        "source_tag": f"AI 晨报 · {today}",
        "headline": "本期三条核心动态回顾",
        "takeaways": [{"num": f"0{i + 1}", "label": (c["category"] or "焦点"), "text": (c["topic_title"] or "")[:52]} for i, c in enumerate(clusters[:3])],
        "signoff": "以上就是本期 AI 晨报，感谢收看。",
        "captions": [{"zh": "以上就是本期 AI 晨报全部内容，我们下期见", "sub": f"{today} · 共整理 {len(clusters)} 条一手信源"}],
        "speech": "以上就是本期 AI 晨报的全部内容，我们下期再见。",
    })
    return {
        "title": f"{today} AI 晨报（{len(clusters)} 条速览）",
        "brand_name": "AI 晨报",
        "brand_en": "MORNING TECH BRIEF",
        "date_label": today,
        "script_model": "auto-modular-router",
        "story_count": len(clusters),
        "shots": shots,
        "sources_used": sources_used,
    }


@mcp.tool()
def build_deck(story_count: str = "10", script_file: str = "auto") -> dict[str, Any]:
    """Build or load a modular, zero-repetition editorial news shot timeline."""
    db_path = _env_path("CF_NEWS_DB", HERE / "news.db")
    evidence_dir = _env_path("CF_EVIDENCE_DIR", db_path.parent / "evidence")
    media_dir = _env_path("CF_MEDIA_DIR", db_path.parent / "media")
    count = max(3, min(14, int(story_count) if str(story_count).isdigit() else 10))

    sp = _resolve_script_path(script_file, db_path, media_dir)
    if sp is None:
        raw = _auto_deck_from_db(db_path, evidence_dir, count)
        script_model = raw["script_model"]
    else:
        raw = json.loads(sp.read_text(encoding="utf-8"))
        script_model = f"modular-c2v ({sp.name})"

    image_files: dict[str, str] = {}

    def _reg(rel: str) -> str:
        resolved = _resolve_image(rel, evidence_dir)
        if not resolved:
            return ""
        key = re.sub(r"[^A-Za-z0-9_.-]+", "_", rel)
        image_files[key] = resolved
        return key

    shots: list[dict[str, Any]] = []
    for s in raw.get("shots") or []:
        ns = dict(s)
        if ns.get("image_path"):
            ns["image_key"] = _reg(ns["image_path"])
        if ns.get("preview_images"):
            ns["preview_keys"] = [k for k in (_reg(p) for p in ns["preview_images"]) if k]
        if ns.get("panels"):
            ns["panels"] = [{**p, "image_key": _reg(p.get("image_path", ""))} for p in ns["panels"]]
        shots.append(ns)

    return {
        "title": raw.get("title") or f"AI 晨报（{count} 条）",
        "brand_name": raw.get("brand_name") or "AI 晨报",
        "brand_en": raw.get("brand_en") or "MORNING TECH BRIEF",
        "date_label": raw.get("date_label") or datetime.now().strftime("%Y-%m-%d"),
        "script_model": script_model,
        "story_count": raw.get("story_count") or count,
        "script_file_input": script_file,
        "shots": shots,
        "image_files": image_files,
        "sources_used": raw.get("sources_used") or [],
    }


def _synth_batch_edge_tts(tasks: list[tuple[str, Path]], voice_id: str, rate: str = "+13%") -> None:
    import edge_tts

    proxy_env = (os.environ.get("CF_HTTP_PROXY") or "").strip()
    attempts: list[str | None] = [None] + ([proxy_env] if proxy_env else [])

    async def _one(sem: asyncio.Semaphore, text: str, out_mp3: Path) -> None:
        async with sem:
            last_err: Exception | None = None
            for proxy in attempts:
                try:
                    comm = edge_tts.Communicate(text=text, voice=voice_id, rate=rate, proxy=proxy or None)
                    await comm.save(str(out_mp3))
                    if out_mp3.is_file() and out_mp3.stat().st_size > 200:
                        return
                except Exception as exc:
                    last_err = exc
            raise RuntimeError(f"edge-tts 合成失败: {last_err}")

    async def _all() -> None:
        sem = asyncio.Semaphore(4)
        await asyncio.gather(*(_one(sem, txt, mp3) for txt, mp3 in tasks))

    asyncio.run(_all())


def _mp3_to_pcm_wav(ffmpeg: str, src_mp3: Path, dst_wav: Path) -> float:
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-i", str(src_mp3), "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le", str(dst_wav)],
        check=True,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    with wave.open(str(dst_wav), "rb") as w:
        return w.getnframes() / float(w.getframerate())


def _silence_bytes(sec: float, rate: int = 48000, channels: int = 2) -> bytes:
    return b"\x00" * (max(0, int(round(sec * rate))) * channels * 2)


@mcp.tool()
def render_voice(deck: dict[str, Any], voice: str = "xiaoxiao") -> dict[str, Any]:
    """Synthesize calm news voiceover for every shot and compute exact timeline cuts."""
    media_dir = _env_path("CF_MEDIA_DIR", HERE / "out")
    media_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    work_dir = media_dir / f".c2v_work_{stamp}"
    audio_dir = work_dir / "audio"
    audio_dir.mkdir(parents=True, exist_ok=True)

    voice_key = voice if voice in VOICES else "xiaoxiao"
    voice_id, voice_label = VOICES[voice_key]
    ffmpeg = _ffmpeg_bin()
    shots: list[dict[str, Any]] = deck.get("shots") or []

    speeches = [(s.get("speech") or s.get("headline") or "").strip() for s in shots]
    tts_tasks = [(txt, audio_dir / f"clip_{idx:03d}.mp3") for idx, txt in enumerate(speeches)]
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
        pool.submit(_synth_batch_edge_tts, tts_tasks, voice_id, "+13%").result()

    master_wav = work_dir / "master.wav"
    segments: list[dict[str, Any]] = []
    chapters: list[dict[str, Any]] = []
    seen_chapters: set[str] = set()
    cursor = 0.0

    with wave.open(str(master_wav), "wb") as out_w:
        out_w.setnchannels(2)
        out_w.setsampwidth(2)
        out_w.setframerate(48000)
        out_w.writeframes(_silence_bytes(LEAD_IN_SEC))
        cursor += LEAD_IN_SEC

        for idx, (shot, speech) in enumerate(zip(shots, speeches)):
            mp3 = audio_dir / f"clip_{idx:03d}.mp3"
            wav = audio_dir / f"clip_{idx:03d}.wav"
            speech_dur = _mp3_to_pcm_wav(ffmpeg, mp3, wav)

            pad = TAIL_PAD_SEC if idx == len(shots) - 1 else PAUSE_BETWEEN_SHOTS
            seg_a = 0.0 if idx == 0 else cursor
            with wave.open(str(wav), "rb") as in_w:
                out_w.writeframes(in_w.readframes(in_w.getnframes()))
            out_w.writeframes(_silence_bytes(pad))
            cursor += speech_dur + pad

            segments.append(
                {
                    "index": idx,
                    "shot_id": shot.get("id") or f"s{idx:02d}",
                    "a": round(seg_a, 3),
                    "b": round(cursor, 3),
                    "speech_end": round(cursor - pad, 3),
                    "speech": speech,
                }
            )
            ch = shot.get("chapter") or ""
            if ch and ch not in seen_chapters:
                seen_chapters.add(ch)
                if chapters:
                    chapters[-1]["end_sec"] = round(seg_a, 2)
                chapters.append(
                    {"label": ch, "start_sec": round(seg_a, 2), "end_sec": round(cursor, 2), "timecode": _fmt_tc(seg_a)}
                )
        if chapters:
            chapters[-1]["end_sec"] = round(cursor, 2)

    return {
        "stamp": stamp,
        "work_dir": str(work_dir),
        "master_wav": str(master_wav),
        "voice_key": voice_key,
        "voice_label": voice_label,
        "duration_sec": round(cursor, 2),
        "segments": segments,
        "chapters": chapters,
    }


@mcp.tool()
def export_video(deck: dict[str, Any], voice_plan: dict[str, Any], theme: str = "editorial-morning") -> dict[str, Any]:
    """Render 1080p@24fps modular editorial news MP4 via parallel headless Chrome -> FFmpeg."""
    media_dir = _env_path("CF_MEDIA_DIR", HERE / "out")
    media_dir.mkdir(parents=True, exist_ok=True)
    theme_key = theme if theme in THEME_LABELS else "editorial-morning"
    work_dir = Path(voice_plan["work_dir"])
    work_dir.mkdir(parents=True, exist_ok=True)

    shots_in: list[dict[str, Any]] = deck.get("shots") or []
    segments: list[dict[str, Any]] = voice_plan.get("segments") or []
    date_label = deck.get("date_label") or datetime.now().strftime("%Y-%m-%d")
    stamp = voice_plan.get("stamp") or datetime.now().strftime("%Y%m%d_%H%M%S")

    timed_shots: list[dict[str, Any]] = []
    for shot, seg in zip(shots_in, segments):
        ns = dict(shot)
        a, b = float(seg["a"]), float(seg["b"])
        ns["a"] = a
        ns["b"] = b
        caps = ns.get("captions") or []
        if caps:
            weights = [max(4, len(c.get("zh", ""))) for c in caps]
            tot = float(sum(weights))
            c_cur = a
            timed_caps = []
            for c, w in zip(caps, weights):
                c_nxt = min(b, c_cur + (b - a) * (w / tot))
                timed_caps.append({**c, "a": round(c_cur, 3), "b": round(c_nxt, 3)})
                c_cur = c_nxt
            if timed_caps:
                timed_caps[-1]["b"] = b
            ns["captions"] = timed_caps
        timed_shots.append(ns)

    spec = {
        "theme": theme_key,
        "title": deck.get("title", "AI 晨报"),
        "brand_name": deck.get("brand_name", "AI 晨报"),
        "brand_en": deck.get("brand_en", "MORNING TECH BRIEF"),
        "date_label": date_label,
        "duration_sec": float(voice_plan["duration_sec"]),
        "shots": timed_shots,
        "image_files": deck.get("image_files") or {},
    }
    spec_path = work_dir / "c2v_spec.json"
    spec_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")

    episode_id = f"ai_morning_{stamp}_{theme_key}"
    out_mp4 = media_dir / f"{episode_id}.mp4"
    out_cover = media_dir / f"cover_{stamp}_{theme_key}.png"
    out_script = media_dir / f"script_{stamp}_{theme_key}.md"
    out_meta = media_dir / f"{episode_id}.meta.json"

    node_bin = _node_bin()
    ffmpeg_bin = _ffmpeg_bin()
    render_js = HERE / "render_c2v.mjs"
    render_log = work_dir / "render_c2v.log"

    cmd = [
        node_bin,
        str(render_js),
        "--spec", str(spec_path),
        "--audio", str(voice_plan["master_wav"]),
        "--out", str(out_mp4),
        "--cover", str(out_cover),
        "--fps", "24",
        "--workers", "3",
        "--ffmpeg", ffmpeg_bin,
    ]
    with render_log.open("wb") as log_fp:
        res = subprocess.run(cmd, cwd=str(work_dir), stdin=subprocess.DEVNULL, stdout=log_fp, stderr=subprocess.STDOUT)
    if res.returncode != 0 or not out_mp4.is_file():
        tail = render_log.read_text(encoding="utf-8", errors="replace")[-1400:]
        raise RuntimeError(f"c2v 渲染失败 (exit={res.returncode}):\n{tail}")

    unique_modules = list(dict.fromkeys(s.get("kind") for s in timed_shots if s.get("kind")))

    vault_items_state: dict[str, Any] = {}
    vault_state_path = media_dir.parent / "vaults" / "ai-daily-brief__motion-lib.json"
    if vault_state_path.is_file():
        try:
            vs_doc = json.loads(vault_state_path.read_text(encoding="utf-8"))
            if isinstance(vs_doc.get("items"), dict):
                vault_items_state = vs_doc["items"]
        except Exception:
            vault_items_state = {}

    snapshot_items: list[dict[str, Any]] = []
    for mod_id in unique_modules:
        mod_file = HERE / "motion_lib" / "shots" / f"{mod_id}.mjs"
        sha8 = ""
        if mod_file.is_file():
            sha8 = hashlib.sha256(mod_file.read_bytes()).hexdigest()[:8]
        st_rec = vault_items_state.get(mod_id) if isinstance(vault_items_state.get(mod_id), dict) else {}
        snapshot_items.append(
            {
                "id": mod_id,
                "sha8": sha8,
                "status": st_rec.get("status") or "pending",
                "note": st_rec.get("note") or "",
            }
        )

    md_lines = [
        f"# {deck.get('title', 'AI 晨报')}",
        "",
        f"- 日期：{date_label}",
        f"- 视觉风格：{THEME_LABELS[theme_key]}",
        f"- 调用动效模块：{len(unique_modules)} 种不重样模块（{', '.join(unique_modules)}）",
        f"- 配音：{voice_plan['voice_label']}",
        f"- 时长：{voice_plan['duration_sec']}s（{len(timed_shots)} 镜头 · 1080p@24fps）",
        "",
    ]
    for idx, (s, seg) in enumerate(zip(timed_shots, segments), 1):
        label = s.get("headline") or s.get("chart_title") or s.get("question") or s.get("brand_title") or s.get("header_badge") or ""
        md_lines.append(f"## [{_fmt_tc(seg['a'])}] 镜头 {idx:02d} · `{s.get('kind')}` · {label}")
        for c in s.get("captions") or []:
            md_lines.append(f"- 字幕：{c.get('zh', '')} — {c.get('sub', '')}")
        md_lines.append(f"> 口播：{seg.get('speech', '')}")
        md_lines.append("")
    out_script.write_text("\n".join(md_lines), encoding="utf-8")

    chapters = voice_plan.get("chapters") or []
    meta = {
        "schema": "relay.episode-provenance/1",
        "episode_id": episode_id,
        "card_id": "ai-daily-brief",
        "created_at": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        "created_epoch": int(time.time()),
        "episode_title": deck.get("title", "AI 晨报"),
        "date_label": f"{date_label} · AI 晨报",
        "template_id": theme_key,
        "template_name": f"{THEME_LABELS[theme_key]}（{len(unique_modules)} 动效模块）",
        "aspect": "landscape-16x9",
        "video_spec": "1920x1080 @ 24fps (原创浅色模块化动效库 · -14 LUFS)",
        "duration_sec": voice_plan["duration_sec"],
        "voice_engine": f"{voice_plan['voice_label']} (edge-tts)",
        "script_model": deck.get("script_model", "auto"),
        "evidence_image_count": len(deck.get("image_files") or {}),
        "inputs_used": {
            "story_count": str(deck.get("story_count", 10)),
            "voice": voice_plan["voice_key"],
            "theme": theme_key,
            "script_file": str(deck.get("script_file_input") or "auto"),
        },
        "files": {
            "video": out_mp4.name,
            "cover": out_cover.name,
            "script": out_script.name,
        },
        "chapters": chapters,
        "sources_used": deck.get("sources_used") or [],
        "vault_snapshot": {
            "schema": "relay.vault-snapshot/1",
            "vault_id": "motion-lib",
            "captured_at": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
            "items": snapshot_items,
        },
    }
    out_meta.write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")

    shutil.rmtree(work_dir, ignore_errors=True)
    ch_summary = " | ".join(f"{c['timecode']} {c['label']}" for c in chapters)
    return {
        "title": deck.get("title", "AI 晨报"),
        "slide_count": len(timed_shots),
        "duration_sec": voice_plan["duration_sec"],
        "voice_label": voice_plan["voice_label"],
        "video_path": str(out_mp4),
        "cover_path": str(out_cover),
        "script_path": str(out_script),
        "chapters_summary": ch_summary,
    }


if __name__ == "__main__":
    mcp.run(transport="stdio")
