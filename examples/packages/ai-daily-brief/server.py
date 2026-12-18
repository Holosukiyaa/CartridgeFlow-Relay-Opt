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


def _load_step_strategy(step_id: str) -> dict[str, Any]:
    """读取由 CF-Relay 试跑/运行宿主注入的当前预设策略上下文（未设置时返回空字典，保持完全向后兼容）。"""
    p = (os.environ.get("CF_RELAY_PRESET_FILE") or "").strip()
    if not p:
        return {}
    try:
        doc = json.loads(Path(p).read_text(encoding="utf-8"))
        step_cfg = (doc.get("steps") or {}).get(step_id)
        if isinstance(step_cfg, dict):
            return step_cfg
    except Exception:
        pass
    return {}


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


def _find_fallback_brief_json(db_path: Path, media_dir: Path) -> Path | None:
    """当 auto 模式本机未建 news.db（或库为空）时，自动回落至本地最新 brief_*.json 真实样本，避免产出空壳。"""
    cands: list[Path] = []
    for folder in (HERE, db_path.parent, media_dir):
        if folder.is_dir():
            cands.extend(sorted(folder.glob("brief_*.json"), reverse=True))
    return cands[0] if cands else None


WRAPPER_KINDS = {"morning_opener", "agenda_rail", "takeaway_closing"}


def _extract_raw_facts(shot: dict[str, Any], src_rec: dict[str, Any] | None) -> list[str]:
    facts: list[str] = []
    for k in ("doc_paragraphs", "bullets"):
        vals = shot.get(k)
        if isinstance(vals, list):
            for x in vals:
                s = str(x).strip()
                if s and s not in facts:
                    facts.append(s)
    if shot.get("fact_summary"):
        s = str(shot["fact_summary"]).strip()
        if s and s not in facts:
            facts.append(s)
    if isinstance(shot.get("points"), list):
        for p in shot["points"]:
            if isinstance(p, dict):
                lbl = str(p.get("label") or "").strip()
                txt = str(p.get("text") or "").strip()
                line = f"{lbl}：{txt}" if lbl and txt else (txt or lbl)
                if line and line not in facts:
                    facts.append(line)
    if isinstance(shot.get("steps"), list):
        for p in shot["steps"]:
            if isinstance(p, dict):
                st = str(p.get("stage") or p.get("title") or "").strip()
                desc = str(p.get("desc") or "").strip()
                line = f"{st}：{desc}" if st and desc else (desc or st)
                if line and line not in facts:
                    facts.append(line)
    if isinstance(shot.get("comments"), list):
        for c in shot["comments"][:3]:
            if isinstance(c, dict):
                who = str(c.get("author") or "社区").strip()
                txt = str(c.get("text") or "").strip()
                if txt:
                    facts.append(f"原话（{who}）：{txt}")
    if isinstance(shot.get("bars"), list):
        for b in shot["bars"][:4]:
            if isinstance(b, dict):
                lbl = str(b.get("label") or "").strip()
                val = str(b.get("value_label") or b.get("value") or "").strip()
                if lbl:
                    facts.append(f"榜单：{lbl} ({val})" if val else f"榜单：{lbl}")
    if isinstance(shot.get("rows"), list):
        for r in shot["rows"][:4]:
            if isinstance(r, dict):
                lbl = str(r.get("label") or r.get("name") or "").strip()
                val = str(r.get("value_label") or r.get("value") or r.get("note") or "").strip()
                if lbl:
                    facts.append(f"{lbl}：{val}" if val else lbl)
    if isinstance(shot.get("specs"), list):
        for sp in shot["specs"][:4]:
            if isinstance(sp, dict):
                k_lbl = str(sp.get("label") or sp.get("title") or "").strip()
                v_txt = str(sp.get("value") or sp.get("desc") or sp.get("detail") or "").strip()
                if k_lbl or v_txt:
                    facts.append(f"{k_lbl}：{v_txt}" if k_lbl and v_txt else (k_lbl or v_txt))
    if isinstance(shot.get("nodes"), list):
        for nd in shot["nodes"][:4]:
            if isinstance(nd, dict):
                t = str(nd.get("title") or nd.get("label") or "").strip()
                d = str(nd.get("desc") or nd.get("sub") or nd.get("detail") or "").strip()
                if t or d:
                    facts.append(f"{t}：{d}" if t and d else (t or d))
    if isinstance(shot.get("footer_notes"), list):
        for fn in shot["footer_notes"][:3]:
            s = str(fn).strip() if not isinstance(fn, dict) else str(fn.get("text") or fn.get("label") or "").strip()
            if s and s not in facts:
                facts.append(s)
    if shot.get("callout_title") or shot.get("callout_sub"):
        ct = str(shot.get("callout_title") or "").strip()
        cs = str(shot.get("callout_sub") or "").strip()
        line = f"{ct}：{cs}" if ct and cs else (ct or cs)
        if line and line not in facts:
            facts.append(line)
    if isinstance(shot.get("side_notes"), list):
        for sn in shot["side_notes"][:4]:
            s = str(sn).strip() if not isinstance(sn, dict) else "：".join(x for x in (str(sn.get("label") or sn.get("title") or "").strip(), str(sn.get("text") or sn.get("desc") or "").strip()) if x)
            if s and s not in facts:
                facts.append(s)
    for side_key in ("left", "right"):
        side = shot.get(side_key)
        if isinstance(side, dict):
            st = str(side.get("title") or side.get("label") or side.get("stance") or "").strip()
            sd = str(side.get("summary") or side.get("metric") or side.get("text") or "").strip()
            if not sd and isinstance(side.get("points"), list):
                sd = "；".join(str(x).strip() for x in side["points"][:2] if str(x).strip())
            if st or sd:
                facts.append(f"{st}：{sd}" if st and sd else (st or sd))
    if not facts and src_rec:
        h = str(src_rec.get("headline") or "").strip()
        if h:
            facts.append(h)
    return facts[:6]


