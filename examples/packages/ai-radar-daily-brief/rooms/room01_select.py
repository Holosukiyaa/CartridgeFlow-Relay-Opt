"""Room 01 · 从共享 radar.db 证据素材仓提料排片（支持自动防重排片、试片免记账预览、置顶特辑三种模式）。"""

from __future__ import annotations

import os
import re
import sqlite3
from datetime import datetime
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

ROOT_DIR = Path(__file__).resolve().parent.parent

STOP_WORDS = {
    "the", "and", "for", "with", "from", "that", "this", "into", "over", "after",
    "new", "how", "why", "what", "says", "report", "launch", "launches", "update",
}


def resolve_radar_db_path() -> Path:
    for env_key in ("CF_RADAR_DB", "CF_NEWS_DB"):
        val = (os.environ.get(env_key) or "").strip()
        if val and Path(val).is_file():
            return Path(val)
    local_app = Path(os.environ.get("LOCALAPPDATA") or "C:/Users/Holo/AppData/Local")
    candidates = [
        ROOT_DIR.parent / "ai-radar-pulse" / "data" / "radar.db",
        local_app / "Temp" / "cf-relay-opt-live" / "author-desk" / "cards" / "ai-radar-pulse" / "data" / "radar.db",
        ROOT_DIR / "data" / "radar.db",
    ]
    for cand in candidates:
        if cand.is_file():
            return cand
    return candidates[0]


