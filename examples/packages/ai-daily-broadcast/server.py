"""AI Daily Broadcast Video Cartridge MCP Server (relay.package/1).

4-stage observable self-media production pipeline:
1. select_vault_stories     - Read pinned / top unused verified evidence dossiers from news.db & filter noisy WAF shots.
2. compose_editorial_script - Load curated editorial script OR draft a serious-yet-lively broadcast storyboard via LLM.
3. synthesize_voice_and_sync- Cross-platform edge-tts neural voiceover + SentenceBoundary subtitles + studio mix.
4. render_broadcast_video   - 1080p 30FPS motion graphics with persistent segmented chapter index bar + real screenshots.
"""

from __future__ import annotations

import datetime as dt
import json
import os
import re
import shutil
import sqlite3
import tempfile
import time
import uuid
from pathlib import Path
from typing import Any, TypedDict

import numpy as np
import requests
from mcp.server.fastmcp import FastMCP
from PIL import Image

from motion_engine import _fmt_tc, render_broadcast_mp4
from tts_engine import synthesize_broadcast_audio

ROOT_DIR = Path(__file__).parent
mcp = FastMCP("AI Daily Broadcast Studio", log_level="ERROR")


def _opt_env(name: str, default: str = "") -> str:
    val = os.environ.get(name, "").strip()
    if val.lower() in ("", "none", "off", "false", "null", "-"):
        return default
    return val


def _resolve_paths() -> tuple[Path, Path, Path, str]:
    db_path = Path(_opt_env("CF_NEWS_DB") or _opt_env("CF_NEWS_DB_PATH") or str(Path(tempfile.gettempdir()) / "cf-relay-news.db"))
    ev_dir = Path(_opt_env("CF_EVIDENCE_DIR") or str(db_path.parent / "evidence"))
    out_dir = Path(_opt_env("CF_MEDIA_DIR") or _opt_env("CF_OUTPUT_DIR") or str(db_path.parent / "media"))
    ffmpeg_bin = _opt_env("CF_FFMPEG_BIN", "ffmpeg")
    return db_path, ev_dir, out_dir, ffmpeg_bin


def _is_clean_evidence_image(img_path: Path) -> bool:
    """Verify image exists, has crisp resolution, and is not a blank white WAF 567/403 block screen."""
    if not img_path.is_file():
        return False
    try:
        with Image.open(img_path) as im:
            w, h = im.size
            if w < 360 or h < 200:
                return False
            thumb = im.convert("RGB").resize((120, 72), Image.Resampling.BILINEAR)
            arr = np.asarray(thumb, dtype=np.float32)
            # Detect sterile white block screens (like EdgeOne 567 / Cloudflare empty challenge page)
            white_ratio = float(np.mean((arr[:, :, 0] > 244) & (arr[:, :, 1] > 244) & (arr[:, :, 2] > 244)))
            if white_ratio > 0.84 and img_path.name == "page_shot.png":
                return False
            if float(np.std(arr)) < 9.0:
                return False
        return True
    except Exception:
        return False


def _resolve_override_script(raw_override: str, db_path: Path, out_dir: Path) -> Path | None:
    s = (raw_override or "").strip()
    if not s or s.lower() in ("auto", "none", "off", "-"):
        return None
    cand = Path(s)
    if cand.is_file():
        return cand
    for base in (db_path.parent, out_dir, out_dir.parent, ROOT_DIR):
        p = base / s
        if p.is_file():
            return p
    raise RuntimeError(f"未找到指定的精修稿文件：{s}")


class VaultBundleOutput(TypedDict):
    mode: str
    db_path: str
    evidence_dir: str
    selected_count: int
    pinned_count: int
    override_path: str
    stories: list[dict[str, Any]]


class ScriptBundleOutput(TypedDict):
    source_mode: str
    model: str
    date_label: str
    show_name: str
    episode_title: str
    opening_subtitle: str
    opening_index_label: str
    opening_hook: str
    outro_index_label: str
    outro_cta: str
    run_params: dict[str, str]
    items: list[dict[str, Any]]


class AudioPlanOutput(TypedDict):
    work_dir: str
    plan_path: str
    master_wav: str
    voice_engine: str
    fps: int
    total_frames: int
    duration_sec: float
    chapters: list[dict[str, Any]]