def _build_shot_before_text(shot: dict[str, Any], src_rec: dict[str, Any] | None) -> str:
    facts = _extract_raw_facts(shot, src_rec)
    if facts:
        return "；".join(facts[:2])
    return str(shot.get("headline") or shot.get("chapter") or "")


def _resolve_news_db_path() -> Path:
    env_v = (os.environ.get("CF_NEWS_DB") or "").strip()
    if env_v:
        return Path(env_v)
    for cand in (
        HERE / "news.db",
        Path.cwd() / "news-data" / "news.db",
        HERE.parent.parent / "news-data" / "news.db",
        HERE.parent.parent / "data" / "news.db",
    ):
        if cand.is_file():
            return cand
    return HERE / "news.db"


def _count_db_news_items(db_path: Path) -> tuple[int, int]:
    if not db_path.is_file():
        return (0, 0)
    try:
        conn = sqlite3.connect(str(db_path), timeout=5)
        try:
            tables = {r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()}
            n_items = int(conn.execute("SELECT COUNT(*) FROM news_items WHERE editorial_flag != 'ignored'").fetchone()[0]) if "news_items" in tables else 0
            n_clusters = int(conn.execute("SELECT COUNT(*) FROM story_clusters WHERE editorial_flag != 'ignored'").fetchone()[0]) if "story_clusters" in tables else 0
            return (n_items, n_clusters)
        finally:
            conn.close()
    except Exception:
        return (0, 0)


def _load_upstream_sources() -> tuple[str, list[dict[str, Any]]]:
    for cand in (
        HERE.parent / "news-harvester" / "sources.json",
        HERE / "sources.json",
    ):
        if cand.is_file():
            try:
                doc = json.loads(cand.read_text(encoding="utf-8"))
                srcs = doc.get("sources")
                if isinstance(srcs, list):
                    return (str(cand), [s for s in srcs if isinstance(s, dict)])
            except Exception:
                pass
    return ("", [])


