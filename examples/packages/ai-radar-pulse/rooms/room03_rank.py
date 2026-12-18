"""Room 03 · 第二道机制：Gemini Decision 2 大众关注度与新闻价值总榜排序台。

职责：
1. 读取下挂仓库 `config/ranking/ranking_ladder.json` 的双维度评价量表与权重梯度。
2. 对所有冲过「24h + 红线门」的合格新闻，用 `Gemini Decision 2`（`type: "score"` 连续期望值，0 输出 Token）并行评估：
   - `public_prominence`（大众认知度与主体分量 0~3：OpenAI / Google / Anthropic / DeepSeek / NVIDIA / 名人顶流优先！）
   - `news_substance`（新闻冲击力与硬核含金量 0~3）
3. 排出全网当前未播报新闻的「待播优先级总榜 Top 10」，并严格按顺序取出 **榜首第 1 名** 送往下游溯源与实拍取证！
"""

from __future__ import annotations

import concurrent.futures
import json
import re
import time
from pathlib import Path
from typing import Any

from rooms.decision_client import call_gemini_decision, load_decision_cache, save_decision_cache
from rooms.room02_redline import mark_candidate_seen

ROOT_DIR = Path(__file__).resolve().parent.parent
RANKING_PATH = ROOT_DIR / "config" / "ranking" / "ranking_ladder.json"
SURVIVORS_PATH = ROOT_DIR / "data" / "redline_survivors.json"

TIER_LABELS = {
    3: "L3 国民顶流巨头/重磅",
    2: "L2 行业知名标杆",
    1: "L1 垂直技术圈关注",
    0: "L0 小众探索",
}


def _batch_rank_scores(
    items: list[dict[str, Any]],
    prom_q: dict[str, Any],
    sub_q: dict[str, Any],
    household_entities: list[str],
    cache: dict[str, dict[str, Any]],
) -> tuple[dict[str, tuple[float, float]], str, int]:
    """用 Gemini Decision 2 批量给未缓存条目打 (public_prominence, news_substance) 0.0~3.0 双量表校准分。"""
    to_eval = [
        it
        for it in items
        if "prominence_score" not in (cache.get(it["canon_url"]) or {})
        or "substance_score" not in (cache.get(it["canon_url"]) or {})
    ]
    scored_map: dict[str, tuple[float, float]] = {
        it["canon_url"]: (
            float(cache[it["canon_url"]]["prominence_score"]),
            float(cache[it["canon_url"]]["substance_score"]),
        )
        for it in items
        if "prominence_score" in (cache.get(it["canon_url"]) or {})
        and "substance_score" in (cache.get(it["canon_url"]) or {})
    }
    if not to_eval:
        return (scored_map, "gemini-decision-2(cached)", 0)

    chunk_size = 14  # 每条 2 个量表题 = 28 题/批，2 秒内极速返回
    chunks = [to_eval[i : i + chunk_size] for i in range(0, len(to_eval), chunk_size)]
    total_tokens = 0
    engine_tag = "gemini-decision-2"
    now = int(time.time())
    hh_low = [e.lower() for e in household_entities]

    def eval_chunk(chunk: list[dict[str, Any]]) -> tuple[dict[str, tuple[float, float]], int, str]:
        lines = []
        qs: dict[str, dict[str, Any]] = {}
        for idx, it in enumerate(chunk):
            snip = re.sub(r"\s+", " ", str(it.get("snippet") or ""))[:210]
            lines.append(
                f"[R{idx}] Source={it.get('source_name')} | Age={it.get('age_hours')}h | "
                f"CommunityScore={it.get('community_score', 0)} | Title={it.get('title')} | Excerpt={snip}"
            )
            qs[f"r{idx}_prom"] = {
                "type": "score",
                "instructions": f"For item [R{idx}]: {prom_q['instructions']}",
                "criteria": prom_q["criteria"],
            }
            qs[f"r{idx}_sub"] = {
                "type": "score",
                "instructions": f"For item [R{idx}]: {sub_q['instructions']}",
                "criteria": sub_q["criteria"],
            }
        answers, usage, err = call_gemini_decision("\n".join(lines), qs, timeout=24)
        if err or not answers:
            fb: dict[str, tuple[float, float]] = {}
            for it in chunk:
                blob = f"{it.get('title')} {it.get('source_name')}".lower()
                is_hh = any(h in blob for h in hh_low)
                prom = 2.6 if is_hh else (2.0 if it.get("source_kind") in ("vip_post", "rss") else 1.2)
                sub = min(2.6, 1.3 + int(it.get("community_score") or 0) / 220.0)
                fb[it["canon_url"]] = (round(prom, 3), round(sub, 3))
            return (fb, 0, f"rule-fallback({err[:36]})")

        out_c: dict[str, tuple[float, float]] = {}
        for idx, it in enumerate(chunk):
            ap = answers.get(f"r{idx}_prom") or {}
            asub = answers.get(f"r{idx}_sub") or {}
            p_val = round(float(ap.get("score") if ap.get("score") is not None else 1.5), 4)
            s_val = round(float(asub.get("score") if asub.get("score") is not None else 1.5), 4)
            out_c[it["canon_url"]] = (p_val, s_val)
        return (out_c, int(usage.get("total_input_tokens") or 0), "gemini-decision-2")

    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
        for chunk, (chunk_res, toks, eng) in zip(chunks, ex.map(eval_chunk, chunks)):
            total_tokens += toks
            if eng != "gemini-decision-2":
                engine_tag = eng
            for it in chunk:
                cu = it["canon_url"]
                p_val, s_val = chunk_res.get(cu, (1.5, 1.5))
                scored_map[cu] = (p_val, s_val)
                entry = dict(cache.get(cu) or {})
                entry["prominence_score"] = p_val
                entry["substance_score"] = s_val
                entry["ts"] = now
                cache[cu] = entry

    save_decision_cache(cache)
    return (scored_map, engine_tag, total_tokens)