class BroadcastOutput(TypedDict):
    episode_title: str
    template_id: str
    template_name: str
    aspect: str
    video_spec: str
    duration_sec: float
    voice_engine: str
    chapter_count: int
    evidence_image_count: int
    video_path: str
    cover_path: str
    script_path: str
    chapters_summary: str
    marked_used_count: int


# ==================== Step 1: Select Verified Stories from news.db ====================


@mcp.tool()
def select_vault_stories(story_count: str, script_override: str) -> VaultBundleOutput:
    """Select pinned or top unused deep evidence dossiers from news.db and filter bad screenshots."""
    db_path, ev_dir, out_dir, _ = _resolve_paths()
    override_file = _resolve_override_script(script_override, db_path, out_dir)
    if override_file is not None:
        return {
            "mode": "curated_override",
            "db_path": str(db_path),
            "evidence_dir": str(ev_dir),
            "selected_count": 0,
            "pinned_count": 0,
            "override_path": str(override_file),
            "stories": [],
        }

    limit = max(3, min(16, int(story_count or "12")))
    if not db_path.is_file():
        raise RuntimeError(f"专属新闻库不存在：{db_path}，请先运行 news-harvester 采集素材")

    conn = sqlite3.connect(str(db_path), timeout=15.0)
    conn.row_factory = sqlite3.Row
    try:
        rows = conn.execute(
            """SELECT c.cluster_id, c.headline, c.zh_headline, c.summary, c.key_takeaway,
                      c.primary_source_url, c.primary_source_type, c.primary_source_name,
                      c.mention_count, c.heat_score, c.editorial_flag, c.used_in_video
               FROM story_clusters c
               WHERE c.editorial_flag != 'ignored'
               ORDER BY CASE c.editorial_flag WHEN 'pinned' THEN 0 ELSE 1 END,
                        CASE WHEN (c.used_in_video IS NULL OR c.used_in_video = '') THEN 0 ELSE 1 END,
                        CASE WHEN c.evidence_status IN ('done', 'partial_gated') THEN 0 ELSE 1 END,
                        c.heat_score DESC,
                        c.last_seen_at DESC
               LIMIT ?""",
            (limit * 3,),
        ).fetchall()

        stories: list[dict[str, Any]] = []
        pinned_count = 0
        for r in rows:
            cid = r["cluster_id"]
            quotes = [
                dict(q)
                for q in conn.execute(
                    "SELECT speaker, role_or_channel, quote_text, zh_translation, permalink, score FROM evidence_quotes WHERE cluster_id=? ORDER BY score DESC, id ASC LIMIT 4",
                    (cid,),
                ).fetchall()
            ]
            assets_raw = conn.execute(
                "SELECT asset_type, local_rel_path, width, height, caption, source_url FROM evidence_assets WHERE cluster_id=? ORDER BY CASE asset_type WHEN 'figure' THEN 0 WHEN 'screenshot' THEN 1 ELSE 2 END, id ASC",
                (cid,),
            ).fetchall()
            clean_images: list[str] = []
            clean_captions: list[str] = []
            for a in assets_raw:
                rel = str(a["local_rel_path"] or "")
                if rel and _is_clean_evidence_image(ev_dir / rel):
                    clean_images.append(rel)
                    clean_captions.append(str(a["caption"] or r["primary_source_name"] or ""))
            # Prefer stories that have at least one clean image or real quote
            if not clean_images and not quotes and len(rows) > limit:
                continue
            if r["editorial_flag"] == "pinned":
                pinned_count += 1
            stories.append(
                {
                    "cluster_id": cid,
                    "headline": r["zh_headline"] or r["headline"],
                    "orig_headline": r["headline"],
                    "summary": r["key_takeaway"] or r["summary"] or "",
                    "source_name": r["primary_source_name"] or "AI 前沿资讯",
                    "source_url": r["primary_source_url"] or "",
                    "source_type": r["primary_source_type"] or "article",
                    "mention_count": int(r["mention_count"] or 1),
                    "heat_score": round(float(r["heat_score"] or 0.0), 1),
                    "editorial_flag": r["editorial_flag"] or "normal",
                    "quotes": quotes,
                    "evidence_images": clean_images[:3],
                    "evidence_captions": clean_captions[:3],
                }
            )
            if len(stories) >= limit:
                break
    finally:
        conn.close()

    if not stories:
        raise RuntimeError("news.db 中暂无可用的已采集新闻簇，请先执行采集卡带")

    return {
        "mode": "news_vault",
        "db_path": str(db_path),
        "evidence_dir": str(ev_dir),
        "selected_count": len(stories),
        "pinned_count": pinned_count,
        "override_path": "",
        "stories": stories,
    }


