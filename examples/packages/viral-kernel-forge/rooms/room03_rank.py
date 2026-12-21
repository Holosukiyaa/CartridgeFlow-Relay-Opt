"""Room 03 · 第二道闸：Gemini Decision 2『四赛道优先级梯度 × 黑马异动倍率 × 钩子与量产可迁移度』排榜台。"""

from __future__ import annotations

import concurrent.futures
import json
import math
import re
import time
from pathlib import Path
from typing import Any

from rooms.decision_client import call_gemini_decision, load_decision_cache, save_decision_cache
from rooms.room02_redline import mark_candidate_seen

ROOT_DIR = Path(__file__).resolve().parent.parent
RANKING_PATH = ROOT_DIR / "config" / "ranking" / "ranking_ladder.json"
SURVIVORS_PATH = ROOT_DIR / "data" / "redline_survivors.json"


def decision_potential_rank(
    redline_pack: dict[str, Any],
    focus_keywords: str = "",
    min_kernel_score: str = "7.5",
) -> dict[str, Any]:
    """步骤 03：对合格苗子按『AI效率神器(1.0) > 搞钱商业(0.90) > 人性职场(0.82) > 心理学(0.75)』× 钩子锐度 × 量产可迁移度排总榜。"""
    existing_kernels = int(redline_pack.get("existing_kernels") or 0)
    existing_seeds = int(redline_pack.get("existing_seeds") or 0)
    if redline_pack.get("fresh_empty"):
        return {
            "picked": None,
            "vip_batch": [],
            "fresh_empty": True,
            "existing_kernels": existing_kernels,
            "existing_seeds": existing_seeds,
            "rank_headline": str(redline_pack.get("redline_headline") or "当前无通过低成本复刻红线的新样本"),
            "leaderboard_top8": [],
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
            "vip_batch": [],
            "fresh_empty": True,
            "existing_kernels": existing_kernels,
            "existing_seeds": existing_seeds,
            "rank_headline": "红线过筛后暂无新增可复刻样本（0 Token 静默轮空）",
            "leaderboard_top8": [],
        }

    # 若存在模式 A · VIP 定点吸功样本，整组直通（支持 1~5 条同账号作品跨样本求同）
    vip_items = [it for it in survivors if it.get("is_vip")]
    if vip_items:
        lead = dict(vip_items[0])
        lead["calibrated_kernel_score"] = 9.2
        lead["priority_index"] = 99.0
        lead["mode_tag"] = f"模式A · 定点吸功（共 {len(vip_items)} 篇求同）"
        return {
            "picked": lead,
            "vip_batch": vip_items[:5],
            "fresh_empty": False,
            "existing_kernels": existing_kernels,
            "existing_seeds": existing_seeds,
            "rank_headline": f"模式 A 直通：锁定 {len(vip_items)} 篇 VIP 定点对标作品准备跨样本求同吸内核",
            "leaderboard_top8": [{"rank": 1, "title": lead["title"], "score": 9.2, "track": lead["track_name"]}],
        }

    # 若全部为浅色 UI 工艺标杆（大厂官网 + UI教学技巧视频双轨轮询），优先按本轮交替顺序选最优未拆解项
    ui_items = [it for it in survivors if str(it.get("track_id") or "") == "ui_craft_light_desktop" or str(it.get("source_kind") or "") in ("ui_showcase", "ui_tutorial_video")]
    if ui_items and len(ui_items) == len(survivors):
        user_kws = [k.strip().lower() for k in re.split(r"[,，;；]+", focus_keywords or "") if k.strip()]
        scored_ui: list[tuple[int, float, dict[str, Any]]] = []
        for idx_u, it in enumerate(ui_items):
            blob = f"{it.get('title') or ''} {it.get('snippet') or ''} {it.get('url') or ''}".lower()
            hits = sum(1 for k in user_kws if k in blob)
            ord_v = int(it.get("benchmark_order", idx_u))
            tier = 0 if ord_v < 100 else 1
            sc = round(min(9.6, 8.75 + hits * 0.14 + min(0.35, math.log1p(max(0, int(it.get("views") or 0))) * 0.025) - (ord_v % 100) * 0.015), 2)
            en = dict(it)
            en["calibrated_kernel_score"] = sc
            en["priority_index"] = round(min(99.0, sc * 10.0), 1)
            en["mode_tag"] = "UI教学技巧视频 · 优选" if it.get("source_kind") == "ui_tutorial_video" else "大厂浅色官网 · 优选"
            scored_ui.append((tier, sc, en))
        scored_ui.sort(key=lambda x: (x[0], -x[1], int(x[2].get("benchmark_order", 99))))
        top_ui = scored_ui[0][2]
        return {
            "picked": top_ui,
            "vip_batch": [],
            "fresh_empty": False,
            "existing_kernels": existing_kernels,
            "existing_seeds": existing_seeds,
            "rank_headline": f"浅色 UI 双轨排榜完成：锁定未拆解目标《{top_ui['title']}》（{top_ui['mode_tag']} · {top_ui['calibrated_kernel_score']}）",
            "leaderboard_top8": [
                {"rank": i + 1, "title": x[2]["title"], "score": x[1], "track": x[2]["mode_tag"]}
                for i, x in enumerate(scored_ui[:8])
            ],
        }

    rank_cfg = json.loads(RANKING_PATH.read_text(encoding="utf-8"))
    track_weights = rank_cfg.get("track_priority_weights") or {}
    weights = rank_cfg.get("weights") or {}
    w_hook = float(weights.get("topic_hook_power", weights.get("hook_and_payoff", 0.52)))
    w_trans = float(weights.get("c2v_craft_replicability", weights.get("replicability_and_transfer", 0.48)))
    outlier_cap = float(weights.get("traffic_scale_bonus_max", 0.45))
    kw_bonus = float(weights.get("focus_keyword_bonus_per_hit", 0.10))
    hook_q = rank_cfg["hook_question"]
    trans_q = rank_cfg["transfer_question"]

    try:
        gate_score = max(0.0, min(9.5, float(str(min_kernel_score or "7.5").strip())))
    except Exception:
        gate_score = 7.5

    user_kws = [k.strip().lower() for k in re.split(r"[,，;；]+", focus_keywords or "") if k.strip()]

    cache = load_decision_cache()
    to_eval = [
        it
        for it in survivors
        if "hook_score" not in (cache.get(it["canon_url"]) or {})
        or "transfer_score" not in (cache.get(it["canon_url"]) or {})
    ]
    scored_map: dict[str, tuple[float, float]] = {
        it["canon_url"]: (
            float(cache[it["canon_url"]]["hook_score"]),
            float(cache[it["canon_url"]]["transfer_score"]),
        )
        for it in survivors
        if "hook_score" in (cache.get(it["canon_url"]) or {})
        and "transfer_score" in (cache.get(it["canon_url"]) or {})
    }

    now_ts = int(time.time())
    if to_eval:
        chunks = [to_eval[i : i + 12] for i in range(0, len(to_eval), 12)]

        def eval_chunk(chunk: list[dict[str, Any]]) -> dict[str, tuple[float, float]]:
            lines = []
            qs: dict[str, dict[str, Any]] = {}
            for idx, it in enumerate(chunk):
                snip = re.sub(r"\s+", " ", str(it.get("snippet") or ""))[:220]
                lines.append(
                    f"[R{idx}] Track={it.get('track_name')} | Source={it.get('source_name')} | "
                    f"Views={it.get('views')} | Likes={it.get('likes')} | Comments={it.get('comments')} | "
                    f"Outlier={it.get('outlier_ratio')}x | Title={it.get('title')} | Excerpt={snip}"
                )
                qs[f"r{idx}_hook"] = {
                    "type": "score",
                    "instructions": f"For item [R{idx}]: {hook_q['instructions']}",
                    "criteria": hook_q["criteria"],
                }
                qs[f"r{idx}_trans"] = {
                    "type": "score",
                    "instructions": f"For item [R{idx}]: {trans_q['instructions']}",
                    "criteria": trans_q["criteria"],
                }
            answers, _, err = call_gemini_decision("\n".join(lines), qs, timeout=24)
            if err or not answers:
                return {it["canon_url"]: (2.0, 2.0) for it in chunk}
            out_c: dict[str, tuple[float, float]] = {}
            for idx, it in enumerate(chunk):
                ah = answers.get(f"r{idx}_hook") or {}
                at = answers.get(f"r{idx}_trans") or {}
                hv = round(float(ah.get("score") if ah.get("score") is not None else 1.6), 4)
                tv = round(float(at.get("score") if at.get("score") is not None else 1.6), 4)
                out_c[it["canon_url"]] = (hv, tv)
            return out_c

        with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
            for chunk, res_c in zip(chunks, ex.map(eval_chunk, chunks)):
                for it in chunk:
                    cu = it["canon_url"]
                    hv, tv = res_c.get(cu, (1.6, 1.6))
                    scored_map[cu] = (hv, tv)
                    entry = dict(cache.get(cu) or {})
                    entry["hook_score"] = hv
                    entry["transfer_score"] = tv
                    entry["ts"] = now_ts
                    cache[cu] = entry
        save_decision_cache(cache)

    ranked: list[dict[str, Any]] = []
    for it in survivors:
        cu = it["canon_url"]
        hv, tv = scored_map.get(cu, (1.6, 1.6))
        tr_id = str(it.get("track_id") or "track1_ai_tools")
        tr_w = float(track_weights.get(tr_id, it.get("track_weight", 0.85)))
        outlier_r = max(0.5, float(it.get("outlier_ratio") or 1.0))
        outlier_bonus = min(outlier_cap, math.log1p(outlier_r) * 0.13)

        blob = f"{it.get('title') or ''} {it.get('snippet') or ''}".lower()
        kw_hits = [k for k in user_kws if k in blob]

        core_3 = hv * w_hook + tv * w_trans
        # 校准 10 分制内核价值分（严格反通胀）
        calibrated_10 = round(min(9.7, max(4.5, 5.05 + core_3 * 1.45 + outlier_bonus * 0.65)), 1)
        # 排序综合势能指数 = (核心质量 + 黑马异动 + 关键词命中) × 用户设定的四赛道优先级权重
        priority_100 = round(
            min(99.5, ((core_3 + outlier_bonus + min(0.25, len(kw_hits) * kw_bonus)) * tr_w / 3.45) * 100.0),
            1,
        )

        enriched = dict(it)
        enriched["hook_score"] = round(hv, 2)
        enriched["transfer_score"] = round(tv, 2)
        enriched["calibrated_kernel_score"] = calibrated_10
        enriched["priority_index"] = priority_100
        enriched["matched_keywords"] = kw_hits[:5]
        enriched["mode_tag"] = f"模式B · 自动猎手（{it.get('track_name')}）"
        ranked.append(enriched)

    ranked.sort(key=lambda x: (x["priority_index"], x["calibrated_kernel_score"], x.get("outlier_ratio", 0)), reverse=True)

    leaderboard_top8 = [
        {
            "rank": idx,
            "track": it.get("track_name"),
            "priority_index": it["priority_index"],
            "kernel_score": it["calibrated_kernel_score"],
            "outlier": f"{it.get('outlier_ratio', 1.0):.1f}x",
            "source": it.get("source_name"),
            "title": str(it.get("title") or "")[:78],
        }
        for idx, it in enumerate(ranked[:8], 1)
    ]

    top1 = ranked[0]
    if float(top1["calibrated_kernel_score"]) < gate_score:
        for low_it in ranked:
            if float(low_it["calibrated_kernel_score"]) < gate_score:
                mark_candidate_seen(
                    low_it["canon_url"],
                    low_it["title_hash"],
                    low_it["title"],
                    f"rank_below_gate({low_it['calibrated_kernel_score']}<{gate_score})",
                )
        return {
            "picked": None,
            "vip_batch": [],
            "fresh_empty": True,
            "existing_kernels": existing_kernels,
            "existing_seeds": existing_seeds,
            "rank_headline": f"未入仓榜首最高 {top1['calibrated_kernel_score']} 分（低于精品线 {gate_score} 分），0 生成 Token 静默轮空",
            "leaderboard_top8": leaderboard_top8,
        }

    return {
        "picked": top1,
        "vip_batch": [],
        "fresh_empty": False,
        "existing_kernels": existing_kernels,
        "existing_seeds": existing_seeds,
        "rank_headline": f"榜首锁定：{top1.get('track_name')} | 校准 {top1['calibrated_kernel_score']} 分 | 异动 {top1.get('outlier_ratio', 1.0):.1f}x | {top1.get('title')[:42]}",
        "leaderboard_top8": leaderboard_top8,
    }