def decision_attention_rank(
    redline_pack: dict[str, Any],
    focus_keywords: str = "",
    min_value_score: str = "7.2",
) -> dict[str, Any]:
    """步骤 03（第二道机制）：按大众关注度（OpenAI/Google/巨头/名人优先）× 新闻含金量排总榜，挑出榜首第 1 名。"""
    existing_count = int(redline_pack.get("existing_db_count") or 0)
    if redline_pack.get("fresh_empty"):
        return {
            "picked": None,
            "fresh_empty": True,
            "existing_db_count": existing_count,
            "rank_headline": str(redline_pack.get("redline_headline") or "当前无通过红线的 24h 新增新闻"),
            "leaderboard_top10": [],
            "stats": redline_pack.get("stats", {}),
        }

    surv_file = Path(str(redline_pack.get("survivors_path") or SURVIVORS_PATH))
    survivors: list[dict[str, Any]] = []
    if surv_file.is_file():
        try:
            survivors = list((json.loads(surv_file.read_text(encoding="utf-8")) or {}).get("survivors") or [])
        except Exception:
            survivors = []

    if not survivors:
        return {
            "picked": None,
            "fresh_empty": True,
            "existing_db_count": existing_count,
            "rank_headline": "红线审查后暂无剩余合格新线索（0 Token 静默轮空）",
            "leaderboard_top10": [],
            "stats": redline_pack.get("stats", {}),
        }

    rank_cfg = json.loads(RANKING_PATH.read_text(encoding="utf-8"))
    weights = rank_cfg.get("weights") or {}
    w_prom = float(weights.get("public_prominence", 0.58))
    w_sub = float(weights.get("news_substance", 0.42))
    kw_bonus = float(weights.get("focus_keyword_bonus_per_hit", 0.12))
    fresh_bonus = float(weights.get("fresh_6h_bonus", 0.18))
    household_entities = list(rank_cfg.get("tier1_household_entities") or [])
    user_kws = [k.strip().lower() for k in re.split(r"[,，;；\s]+", focus_keywords or "") if k.strip()]

    try:
        gate_score = max(0.0, min(9.5, float(str(min_value_score or "7.2").strip())))
    except Exception:
        gate_score = 7.2

    cache = load_decision_cache()
    scored_map, rank_engine, rank_tokens = _batch_rank_scores(
        survivors,
        rank_cfg["prominence_question"],
        rank_cfg["substance_question"],
        household_entities,
        cache,
    )

    ranked_list: list[dict[str, Any]] = []
    for it in survivors:
        cu = it["canon_url"]
        prom_sc, sub_sc = scored_map.get(cu, (1.5, 1.5))
        blob = f"{it.get('title') or ''} {it.get('snippet') or ''}".lower()
        user_hits = [k for k in user_kws if k in blob]
        age_h = float(it.get("age_hours") or 12.0)

        # 0.0 ~ 3.0 核心校准加权分 + 关注词与 6h 突发微调
        core_3 = prom_sc * w_prom + sub_sc * w_sub
        adj_3 = core_3 + min(0.30, len(user_hits) * kw_bonus) + (fresh_bonus if age_h <= 6.0 else 0.0)

        # 换算为反通胀 1.0~9.7 严苛新闻价值分与 0~100 排序热度指数
        calibrated_10 = round(min(9.7, max(4.5, 5.15 + core_3 * 1.48 + min(0.2, len(user_hits) * 0.07))), 1)
        priority_100 = round(min(99.5, max(15.0, (adj_3 / 3.35) * 100.0)), 1)
        tier_int = min(3, max(0, int(round(prom_sc))))
        tier_label = TIER_LABELS.get(tier_int, "L1 垂直技术圈关注")

        enriched = dict(it)
        enriched["prominence_score"] = round(prom_sc, 2)
        enriched["substance_score"] = round(sub_sc, 2)
        enriched["calibrated_value_score"] = calibrated_10
        enriched["priority_index"] = priority_100
        enriched["attention_tier"] = tier_label
        enriched["matched_keywords"] = user_hits[:5]
        ranked_list.append(enriched)

    # 严格按总榜优先级从高到低排位！大家最关心的巨头/顶流重磅永远排第 1！
    ranked_list.sort(key=lambda x: (x["priority_index"], x["calibrated_value_score"], -x["age_hours"]), reverse=True)

    leaderboard_top10 = [
        {
            "rank": idx,
            "priority_index": it["priority_index"],
            "calibrated_score": it["calibrated_value_score"],
            "attention_tier": it["attention_tier"],
            "age_hours": f"{it['age_hours']:.1f}h前",
            "source": it.get("source_name"),
            "title": it.get("title", "")[:82],
        }
        for idx, it in enumerate(ranked_list[:10], 1)
    ]

    top1 = ranked_list[0]
    if float(top1["calibrated_value_score"]) < gate_score:
        # 连全网未读榜首第 1 名都低于设定入库门槛，说明当前真正值得报的大新闻已全部入库！把剩余低分项记入已审并静默轮空
        for low_it in ranked_list:
            if float(low_it["calibrated_value_score"]) < gate_score:
                mark_candidate_seen(
                    low_it["canon_url"],
                    low_it["title_hash"],
                    low_it["title"],
                    f"rank_below_gate({low_it['calibrated_value_score']}<{gate_score})",
                )
        return {
            "picked": None,
            "fresh_empty": True,
            "existing_db_count": existing_count,
            "rank_engine": rank_engine,
            "rank_input_tokens": rank_tokens,
            "rank_headline": (
                f"当前未播榜首最高仅 {top1['calibrated_value_score']} 分（低于精品门槛 {gate_score} 分），今日重磅大新闻已全部播完，0 Token 静默轮空"
            ),
            "leaderboard_top10": leaderboard_top10,
            "stats": redline_pack.get("stats", {}),
        }

    return {
        "picked": top1,
        "fresh_empty": False,
        "existing_db_count": existing_count,
        "remaining_qualified_queue": max(0, len(ranked_list) - 1),
        "rank_engine": rank_engine,
        "rank_input_tokens": rank_tokens,
        "rank_headline": (
            f"总榜 #1 胜出（{top1['attention_tier']} · 热度 {top1['priority_index']} · 校准 {top1['calibrated_value_score']} 分）：{top1['title'][:62]}"
        ),
        "leaderboard_top10": leaderboard_top10,
        "stats": redline_pack.get("stats", {}),
    }