# ==================== Step 2: Compose Serious-Yet-Lively Editorial Script ====================


def _extract_json_block(text: str) -> dict[str, Any]:
    s = (text or "").strip()
    m = re.search(r"```(?:json)?\s*(\{.*?\})\s*```", s, flags=re.S)
    if m:
        s = m.group(1)
    else:
        i, j = s.find("{"), s.rfind("}")
        if i != -1 and j > i:
            s = s[i : j + 1]
    return json.loads(s)


def _normalize_script(
    raw: dict[str, Any],
    source_mode: str,
    model_name: str,
    ev_dir: Path,
    run_params: dict[str, str] | None = None,
) -> ScriptBundleOutput:
    today = dt.datetime.now().strftime("%Y.%m.%d")
    raw_items = raw.get("items") or []
    if not raw_items:
        raise RuntimeError("广播分镜稿中 items 为空")

    norm_items: list[dict[str, Any]] = []
    for idx, it in enumerate(raw_items, 1):
        q = it.get("quote") or {}
        cq = it.get("counter_quote") or {}
        imgs: list[str] = []
        caps: list[str] = []
        raw_caps = it.get("evidence_captions") or []
        for ii, rel in enumerate(it.get("evidence_images") or []):
            p = Path(rel)
            full_p = p if p.is_absolute() else (ev_dir / rel)
            if _is_clean_evidence_image(full_p):
                imgs.append(str(rel))
                caps.append(str(raw_caps[ii]) if ii < len(raw_caps) else str(it.get("source_name") or ""))
        bullets = [str(b).strip()[:96] for b in (it.get("fact_bullets") or []) if str(b).strip()][:3]
        if not bullets:
            bullets = [str(it.get("narration_fact") or "")[:72]]
        norm_items.append(
            {
                "index": idx,
                "cluster_id": str(it.get("cluster_id") or ""),
                "chapter_group": str(it.get("chapter_group") or "")[:10],
                "index_label": str(it.get("index_label") or f"{idx:02d} {str(it.get('tag') or '焦点')[:4]}")[:10],
                "tag": str(it.get("tag") or "前沿观察")[:8],
                "headline": str(it.get("headline") or f"焦点 {idx}")[:44],
                "source_name": str(it.get("source_name") or "一手来源")[:32],
                "source_url": str(it.get("source_url") or "")[:200],
                "metric_badge": str(it.get("metric_badge") or "")[:54],
                "fact_bullets": bullets,
                "quote": {
                    "speaker": str(q.get("speaker") or "核心来源")[:32],
                    "role": str(q.get("role") or "一手原话")[:42],
                    "zh": str(q.get("zh") or "")[:140],
                    "original": str(q.get("original") or "")[:180],
                },
                "counter_quote": {
                    "speaker": str(cq.get("speaker") or "")[:32],
                    "role": str(cq.get("role") or "")[:38],
                    "zh": str(cq.get("zh") or "")[:120],
                },
                "verdict": str(it.get("verdict") or "")[:84],
                "evidence_images": imgs,
                "evidence_captions": caps,
                "narration_fact": str(it.get("narration_fact") or "")[:360],
                "narration_take": str(it.get("narration_take") or "")[:360],
            }
        )

    return {
        "source_mode": source_mode,
        "model": model_name,
        "date_label": str(raw.get("date_label") or f"{today} · AI 前沿观察")[:36],
        "show_name": str(raw.get("show_name") or "前沿科技观察 · AI DAILY")[:32],
        "episode_title": str(raw.get("episode_title") or "今日 AI 前沿硬核观察")[:40],
        "opening_subtitle": str(raw.get("opening_subtitle") or "一手出处 · 人物原话全核验")[:36],
        "opening_index_label": str(raw.get("opening_index_label") or "开场")[:8],
        "opening_hook": str(raw.get("opening_hook") or "各位好，欢迎来到前沿科技观察，我们直接看今天最值得留意的硬核进展。")[:280],
        "outro_index_label": str(raw.get("outro_index_label") or "结语")[:8],
        "outro_cta": str(raw.get("outro_cta") or "本期所有一手链接都已整理完毕，哪一条最让你有体感？评论区聊聊，我们下期见。")[:280],
        "run_params": dict(run_params or {}),
        "items": norm_items,
    }