def _match_upstream_source(source_name: str, url: str, upstream_sources: list[dict[str, Any]]) -> dict[str, Any] | None:
    sn = (source_name or "").lower()
    u = (url or "").lower()
    for s in upstream_sources:
        name = str(s.get("name") or "")
        sid = str(s.get("id") or "")
        surl = str(s.get("url") or "").lower()
        if name and name.lower() == sn:
            return s
        if "github" in (sn + " " + u) and ("github" in sid or "github.com" in surl):
            return s
        if ("hacker news" in sn or "hn" in sn.split() or "ycombinator" in u) and ("hn" in sid or "hacker-news" in surl):
            return s
        if "openai" in (sn + " " + u) and "openai" in (sid + " " + surl):
            return s
        if "huggingface" in (sn + " " + u) and "huggingface" in surl:
            return s
        if "arxiv" in (sn + " " + u) and "arxiv" in surl:
            return s
        if "google" in (sn + " " + u) and "blog.google" in surl:
            return s
        if "techcrunch" in (sn + " " + u) and "techcrunch" in surl:
            return s
        if "simon" in (sn + " " + u) and "simonwillison" in surl:
            return s
    return None


def _query_db_clusters(db_path: Path, limit: int, allow_raw_items: bool = False) -> tuple[list[dict[str, Any]], str]:
    if not db_path.is_file():
        return ([], "")
    conn = sqlite3.connect(str(db_path), timeout=15)
    conn.row_factory = sqlite3.Row
    try:
        tables = {r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()}
        rows = []
        if "story_clusters" in tables:
            rows = conn.execute(
                """
                SELECT cluster_id, headline, zh_headline, summary, key_takeaway,
                       category, primary_source_name, primary_source_url,
                       heat_score, community_score, last_seen_at
                FROM story_clusters
                WHERE editorial_flag != 'ignored'
                ORDER BY CASE editorial_flag WHEN 'pinned' THEN 0 ELSE 1 END, heat_score DESC, last_seen_at DESC
                LIMIT ?
                """,
                (limit,),
            ).fetchall()
        if rows:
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
                item["record_id"] = str(cid)
                item["topic_title"] = (r["zh_headline"] or r["headline"] or "").strip()
                item["summary_zh"] = (r["key_takeaway"] or r["summary"] or "").strip()
                item["source_name"] = r["primary_source_name"] or ""
                item["canonical_url"] = r["primary_source_url"] or ""
                item["images"] = imgs
                item["quotes"] = quotes
                out.append(item)
            return (out, "story_clusters")
        if allow_raw_items and "news_items" in tables:
            nrows = conn.execute(
                """
                SELECT id, title, zh_title, source, category, summary, key_takeaway,
                       url, primary_source_url, score, fetched_at, editorial_flag
                FROM news_items
                WHERE editorial_flag != 'ignored'
                ORDER BY CASE editorial_flag WHEN 'pinned' THEN 0 ELSE 1 END, score DESC, fetched_at DESC
                LIMIT ?
                """,
                (limit,),
            ).fetchall()
            out_raw: list[dict[str, Any]] = []
            for r in nrows:
                item = dict(r)
                item["record_id"] = f"news_items#{r['id']}"
                item["topic_title"] = (r["zh_title"] or r["title"] or "").strip()
                item["summary_zh"] = (r["key_takeaway"] or r["summary"] or r["title"] or "").strip()
                item["source_name"] = r["source"] or ""
                item["canonical_url"] = (r["primary_source_url"] or r["url"] or "").strip()
                item["heat_score"] = r["score"] or 0
                item["community_score"] = r["score"] or 0
                item["images"] = []
                item["quotes"] = []
                out_raw.append(item)
            return (out_raw, "news_items")
        return ([], "")
    finally:
        conn.close()


def _auto_deck_from_db(db_path: Path, evidence_dir: Path, count: int, allow_raw_items: bool = False) -> dict[str, Any]:
    clusters, db_table = _query_db_clusters(db_path, count, allow_raw_items=allow_raw_items)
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
            "cluster_id": c.get("cluster_id") or "",
            "record_id": c.get("record_id") or c.get("cluster_id") or "",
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
        "db_table": db_table or "story_clusters",
        "story_count": len(clusters),
        "shots": shots,
        "sources_used": sources_used,
    }