def ensure_ledger_schema(con: sqlite3.Connection) -> None:
    cols = {r[1] for r in con.execute("PRAGMA table_info(news_items)").fetchall()}
    for col_name, col_def in [
        ("used_in_video", "TEXT DEFAULT ''"),
        ("broadcasted_at", "INTEGER DEFAULT 0"),
        ("broadcast_episode_id", "TEXT DEFAULT ''"),
        ("editorial_flag", "TEXT DEFAULT 'normal'"),
        ("title", "TEXT DEFAULT ''"),
        ("zh_title", "TEXT DEFAULT ''"),
        ("source", "TEXT DEFAULT ''"),
        ("url", "TEXT DEFAULT ''"),
        ("score", "REAL DEFAULT 0.0"),
        ("content", "TEXT DEFAULT ''"),
    ]:
        if col_name not in cols:
            con.execute(f"ALTER TABLE news_items ADD COLUMN {col_name} {col_def}")
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS broadcast_episodes (
            episode_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            aired_at INTEGER NOT NULL,
            story_count INTEGER DEFAULT 0,
            story_ids_json TEXT DEFAULT '[]',
            video_path TEXT DEFAULT '',
            cover_path TEXT DEFAULT ''
        )
        """
    )
    con.commit()


def _tier_rank(tier_str: str) -> int:
    s = (tier_str or "").upper()
    if "L3" in s:
        return 3
    if "L2" in s:
        return 2
    if "L1" in s:
        return 1
    return 0


def _resolve_evidence_file(raw_path: str, db_path: Path) -> str:
    s = (raw_path or "").strip()
    if not s:
        return ""
    p = Path(s)
    if p.is_file():
        return str(p)
    radar_out = db_path.parent.parent / "out" / p.name
    if radar_out.is_file():
        return str(radar_out)
    return ""


def _topic_tokens(zh_title: str, raw_title: str) -> set[str]:
    toks: set[str] = set()
    for w in re.findall(r"[a-zA-Z][a-zA-Z0-9._-]{2,20}", (raw_title or "").lower()):
        w_clean = w.strip("._-")
        if len(w_clean) >= 3 and w_clean not in STOP_WORDS:
            toks.add(w_clean)
    zh_clean = re.sub(r"[^\u4e00-\u9fff]+", "", zh_title or "")
    for i in range(0, max(0, len(zh_clean) - 1)):
        toks.add(zh_clean[i : i + 2])
    return toks


def _is_same_event(a_toks: set[str], b_toks: set[str]) -> bool:
    if not a_toks or not b_toks:
        return False
    inter = len(a_toks & b_toks)
    smaller = min(len(a_toks), len(b_toks))
    return smaller > 0 and (inter / float(smaller)) >= 0.52


def select_radar_stories(story_count: str = "6", pick_mode: str = "unbroadcast_top") -> dict[str, Any]:
    """从共享 radar.db 按关注度梯队、校准分与防重账本挑出本期晨报新闻包。"""
    target_n = max(2, min(12, int(story_count) if str(story_count).strip().isdigit() else 6))
    mode = (pick_mode or "unbroadcast_top").strip()
    if mode not in {"unbroadcast_top", "preview_top_no_mark", "pinned_first"}:
        mode = "unbroadcast_top"

    db_path = resolve_radar_db_path()
    if not db_path.is_file():
        raise FileNotFoundError(f"未找到上游雷达证据库 radar.db：{db_path}，请先运行一次 AI 前沿 24h 证据雷达。")

    con = sqlite3.connect(str(db_path), timeout=10)
    con.row_factory = sqlite3.Row
    try:
        ensure_ledger_schema(con)
        all_rows = [
            dict(r)
            for r in con.execute(
                "SELECT * FROM news_items WHERE COALESCE(editorial_flag, 'normal') != 'ignored'"
            ).fetchall()
        ]
        ep_cnt = int(con.execute("SELECT COUNT(*) FROM broadcast_episodes").fetchone()[0])
    finally:
        con.close()

    episode_no = ep_cnt + 1
    today_str = datetime.now().strftime("%Y-%m-%d")
    now_ts = int(datetime.now().timestamp())
    unbroadcast_total = sum(1 for r in all_rows if not str(r.get("used_in_video") or "").strip())
    aired_total = len(all_rows) - unbroadcast_total

    def _live_age_hours(r: dict[str, Any]) -> float:
        pub = int(r.get("published_at") or 0)
        if pub > 1_000_000_000 and now_ts >= pub:
            return round((now_ts - pub) / 3600.0, 1)
        return float(r.get("age_hours") or 12.0)

    def sort_key(r: dict[str, Any]) -> tuple[Any, ...]:
        aired = 1 if str(r.get("used_in_video") or "").strip() else 0
        live_age = _live_age_hours(r)
        fresh_today = 1 if live_age <= 24.5 else 0
        is_pin = 1 if str(r.get("editorial_flag") or "") == "pinned" else 0
        tier = _tier_rank(str(r.get("attention_tier") or ""))
        val = float(r.get("value_score") or 0.0)
        has_shot = 1 if _resolve_evidence_file(str(r.get("origin_screenshot_path") or ""), db_path) else 0
        if mode == "pinned_first":
            return (fresh_today, is_pin, 1 - aired, tier, round(val, 2), has_shot, -live_age, -int(r["id"]))
        if mode == "preview_top_no_mark":
            return (fresh_today, tier, round(val, 2), is_pin, has_shot, -live_age, -int(r["id"]))
        return (1 - aired, fresh_today, tier, round(val, 2), is_pin, has_shot, -live_age, -int(r["id"]))

    ranked = sorted(all_rows, key=sort_key, reverse=True)

    selected: list[dict[str, Any]] = []
    selected_toks: list[set[str]] = []
    skipped_samples: list[dict[str, Any]] = []
    reused_fallback = False

    for r in ranked:
        aired_tag = str(r.get("used_in_video") or "").strip()
        zh_h = str(r.get("zh_headline") or r.get("zh_title") or r.get("raw_title") or "").strip()
        raw_t = str(r.get("raw_title") or zh_h).strip()

        if mode == "unbroadcast_top" and aired_tag:
            if len(skipped_samples) < 8:
                skipped_samples.append({
                    "id": int(r["id"]),
                    "headline": zh_h,
                    "reason": f"防重跳过：已在「{aired_tag}」播报过",
                })
            continue

        toks = _topic_tokens(zh_h, raw_t)
        if any(_is_same_event(toks, prev_t) for prev_t in selected_toks):
            if len(skipped_samples) < 8:
                skipped_samples.append({
                    "id": int(r["id"]),
                    "headline": zh_h,
                    "reason": "事件合并：与本期已入选头条属同一事件，避免重复播报",
                })
            continue

        if len(selected) >= target_n:
            if len(skipped_samples) < 8:
                skipped_samples.append({
                    "id": int(r["id"]),
                    "headline": zh_h,
                    "reason": f"排片截断：本期设定 {target_n} 条，留作下期候选（校准分 {float(r.get('value_score') or 0):.1f}）",
                })
            continue

        selected.append(r)
        selected_toks.append(toks)

    # 若库内未播新料不足（例如全部播完后仍手动触发），补齐最新高分条目并在摘要里透明提示
    if not selected and ranked:
        reused_fallback = True
        for r in ranked[:target_n]:
            selected.append(r)

    stories_out: list[dict[str, Any]] = []
    lineup_cards: list[str] = []
    img_ready_cnt = 0
    quote_ready_cnt = 0
    l3_cnt = 0

    for idx, r in enumerate(selected, 1):
        zh_h = str(r.get("zh_headline") or r.get("zh_title") or r.get("raw_title") or "").strip()
        raw_t = str(r.get("raw_title") or zh_h).strip()
        p_url = str(r.get("primary_source_url") or r.get("discovery_url") or "").strip()
        d_url = str(r.get("discovery_url") or p_url).strip()
        host = urlparse(p_url).netloc.replace("www.", "") or "一手信源"
        src_short = str(r.get("discovery_source_name") or r.get("source") or host).strip()
        origin_desc = str(r.get("primary_source_name") or src_short).strip()
        tier_full = str(r.get("attention_tier") or "L2 行业焦点").strip()
        tier_code = "L3" if "L3" in tier_full else ("L2" if "L2" in tier_full else "L1")
        if tier_code == "L3":
            l3_cnt += 1
        val_sc = round(float(r.get("value_score") or 7.8), 1)
        age_h = round(float(r.get("age_hours") or 6.0), 1)

        shot_file = _resolve_evidence_file(str(r.get("origin_screenshot_path") or ""), db_path)
        sec_file = _resolve_evidence_file(str(r.get("secondary_evidence_path") or ""), db_path)
        dossier_file = _resolve_evidence_file(str(r.get("card_image_path") or ""), db_path)
        if shot_file:
            img_ready_cnt += 1

        person = str(r.get("key_person") or "").strip()
        role = str(r.get("key_person_role") or "").strip()
        q_zh = str(r.get("quote_zh") or "").strip()
        q_orig = str(r.get("quote_original") or "").strip()
        if q_zh or q_orig:
            quote_ready_cnt += 1

        takeaways = [
            s.strip()
            for s in re.split(r"[；;\n]+", str(r.get("key_takeaway") or ""))
            if s.strip()
        ][:3]
        if not takeaways:
            takeaways = [zh_h]

        story_obj = {
            "seq": idx,
            "db_id": int(r["id"]),
            "zh_headline": zh_h,
            "raw_title": raw_t,
            "category": str(r.get("category") or "AI 前沿").strip(),
            "attention_tier": tier_full,
            "tier_code": tier_code,
            "value_score": val_sc,
            "verdict": str(r.get("verdict") or "一手好料").strip(),
            "age_hours": age_h,
            "source_short": src_short,
            "source_host": host,
            "origin_summary": origin_desc,
            "primary_source_url": p_url,
            "discovery_url": d_url,
            "key_person": person,
            "key_person_role": role,
            "quote_zh": q_zh,
            "quote_original": q_orig,
            "facts": takeaways,
            "why_it_matters": str(r.get("why_it_matters") or "").strip(),
            "origin_screenshot_path": shot_file,
            "secondary_evidence_path": sec_file,
            "dossier_card_path": dossier_file,
            "editorial_flag": str(r.get("editorial_flag") or "normal"),
            "previously_aired": str(r.get("used_in_video") or ""),
        }
        stories_out.append(story_obj)

        quote_tag = f"{person}：“{(q_zh or q_orig)[:38]}…”" if (q_zh or q_orig) else "核查事实齐备"
        img_tag = f"净版实拍图({Path(shot_file).name})" if shot_file else "英文原话档案面"
        lineup_cards.append(
            f"#{idx:02d} [{tier_code} · ★{val_sc} · {age_h}h前] {zh_h} ｜ 来源：{src_short} ｜ {quote_tag} ｜ {img_tag}"
        )

    mode_cn = {
        "unbroadcast_top": "正式防重排片（成片后自动标记已播）",
        "preview_top_no_mark": "试片预览排片（不占用已播名额）",
        "pinned_first": "置顶优先特辑排片",
    }[mode]
    fallback_note = "（注：待播池已播完，本次回退选用最高分条目）" if reused_fallback else ""

    return {
        "selection_summary": (
            f"第 {episode_no:02d} 期排片完成：从 radar.db（共 {len(all_rows)} 条，待播 {unbroadcast_total} 条，已播 {aired_total} 条）"
            f"挑出 {len(stories_out)} 条（{l3_cnt} 条 L3 顶流 · {img_ready_cnt} 张净版网页实拍图 · {quote_ready_cnt} 条人物原话）{fallback_note}"
        ),
        "pick_mode_label": mode_cn,
        "selected_lineup": lineup_cards,
        "date_label": today_str,
        "episode_no": episode_no,
        "episode_tag": f"{today_str} 第{episode_no:02d}期",
        "pick_mode": mode,
        "commit_ledger": (mode != "preview_top_no_mark") and not reused_fallback,
        "db_path": str(db_path),
        "pool_stats": {
            "total_in_db": len(all_rows),
            "unbroadcast_available": unbroadcast_total,
            "already_aired": aired_total,
            "selected_count": len(stories_out),
            "l3_count": l3_cnt,
            "with_clean_screenshot": img_ready_cnt,
            "with_verbatim_quote": quote_ready_cnt,
        },
        "stories": stories_out,
        "skipped_samples": skipped_samples,
    }