def _fallback_script_from_vault(stories: list[dict[str, Any]]) -> dict[str, Any]:
    today = dt.datetime.now().strftime("%Y.%m.%d")
    items = []
    for idx, st in enumerate(stories, 1):
        quotes = st.get("quotes") or []
        q0 = quotes[0] if quotes else {}
        q1 = quotes[1] if len(quotes) > 1 else {}
        sp0 = str(q0.get("speaker") or st.get("source_name") or "一手来源")
        qt0 = str(q0.get("zh_translation") or q0.get("quote_text") or st.get("summary") or "")[:120]
        sp1 = str(q1.get("speaker") or "")
        qt1 = str(q1.get("zh_translation") or q1.get("quote_text") or "")[:100]
        short_lbl = f"0{idx} {str(st.get('source_name') or '焦点').split()[0][:5]}"
        items.append(
            {
                "index": idx,
                "cluster_id": st.get("cluster_id", ""),
                "index_label": short_lbl,
                "tag": "开源前沿" if st.get("source_type") == "github_repo" else "行业焦点",
                "headline": st.get("headline", "")[:40],
                "source_name": st.get("source_name", "AI 资讯"),
                "source_url": st.get("source_url", ""),
                "metric_badge": f"热度 {st.get('heat_score', 80)} · {st.get('mention_count', 1)} 源印证",
                "fact_bullets": [
                    (st.get("summary") or st.get("headline") or "")[:78],
                    f"一手出处可查：{st.get('source_name', '')}，当前社区综合热度 {st.get('heat_score', 80)}。",
                ],
                "quote": {
                    "speaker": sp0,
                    "role": str(q0.get("role_or_channel") or "一手引证"),
                    "zh": qt0,
                    "original": str(q0.get("quote_text") or "")[:150],
                },
                "counter_quote": {"speaker": sp1, "role": str(q1.get("role_or_channel") or ""), "zh": qt1} if sp1 else {},
                "verdict": f"从 {st.get('source_name', '一线')} 的真实讨论看，这项进展已经进入工程落地检验期。",
                "evidence_images": st.get("evidence_images") or [],
                "evidence_captions": st.get("evidence_captions") or [],
                "narration_fact": f"第 {idx} 条，来看来自 {st.get('source_name', '一线')} 的动态：{st.get('headline', '')}。{st.get('summary', '')}",
                "narration_take": f"当事人 {sp0} 给出了明确表态，社区也在持续检验实际效果。对普通开发者来说，比起口号，更值得盯住接下来一周的实测数据。",
            }
        )
    return {
        "date_label": f"{today} · AI 前沿观察",
        "show_name": "前沿科技观察 · AI DAILY",
        "episode_title": f"今日 AI 前沿 {len(items)} 条硬核实证速览",
        "opening_subtitle": "一手出处 · 人物原话全核验",
        "opening_index_label": "开场",
        "opening_hook": f"各位好，这里是前沿科技观察。今天我们从一手证据库里挑出 {len(items)} 条硬核动态，配齐出处与原话，直接进正题。",
        "outro_index_label": "结语",
        "outro_cta": "以上所有新闻的一手链接与原话都已归档，你最看好哪一条的后续落地？评论区聊聊，我们下期见。",
        "items": items,
    }