@mcp.tool()
def build_deck(story_count: str = "10", script_file: str = "auto") -> dict[str, Any]:
    """Build or load a modular, zero-repetition editorial news shot timeline with real stage data_trace."""
    db_path = _resolve_news_db_path()
    evidence_dir = _env_path("CF_EVIDENCE_DIR", db_path.parent / "evidence")
    media_dir = _env_path("CF_MEDIA_DIR", db_path.parent / "media")
    db_news_count, db_clusters_count = _count_db_news_items(db_path)
    sources_file_path, upstream_sources = _load_upstream_sources()
    count = max(3, min(14, int(story_count) if str(story_count).isdigit() else 10))
    strategy = _load_step_strategy("build_deck")
    preset_id = strategy.get("preset_id") or os.environ.get("CF_RELAY_PRESET_ID") or None
    preset_name = strategy.get("preset_name") or "默认流程"
    strategy_mode = str(strategy.get("mode") or "flash_brief")
    disabled_substeps = list(strategy.get("disabled_substeps") or [])
    guidance = str(strategy.get("guidance") or "")

    req_script = (script_file or "").strip()
    explicit_db = req_script.lower() in {"news.db", "db", "sqlite"}
    sp = None if explicit_db else _resolve_script_path(script_file, db_path, media_dir)
    source_label = ""
    storage_kind = "script_json"
    storage_path = ""
    table_or_section = "shots + sources_used"
    if explicit_db:
        raw = _auto_deck_from_db(db_path, evidence_dir, max(count + 6, 14), allow_raw_items=True)
        script_model = raw["script_model"]
        table_or_section = str(raw.get("db_table") or "news_items")
        storage_kind = "sqlite_db"
        storage_path = str(db_path)
        source_label = f"{db_path.name} ({table_or_section})"
    elif sp is None:
        clusters, db_table = _query_db_clusters(db_path, max(count + 6, 14), allow_raw_items=False)
        if clusters:
            raw = _auto_deck_from_db(db_path, evidence_dir, max(count + 6, 14), allow_raw_items=False)
            script_model = raw["script_model"]
            table_or_section = db_table or "story_clusters"
            storage_kind = "sqlite_db"
            storage_path = str(db_path)
            source_label = f"{db_path.name} ({table_or_section})"
        else:
            fb = _find_fallback_brief_json(db_path, media_dir)
            if fb is not None:
                raw = json.loads(fb.read_text(encoding="utf-8"))
                script_model = f"preset-pipeline ({fb.name})"
                storage_kind = "script_json"
                storage_path = str(fb)
                source_label = fb.name
            else:
                raw = _auto_deck_from_db(db_path, evidence_dir, max(count + 6, 14), allow_raw_items=True)
                script_model = raw["script_model"]
                table_or_section = str(raw.get("db_table") or "news_items")
                storage_kind = "sqlite_db"
                storage_path = str(db_path)
                source_label = f"{db_path.name} ({table_or_section})" if raw.get("story_count") else "news.db (空)"
    else:
        raw = json.loads(sp.read_text(encoding="utf-8"))
        script_model = f"modular-c2v ({sp.name})"
        storage_kind = "script_json"
        storage_path = str(sp)
        source_label = sp.name

    image_files: dict[str, str] = {}

    def _reg(rel: str) -> str:
        resolved = _resolve_image(rel, evidence_dir)
        if not resolved:
            return ""
        key = re.sub(r"[^A-Za-z0-9_.-]+", "_", rel)
        image_files[key] = resolved
        return key

    raw_shots_all: list[dict[str, Any]] = [dict(s) for s in (raw.get("shots") or [])]
    raw_sources: list[dict[str, Any]] = [dict(s) for s in (raw.get("sources_used") or [])]

    head_wrappers = [s for s in raw_shots_all if s.get("kind") in {"morning_opener", "agenda_rail"}]
    tail_wrappers = [s for s in raw_shots_all if s.get("kind") == "takeaway_closing"]
    content_shots = [s for s in raw_shots_all if s.get("kind") not in WRAPPER_KINDS]

    # 1. 构造真实「整理前」原始候选列表（每条对应一个真实新闻/事件）
    candidate_items: list[dict[str, Any]] = []
    for idx, sh in enumerate(content_shots):
        src_rec = raw_sources[idx] if idx < len(raw_sources) else None
        title = (
            (src_rec or {}).get("headline")
            or sh.get("headline")
            or sh.get("chart_title")
            or sh.get("question")
            or sh.get("chapter")
            or f"新闻 #{idx + 1}"
        )
        source_name = (src_rec or {}).get("source_name") or sh.get("source_tag") or source_label
        tag = (src_rec or {}).get("tag") or sh.get("tag") or "科技"
        metric = (src_rec or {}).get("metric_badge") or ""
        url = (src_rec or {}).get("source_url") or ""
        raw_facts = _extract_raw_facts(sh, src_rec)
        item_id = f"item_{idx + 1:02d}"
        candidate_items.append({
            "id": item_id,
            "index": idx + 1,
            "shot": sh,
            "source_rec": src_rec,
            "title": str(title),
            "source": str(source_name),
            "tag": str(tag),
            "metric": str(metric),
            "url": str(url),
            "raw_facts": raw_facts,
            "before_text": _build_shot_before_text(sh, src_rec),
        })

    # 2. 按当前预设条数与模式真实执行筛选（记录真实保留 vs 真实筛除条目与原因）
    kept_items: list[dict[str, Any]] = []
    dropped_items: list[dict[str, Any]] = []
    dropped_by_id: dict[str, dict[str, Any]] = {}
    for item in candidate_items:
        sh_kind = item["shot"].get("kind", "")
        if strategy_mode == "deep_dive" and sh_kind == "bars_ranking" and len(candidate_items) > count:
            rec = {
                "item_id": item["id"],
                "raw_rank": item["index"],
                "title": item["title"],
                "source": item["source"],
                "tag": item["tag"],
                "metric": item["metric"],
                "reason": "深度演播模式跳过纯榜单速览，聚焦深度事件",
            }
            dropped_items.append(rec)
            dropped_by_id[item["id"]] = rec
            continue
        if len(kept_items) < count:
            kept_items.append(item)
        else:
            rec = {
                "item_id": item["id"],
                "raw_rank": item["index"],
                "title": item["title"],
                "source": item["source"],
                "tag": item["tag"],
                "metric": item["metric"],
                "reason": f"超出「{preset_name}」{count} 条上限（原始候选排第 {item['index']} 位）",
            }
            dropped_items.append(rec)
            dropped_by_id[item["id"]] = rec

    # 3. 整理成口播稿 & 分配动效镜头（产出真实 before -> after 对照记录）
    skip_motion = "route_motion" in disabled_substeps or strategy_mode == "insider_memo"
    skip_deep = "deep_context" in disabled_substeps
    transform_pairs: list[dict[str, Any]] = []
    pair_by_id: dict[str, dict[str, Any]] = {}
    kept_shots_out: list[dict[str, Any]] = []
    kept_sources_out: list[dict[str, Any]] = []

    for out_idx, item in enumerate(kept_items, 1):
        ns = dict(item["shot"])
        orig_kind = str(ns.get("kind") or "metric_brief")
        assigned_kind = "text_memo" if skip_motion else orig_kind
        ns["kind"] = assigned_kind
        speech_raw = str(ns.get("speech") or ns.get("voiceover") or "").strip()
        if strategy_mode == "insider_memo" and speech_raw:
            after_speech = f"【内参要点】{speech_raw}"
            ns["speech"] = after_speech
        elif strategy_mode == "deep_dive" and speech_raw:
            after_speech = speech_raw
        else:
            after_speech = speech_raw or item["before_text"]

        if ns.get("image_path"):
            ns["image_key"] = _reg(ns["image_path"])
        if ns.get("preview_images"):
            ns["preview_keys"] = [k for k in (_reg(p) for p in ns["preview_images"]) if k]
        if ns.get("panels"):
            ns["panels"] = [{**p, "image_key": _reg(p.get("image_path", ""))} for p in ns["panels"]]
        kept_shots_out.append(ns)
        if item["source_rec"]:
            kept_sources_out.append(item["source_rec"])

        cap_zh = ""
        caps = ns.get("captions") or []
        if isinstance(caps, list) and caps and isinstance(caps[0], dict):
            cap_zh = str(caps[0].get("zh") or "").replace("{", "").replace("}", "")
        pair_rec = {
            "item_id": item["id"],
            "index": out_idx,
            "raw_rank": item["index"],
            "before_title": item["title"],
            "before_meta": " · ".join(x for x in (item["source"], item["tag"], item["metric"]) if x),
            "before_text": item["before_text"],
            "before_url": item["url"],
            "after_title": item["title"],
            "after_text": after_speech,
            "after_caption": cap_zh,
            "after_badge": "纯文字内参（未配动效）" if skip_motion else orig_kind,
            "orig_kind": orig_kind,
            "action_label": "内参精炼" if strategy_mode == "insider_memo" else ("深度拆解口播" if strategy_mode == "deep_dive" else "大白话口播改写"),
        }
        transform_pairs.append(pair_rec)
        pair_by_id[item["id"]] = pair_rec

    # 3B. 为每一条候选新闻构建完整的单条溯源档案（含保留与筛除条目）
    total_cand = len(candidate_items)
    trace_items: list[dict[str, Any]] = []
    for item in candidate_items:
        iid = item["id"]
        pair = pair_by_id.get(iid)
        drop = dropped_by_id.get(iid)
        is_kept = pair is not None
        meta_parts = [x for x in (item["source"], item["tag"], item["metric"]) if x]
        if is_kept:
            sel_reason = (
                f"在 {total_cand} 条候选中排第 {item['index']} 位，满足「{preset_name}」上限 {count} 条与「{strategy_mode}」筛选条件，"
                f"保留为成稿第 {pair['index']} 条。"
            )
            deep_note = (
                "当前预设为极速模式，已跳过深度背景补充以缩短出稿时间。"
                if skip_deep
                else f"已保留该条原始细节与社区原话（共 {len(item['raw_facts'])} 条一手事实），供深度拆解引用。"
            )
            route_note = (
                "当前预设为纯文字内参模式，已跳过动效镜头分配，直接输出文字要点。"
                if skip_motion
                else f"已按内容形态匹配动效模块「{pair['orig_kind']}」，并绑定双行字幕轨道。"
            )
            journey = [
                {
                    "node_id": "query_db",
                    "label": "捞取新闻",
                    "status": "pass",
                    "badge": f"候选 #{item['index']:02d}/{total_cand}",
                    "detail": f"来自 {source_label} · {' · '.join(meta_parts) or '一手信源'}",
                },
                {
                    "node_id": "filter_rules",
                    "label": "筛选去重",
                    "status": "pass",
                    "badge": f"入选第 {pair['index']} 条",
                    "detail": sel_reason,
                },
                {
                    "node_id": "deep_context",
                    "label": "深度背景",
                    "status": "skip" if skip_deep else "pass",
                    "badge": "本预设跳过" if skip_deep else f"{len(item['raw_facts'])} 条事实",
                    "detail": deep_note,
                },
                {
                    "node_id": "rewrite_voiceover",
                    "label": "改写口播",
                    "status": "pass",
                    "badge": pair["action_label"],
                    "detail": f"按口径「{guidance[:42]}」整理为口播稿。" if guidance else f"完成{pair['action_label']}。",
                },
                {
                    "node_id": "route_motion",
                    "label": "分配镜头",
                    "status": "skip" if skip_motion else "pass",
                    "badge": "纯文字略过" if skip_motion else pair["orig_kind"],
                    "detail": route_note,
                },
            ]
        else:
            sel_reason = drop["reason"] if drop else f"未命中「{preset_name}」入选条件"
            deep_note = "条目已在筛选环节截断，未进入后续背景与改写环节。"
            journey = [
                {
                    "node_id": "query_db",
                    "label": "捞取新闻",
                    "status": "pass",
                    "badge": f"候选 #{item['index']:02d}/{total_cand}",
                    "detail": f"来自 {source_label} · {' · '.join(meta_parts) or '一手信源'}",
                },
                {
                    "node_id": "filter_rules",
                    "label": "筛选去重",
                    "status": "drop",
                    "badge": "本预设筛除",
                    "detail": sel_reason,
                },
            ]

        matched_feed = _match_upstream_source(item["source"], item["url"], upstream_sources)
        item_prov = {
            "storage_kind": storage_kind,
            "storage_label": source_label,
            "storage_path": storage_path,
            "table_or_section": table_or_section,
            "record_id": str((item["source_rec"] or {}).get("record_id") or item["shot"].get("id") or iid),
            "source_channel": item["source"],
            "source_url": item["url"],
            "feed_id": str((matched_feed or {}).get("id") or ""),
            "feed_name": str((matched_feed or {}).get("name") or ""),
            "feed_url": str((matched_feed or {}).get("url") or ""),
            "adapter": str((matched_feed or {}).get("adapter") or ""),
            "sources_file": sources_file_path,
            "db_path": str(db_path) if db_path.is_file() else "",
            "db_news_count": db_news_count,
            "db_clusters_count": db_clusters_count,
            "vault_id": "evidence-datastore",
        }
        trace_items.append({
            "id": iid,
            "raw_rank": item["index"],
            "total_candidates": total_cand,
            "output_rank": pair["index"] if pair else None,
            "status": "kept" if is_kept else "dropped",
            "title": item["title"],
            "source": item["source"],
            "tag": item["tag"],
            "metric": item["metric"],
            "url": item["url"],
            "source_file": source_label,
            "provenance": item_prov,
            "raw_facts": item["raw_facts"],
            "before_text": item["before_text"],
            "selection_rule": sel_reason,
            "deep_context_note": deep_note,
            "rewrite": {
                "action_label": pair["action_label"],
                "guidance": guidance,
                "after_text": pair["after_text"],
                "after_caption": pair["after_caption"],
            } if pair else None,
            "routing": {
                "skipped": skip_motion,
                "template": None if skip_motion else pair["orig_kind"],
                "badge": pair["after_badge"],
                "caption": pair["after_caption"],
            } if pair else None,
            "journey": journey,
        })

    # 组装最终下游 shots（视频模式保留片头片尾，纯文字内参模式只出干货分镜）
    final_shots: list[dict[str, Any]] = []
    if not skip_motion:
        for w in head_wrappers:
            nw = dict(w)
            if nw.get("preview_images"):
                nw["preview_keys"] = [k for k in (_reg(p) for p in nw["preview_images"]) if k]
            if nw.get("panels"):
                nw["panels"] = [{**p, "image_key": _reg(p.get("image_path", ""))} for p in nw["panels"]]
            final_shots.append(nw)
    final_shots.extend(kept_shots_out)
    if not skip_motion:
        for w in tail_wrappers:
            final_shots.append(dict(w))

    unique_mods = list(dict.fromkeys(p["after_badge"] for p in transform_pairs if not skip_motion))
    data_trace = {
        "schema": "relay.step-trace/1",
        "source_label": source_label,
        "storage_kind": storage_kind,
        "storage_path": storage_path,
        "db_path": str(db_path) if db_path.is_file() else "",
        "db_news_count": db_news_count,
        "sources_file": sources_file_path,
        "vault_id": "evidence-datastore",
        "preset_name": preset_name,
        "items": trace_items,
        "stages": [
            {
                "node_id": "query_db",
                "label": "捞取新闻",
                "kind": "records",
                "in_count": len(candidate_items),
                "out_count": len(candidate_items),
                "badge": f"{len(candidate_items)} 条",
                "summary": f"从 {source_label} 读入 {len(candidate_items)} 条真实一手新闻原料",
                "records": [
                    {
                        "item_id": it["id"],
                        "index": it["index"],
                        "status": "kept" if it["id"] in pair_by_id else "dropped",
                        "title": it["title"],
                        "source": it["source"],
                        "tag": it["tag"],
                        "metric": it["metric"],
                        "summary": it["before_text"],
                        "url": it["url"],
                    }
                    for it in candidate_items
                ],
            },
            {
                "node_id": "filter_rules",
                "label": "筛选去重",
                "kind": "filter",
                "in_count": len(candidate_items),
                "out_count": len(kept_items),
                "dropped_count": len(dropped_items),
                "badge": f"留 {len(kept_items)} / 弃 {len(dropped_items)}",
                "summary": f"按「{preset_name}」上限 {count} 条保留 {len(kept_items)} 条、筛除 {len(dropped_items)} 条",
                "kept": [
                    {
                        "item_id": it["id"],
                        "index": i,
                        "raw_rank": it["index"],
                        "title": it["title"],
                        "source": it["source"],
                        "tag": it["tag"],
                        "metric": it["metric"],
                    }
                    for i, it in enumerate(kept_items, 1)
                ],
                "dropped": dropped_items,
            },
            {
                "node_id": "deep_context",
                "label": "深度背景",
                "kind": "note",
                "skipped": skip_deep,
                "in_count": len(kept_items),
                "out_count": len(kept_items),
                "badge": "已跳过" if skip_deep else f"{len(kept_items)} 条增强",
                "summary": "当前预设为极速模式，已跳过深度论文/争议背景补充以加快出稿。" if skip_deep else f"已为 {len(kept_items)} 条入选事件补充一线社区原话与技术细节。",
            },
            {
                "node_id": "rewrite_voiceover",
                "label": "改写口播",
                "kind": "pairs",
                "in_count": len(kept_items),
                "out_count": len(transform_pairs),
                "badge": f"{len(transform_pairs)} 条",
                "summary": f"逐条完成「原始信源 → 口播剧本」改写" + (f"（口径：{guidance[:28]}…）" if guidance else ""),
                "pairs": transform_pairs,
            },
            {
                "node_id": "route_motion",
                "label": "分配镜头",
                "kind": "routing",
                "skipped": skip_motion,
                "in_count": len(transform_pairs),
                "out_count": 0 if skip_motion else len(transform_pairs),
                "badge": "已跳过" if skip_motion else f"{len(unique_mods)} 种镜头",
                "summary": "当前预设为纯文字内参模式，已跳过动效镜头分配。" if skip_motion else f"已为 {len(transform_pairs)} 条口播分配 {len(unique_mods)} 种不重样动效模块。",
                "assignments": [
                    {
                        "item_id": p["item_id"],
                        "index": p["index"],
                        "title": p["after_title"],
                        "target": p["after_badge"],
                        "caption": p["after_caption"],
                    }
                    for p in transform_pairs
                ],
            },
        ],
    }

    return {
        "title": f"{raw.get('date_label') or datetime.now().strftime('%Y-%m-%d')} AI 晨报（{preset_name} · {len(kept_items)} 条）",
        "brand_name": raw.get("brand_name") or "AI 晨报",
        "brand_en": raw.get("brand_en") or "MORNING TECH BRIEF",
        "date_label": raw.get("date_label") or datetime.now().strftime("%Y-%m-%d"),
        "script_model": script_model,
        "story_count": len(kept_items),
        "total_candidates": len(candidate_items),
        "dropped_samples": dropped_items,
        "script_file_input": script_file,
        "preset_applied": {
            "preset_id": preset_id,
            "preset_name": preset_name,
            "mode": strategy_mode,
            "disabled_substeps": disabled_substeps,
            "guidance": guidance,
        },
        "data_trace": data_trace,
        "shots": final_shots,
        "image_files": image_files,
        "sources_used": kept_sources_out,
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
    strategy = _load_step_strategy("render_voice")
    sparams = strategy.get("params") if isinstance(strategy.get("params"), dict) else {}
    tts_rate = str(sparams.get("rate") or "+13%")
    pause_between = float(sparams["gap_ms"]) / 1000.0 if isinstance(sparams.get("gap_ms"), (int, float)) else PAUSE_BETWEEN_SHOTS
    ffmpeg = _ffmpeg_bin()
    shots: list[dict[str, Any]] = deck.get("shots") or []

    speeches = [(s.get("speech") or s.get("headline") or "").strip() for s in shots]
    tts_tasks = [(txt, audio_dir / f"clip_{idx:03d}.mp3") for idx, txt in enumerate(speeches)]
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
        pool.submit(_synth_batch_edge_tts, tts_tasks, voice_id, tts_rate).result()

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

            pad = TAIL_PAD_SEC if idx == len(shots) - 1 else pause_between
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