@mcp.tool()
def compose_editorial_script(
    editorial_angle: str,
    story_count: str,
    script_override: str,
    vault_bundle: dict[str, Any],
) -> ScriptBundleOutput:
    """Compose a serious-yet-lively broadcast newsroom script from curated override or LLM."""
    db_path, ev_dir, out_dir, _ = _resolve_paths()
    base_params = {
        "editorial_angle": str(editorial_angle or ""),
        "story_count": str(story_count or "4"),
        "script_override": str(script_override or "auto"),
    }
    override_path_str = str(vault_bundle.get("override_path") or "").strip()
    override_file = Path(override_path_str) if override_path_str else _resolve_override_script(script_override, db_path, out_dir)
    if override_file is not None and override_file.is_file():
        data = json.loads(override_file.read_text(encoding="utf-8"))
        return _normalize_script(data, "curated_override", f"editorial-curated ({override_file.name})", ev_dir, base_params)

    stories = vault_bundle.get("stories") or []
    base_url = _opt_env("CF_LLM_BASE_URL").rstrip("/")
    api_key = _opt_env("CF_LLM_API_KEY")
    model = _opt_env("CF_LLM_MODEL", "gpt-4o-mini")
    proxy = _opt_env("CF_HTTP_PROXY")

    if not base_url or not api_key:
        return _normalize_script(_fallback_script_from_vault(stories), "vault_fallback", "deterministic-newsroom", ev_dir, base_params)

    today = dt.datetime.now().strftime("%Y.%m.%d")
    count = max(3, min(16, int(story_count or len(stories) or 12)))

    # Build rich factual dossier brief for LLM
    brief_blocks = []
    story_by_cid = {str(s["cluster_id"]): s for s in stories}
    for i, s in enumerate(stories[:count], 1):
        q_lines = [
            f"    - [{q.get('speaker')}|{q.get('role_or_channel')}]: {str(q.get('quote_text',''))[:180]}"
            for q in (s.get("quotes") or [])[:3]
        ]
        brief_blocks.append(
            f"[{i}] cluster_id={s['cluster_id']} | 来源={s['source_name']} | 热度={s['heat_score']} | URL={s['source_url']}\n"
            f"  标题: {s['orig_headline']}\n"
            f"  摘要: {s['summary']}\n"
            f"  真实原话:\n" + ("\n".join(q_lines) if q_lines else "    (无)")
        )

    sys_prompt = (
        "你是顶级科技新闻自媒体的主编兼撰稿人（兼具财新/澎湃的事实严谨度，与影视飓风/差评/极客公园的灵活口播节奏）。\n"
        "核心铁律：\n"
        "1. 严肃核实：所有数字、版本号、Star 飙升数、人名、原话必须 100% 源自所给一手证据包，绝不编造半个事实。\n"
        "2. 灵活生动：像懂行的专业主播跟聪明观众聊天——有反差感、有行业脉络串联、新闻之间自然承转、观点犀利克制。\n"
        "3. 严禁机械播报与 AI 腔：绝对禁止出现「总而言之、综上所述、值得注意的是、让我们拭目以待、赋能、抓手、划时代、第一条新闻是」。\n"
        "4. 为每条新闻提炼一个 4~7 字的进度条索引短标 index_label（例如「01 本地大模型」「02 Token账单」），方便观众一眼看清播报进度。\n"
        "5. 只输出合法 JSON，不要输出额外解释。"
    )
    user_prompt = (
        f"日期：{today}。编辑部口径：{editorial_angle}。\n"
        f"请基于以下 {len(brief_blocks)} 份一手实证素材，撰写一期 160~190 秒、高密度快节奏（每条 45~75 字极致精炼）的 AI 科技日报分镜脚本：\n\n"
        + "\n\n".join(brief_blocks)
        + "\n\n严格返回如下 JSON 结构：\n"
        "{\n"
        '  "episode_title": "16~26字有新闻张力的主标题",\n'
        '  "opening_subtitle": "10~18字副标题",\n'
        '  "opening_hook": "35~55字干脆利落开场导语，3秒切入正题",\n'
        '  "items": [\n'
        "    {\n"
        '      "cluster_id": "对应素材的 cluster_id",\n'
        '      "chapter_group": "4大主题章节归属如 01 巨头博弈 / 02 本地算力 / 03 Agent基建 / 04 工程一线",\n'
        '      "index_label": "01 四字短标",\n'
        '      "tag": "4字新闻标签",\n'
        '      "headline": "14~26字中文新闻主标",\n'
        '      "metric_badge": "精炼数据徽章如 HN 986分 · 317评论",\n'
        '      "fact_bullets": ["事实要点1(20~36字)", "事实要点2(20~36字)"],\n'
        '      "quote": {"speaker": "人名", "role": "身份/渠道", "zh": "中文精译原话(24~48字)", "original": "简短英文原句节选"},\n'
        '      "counter_quote": {"speaker": "另一位评论者(有明显分歧时填)", "role": "身份", "zh": "另一视角原话(22~44字)"},\n'
        '      "verdict": "16~30字编辑部一句话判断",\n'
        '      "narration_fact": "45~70字极精简硬核事实口播，零废话",\n'
        '      "narration_take": "仅在有明显多方观点对照的热点上写 35~55 字犀利对比点评；纯快讯留空字符串"\n'
        "    }\n"
        "  ],\n"
        '  "outro_cta": "30~48字干脆收束并抛出讨论问题"\n'
        "}"
    )

    proxies = {"http": proxy, "https": proxy} if proxy else None
    resp = requests.post(
        f"{base_url}/chat/completions",
        headers={"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"},
        json={
            "model": model,
            "messages": [{"role": "system", "content": sys_prompt}, {"role": "user", "content": user_prompt}],
            "temperature": 0.72,
            "max_tokens": 3600,
        },
        proxies=proxies,
        timeout=75,
    )
    if resp.status_code != 200:
        raise RuntimeError(f"大模型编采失败 HTTP {resp.status_code}: {resp.text[:240]}")

    parsed = _extract_json_block(resp.json()["choices"][0]["message"]["content"])
    # Attach verified evidence images & URLs back from vault_bundle
    for idx, it in enumerate(parsed.get("items") or []):
        cid = str(it.get("cluster_id") or "")
        src_story = story_by_cid.get(cid) or (stories[idx] if idx < len(stories) else None)
        if src_story:
            it["cluster_id"] = src_story["cluster_id"]
            it.setdefault("source_name", src_story["source_name"])
            it.setdefault("source_url", src_story["source_url"])
            it["evidence_images"] = src_story.get("evidence_images") or []
            it["evidence_captions"] = src_story.get("evidence_captions") or []
    return _normalize_script(parsed, "llm_newsroom", model, ev_dir, base_params)


# ==================== Step 3: Neural Voiceover + Broadcast Audio Mix ====================


@mcp.tool()
def synthesize_voice_and_sync(
    script_data: dict[str, Any],
    voice_profile: str,
    bgm_mode: str,
) -> AudioPlanOutput:
    """Synthesize cross-platform neural voiceover, capture SentenceBoundary subtitles, and mix studio audio."""
    _, _, out_dir, ffmpeg_bin = _resolve_paths()
    job_id = f"job_{time.strftime('%Y%m%d_%H%M%S')}_{uuid.uuid4().hex[:6]}"
    work_dir = out_dir / ".work" / job_id
    res = synthesize_broadcast_audio(
        script_data=script_data,
        voice_profile=voice_profile or "yunyang-news",
        bgm_mode=bgm_mode or "studio-ambient",
        work_dir=work_dir,
        ffmpeg_bin=ffmpeg_bin,
        fps=24,
        subtitle_max_chars=24,
    )
    # Persist voice_profile into audio_plan.json so provenance metadata captures the exact input parameter
    p_path = Path(res["plan_path"])
    plan_obj = json.loads(p_path.read_text(encoding="utf-8"))
    plan_obj["voice_profile"] = voice_profile or "yunyang-news"
    p_path.write_text(json.dumps(plan_obj, ensure_ascii=False, indent=2), encoding="utf-8")
    return {
        "work_dir": res["work_dir"],
        "plan_path": res["plan_path"],
        "master_wav": res["master_wav"],
        "voice_engine": res["voice_engine"],
        "fps": res["fps"],
        "total_frames": res["total_frames"],
        "duration_sec": res["duration_sec"],
        "chapters": res["chapters"],
    }


# ==================== Step 4: Render 1080p Broadcast Video + Chapter Index ====================


def _write_markdown_and_chapters(
    script_out: Path,
    script_data: dict[str, Any],
    chapters: list[dict[str, Any]],
    tpl: dict[str, Any],
    voice_engine: str,
    video_out: Path,
) -> str:
    chap_lines = [f"{_fmt_tc(float(ch['start_sec']))} {ch['label']}" for ch in chapters]
    chapters_summary = " | ".join(chap_lines)

    md = [
        f"# {script_data['episode_title']}",
        "",
        f"- **期次日期**：{script_data['date_label']}",
        f"- **动效皮肤**：{tpl['display_name']} (`{tpl['id']}`)",
        f"- **编采来源**：{script_data.get('model', 'editorial')}",
        f"- **主播音色**：{voice_engine}",
        f"- **成片文件**：`{video_out.name}`",
        "",
        "## 进度条章节时间轴（可直接粘贴至 B 站 / YouTube 简介）",
        "```text",
        *chap_lines,
        "```",
        "",
        "## 开场导语",
        script_data["opening_hook"],
        "",
    ]
    for it in script_data.get("items") or []:
        q = it.get("quote") or {}
        cq = it.get("counter_quote") or {}
        md.extend(
            [
                f"## {it['index_label']} · {it['headline']}",
                f"- **一手出处**：{it['source_name']} — {it['source_url']}",
                f"- **热度/指标**：{it.get('metric_badge', '')}",
                "",
                "**【一手事实口播】**",
                it["narration_fact"],
                "",
                "**【人物原话引证】**",
                f"> **{q.get('speaker', '')}**（{q.get('role', '')}）：“{q.get('zh', '')}”",
            ]
        )
        if q.get("original"):
            md.append(f"> *Original:* \"{q['original']}\"")
        if cq.get("zh"):
            md.append(f"> **{cq.get('speaker', '')}**（{cq.get('role', '')}）：“{cq['zh']}”")
        md.extend(
            [
                "",
                "**【编辑部点评口播】**",
                it["narration_take"],
                "",
                f"**一句话判断**：{it.get('verdict', '')}",
                "",
            ]
        )
    md.extend(["## 结语与互动", script_data["outro_cta"], ""])
    script_out.write_text("\n".join(md), encoding="utf-8")
    return chapters_summary


def _mark_clusters_used(db_path: Path, cluster_ids: list[str], episode_tag: str) -> int:
    cids = [c for c in cluster_ids if c]
    if not cids or not db_path.is_file():
        return 0
    conn = sqlite3.connect(str(db_path), timeout=15.0)
    try:
        ph = ",".join("?" for _ in cids)
        cur = conn.execute(f"UPDATE story_clusters SET used_in_video=? WHERE cluster_id IN ({ph})", [episode_tag, *cids])
        conn.execute(f"UPDATE news_items SET used_in_video=? WHERE cluster_id IN ({ph})", [episode_tag, *cids])
        conn.commit()
        return cur.rowcount
    finally:
        conn.close()


@mcp.tool()
def render_broadcast_video(
    script_data: dict[str, Any],
    audio_plan: dict[str, Any],
    template: str,
    aspect: str,
    mark_used: str,
) -> BroadcastOutput:
    """Render 1080p 30FPS broadcast MP4 with persistent segmented chapter index & real screenshots."""
    db_path, ev_dir, out_dir, ffmpeg_bin = _resolve_paths()
    out_dir.mkdir(parents=True, exist_ok=True)

    tpl_path = ROOT_DIR / "templates" / f"{template}.json"
    if not tpl_path.is_file():
        tpl_path = ROOT_DIR / "templates" / "broadcast-obsidian.json"
    tpl = json.loads(tpl_path.read_text(encoding="utf-8"))

    plan_path = Path(str(audio_plan["plan_path"]))
    full_plan = json.loads(plan_path.read_text(encoding="utf-8"))

    stamp = time.strftime("%Y%m%d_%H%M%S")
    aspect_tag = "16x9" if aspect != "vertical-9x16" else "9x16"
    video_out = out_dir / f"ai_broadcast_{stamp}_{tpl['id']}_{aspect_tag}.mp4"
    cover_out = out_dir / f"cover_{stamp}_{tpl['id']}_{aspect_tag}.png"
    script_out = out_dir / f"script_{stamp}_{tpl['id']}.md"

    try:
        render_res = render_broadcast_mp4(
            script_data=script_data,
            audio_plan=full_plan,
            tpl=tpl,
            aspect=aspect or "landscape-16x9",
            evidence_root=ev_dir,
            video_out=video_out,
            cover_out=cover_out,
            ffmpeg_bin=ffmpeg_bin,
        )
    finally:
        # Always clean temporary .work directory so media shelf only shows crisp deliverables
        work_dir = Path(str(audio_plan.get("work_dir") or ""))
        if work_dir.is_dir() and work_dir.parent.name == ".work":
            shutil.rmtree(work_dir, ignore_errors=True)

    chapters = full_plan.get("chapters") or []
    chapters_summary = _write_markdown_and_chapters(
        script_out,
        script_data,
        chapters,
        tpl,
        str(full_plan.get("voice_engine") or ""),
        video_out,
    )

    # Write rich Episode Provenance Manifest (.meta.json) for Media Shelf lineage & 1-click re-run!
    run_params = dict(script_data.get("run_params") or {})
    run_params.update(
        {
            "template": str(tpl["id"]),
            "aspect": aspect or "landscape-16x9",
            "voice_profile": str(full_plan.get("voice_profile") or "yunyang-news"),
            "bgm_mode": str(full_plan.get("bgm_mode") or "studio-ambient"),
            "mark_used": str(mark_used or "no"),
        }
    )
    sources_used = []
    for it in script_data.get("items") or []:
        sources_used.append(
            {
                "index": int(it.get("index") or 0),
                "cluster_id": str(it.get("cluster_id") or ""),
                "index_label": str(it.get("index_label") or ""),
                "tag": str(it.get("tag") or ""),
                "headline": str(it.get("headline") or ""),
                "source_name": str(it.get("source_name") or ""),
                "source_url": str(it.get("source_url") or ""),
                "metric_badge": str(it.get("metric_badge") or ""),
                "evidence_images": list(it.get("evidence_images") or []),
            }
        )
    meta_out = out_dir / f"{video_out.stem}.meta.json"
    provenance = {
        "schema": "relay.episode-provenance/1",
        "episode_id": video_out.stem,
        "card_id": "ai-daily-broadcast",
        "created_at": dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        "created_epoch": int(time.time()),
        "episode_title": str(script_data["episode_title"]),
        "date_label": str(script_data.get("date_label") or ""),
        "template_id": str(tpl["id"]),
        "template_name": str(tpl["display_name"]),
        "aspect": aspect or "landscape-16x9",
        "video_spec": str(render_res["video_spec"]),
        "duration_sec": float(render_res["duration_sec"]),
        "voice_engine": str(full_plan.get("voice_engine") or ""),
        "script_model": str(script_data.get("model") or ""),
        "evidence_image_count": int(render_res["evidence_image_count"]),
        "inputs_used": run_params,
        "files": {
            "video": video_out.name,
            "cover": cover_out.name,
            "script": script_out.name,
        },
        "chapters": [
            {
                "label": str(ch.get("label") or ""),
                "start_sec": float(ch.get("start_sec") or 0.0),
                "end_sec": float(ch.get("end_sec") or 0.0),
                "timecode": _fmt_tc(float(ch.get("start_sec") or 0.0)),
            }
            for ch in chapters
        ],
        "sources_used": sources_used,
    }
    meta_out.write_text(json.dumps(provenance, ensure_ascii=False, indent=2), encoding="utf-8")

    marked = 0
    if str(mark_used or "no").strip().lower() == "yes":
        cids = [str(it.get("cluster_id") or "") for it in (script_data.get("items") or [])]
        marked = _mark_clusters_used(db_path, cids, video_out.name)

    return {
        "episode_title": str(script_data["episode_title"]),
        "template_id": str(tpl["id"]),
        "template_name": str(tpl["display_name"]),
        "aspect": aspect or "landscape-16x9",
        "video_spec": str(render_res["video_spec"]),
        "duration_sec": float(render_res["duration_sec"]),
        "voice_engine": str(full_plan.get("voice_engine") or ""),
        "chapter_count": len(chapters),
        "evidence_image_count": int(render_res["evidence_image_count"]),
        "video_path": str(video_out),
        "cover_path": str(cover_out),
        "script_path": str(script_out),
        "chapters_summary": chapters_summary,
        "marked_used_count": marked,
    }


if __name__ == "__main__":
    mcp.run(transport="stdio")
