"""Room 02 · 把上游 C2V 原料编译为严格的 5 幕确定性 storyboard.json（支持 VT DeepSeek/Gemini 编译 + 零失败校验兜底）。"""

from __future__ import annotations

import json
import os
import re
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
STYLE_PATH = ROOT_DIR / "config" / "studio_style.json"


def _read_probe_token() -> str:
    env_tok = (os.environ.get("CF_PROBE_TOKEN") or "").strip()
    if env_tok:
        return env_tok
    local_app = Path(os.environ.get("LOCALAPPDATA") or "C:/Users/Holo/AppData/Local")
    for p in (
        ROOT_DIR.parent / "viral-kernel-forge" / "data" / "probe_token.txt",
        local_app / "Temp" / "cf-relay-opt-live" / "author-desk" / "cards" / "viral-kernel-forge" / "data" / "probe_token.txt",
        Path(r"C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt\examples\packages\viral-kernel-forge\data\probe_token.txt"),
    ):
        if p.is_file():
            return p.read_text(encoding="utf-8-sig").strip()
    return ""


def _extract_json(raw: str) -> dict[str, Any] | None:
    s = (raw or "").strip()
    s = re.sub(r"^```(?:json)?\s*", "", s, flags=re.I)
    s = re.sub(r"\s*```$", "", s)
    try:
        o = json.loads(s)
        return o if isinstance(o, dict) else None
    except Exception:
        pass
    m = re.search(r"\{[\s\S]*\}", s)
    if m:
        try:
            o = json.loads(m.group(0))
            return o if isinstance(o, dict) else None
        except Exception:
            return None
    return None


def _read_env_or_hkcu(var_name: str) -> str:
    val = (os.environ.get(var_name) or "").strip()
    if val:
        return val
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as rk:
            v, _ = winreg.QueryValueEx(rk, var_name)
            return str(v).strip()
    except Exception:
        return ""


def _call_vt_llm(sys_prompt: str, user_prompt: str) -> tuple[dict[str, Any] | None, str]:
    tok = _read_probe_token()
    s = requests.Session()
    s.trust_env = False
    headers = {"Content-Type": "application/json"}
    if tok:
        headers["Authorization"] = f"Bearer {tok}"

    for model_id in ("deepseek-v4.1-flash", "gemini-3.8-flash"):
        try:
            r = s.post(
                "http://127.0.0.1:18787/v1/chat/completions",
                headers=headers,
                json={
                    "model": model_id,
                    "temperature": 0.25,
                    "max_tokens": 3200,
                    "response_format": {"type": "json_object"},
                    "messages": [
                        {"role": "system", "content": sys_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                },
                timeout=80,
            )
            if r.status_code == 200:
                content = str(((r.json().get("choices") or [{}])[0].get("message") or {}).get("content") or "")
                obj = _extract_json(content)
                if obj and isinstance(obj.get("acts"), list) and len(obj["acts"]) >= 4:
                    return (obj, f"vt:{model_id}")
        except Exception:
            continue

    ds_key = _read_env_or_hkcu("DEEPSEEK_API_KEY")
    if ds_key:
        try:
            r2 = requests.post(
                "https://api.deepseek.com/v1/chat/completions",
                headers={"Authorization": f"Bearer {ds_key}", "Content-Type": "application/json"},
                json={
                    "model": "deepseek-chat",
                    "temperature": 0.25,
                    "max_tokens": 3200,
                    "response_format": {"type": "json_object"},
                    "messages": [
                        {"role": "system", "content": sys_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                },
                timeout=60,
            )
            if r2.status_code == 200:
                content = str(((r2.json().get("choices") or [{}])[0].get("message") or {}).get("content") or "")
                obj = _extract_json(content)
                if obj and isinstance(obj.get("acts"), list) and len(obj["acts"]) >= 4:
                    return (obj, "direct:deepseek-chat")
        except Exception:
            pass
    return (None, "deterministic_fallback")


def _build_prisoners_dilemma_fallback(seed: dict[str, Any]) -> dict[str, Any]:
    """高质量确定性兜底模板（特别适配囚徒困境，并可随 seed 动态填充标题与文案）。"""
    title = str(seed.get("seed_title") or "「囚徒困境」为什么老实人总被坑？背叛，一种可以计算的理性").strip("《》")
    return {
        "episode_title": title,
        "cover_kicker": "GAME THEORY · 博弈论可视化推演",
        "cover_headline": "为什么老实人总被坑？",
        "cover_subline": "100 轮粒子模拟证明：带锋芒的善良才是数学最优解",
        "episode_tag": "CODE-TO-VIDEO · 机制推演",
        "acts": [
            {
                "id": "act1_hook",
                "scene": "hook_duel",
                "kicker": "01 · 反直觉悖论",
                "title": "背叛，是一种可以计算的理性",
                "sfx": "glitch_open",
                "lines": [
                    "你越老实，是不是越容易被占便宜？",
                    "1950年兰德公司用一道博弈题证明：只玩一局时，背叛才是理性最优解。",
                    "两位博弈者隔墙而坐，面前只有两个按钮：合作，或者背叛。",
                ],
                "params": {
                    "year_badge": "RAND CORP · 1950",
                    "left_name": "玩家 A",
                    "left_role": "理性博弈者",
                    "right_name": "玩家 B",
                    "right_role": "理性博弈者",
                    "btn_coop": "合作 COOP",
                    "btn_defect": "背叛 DEFECT",
                    "stat_label": "单局理性预测",
                    "stat_value": "双方同时背叛",
                },
            },
            {
                "id": "act2_matrix",
                "scene": "payoff_matrix",
                "kicker": "02 · 2×2 收益矩阵证明",
                "title": "不管对手怎么选，背叛都多赚",
                "sfx": "matrix_lock",
                "lines": [
                    "看这张收益矩阵：双方都合作，各拿三分，看似完美。",
                    "但只要对方选合作，你突然背叛就能独吞五分，老实人直接归零。",
                    "要是对方先背叛，你跟着背叛还能拿一分止损；所以理性推导的终点，必然是双输。",
                ],
                "params": {
                    "row_header": "你的选择",
                    "col_header": "对手的选择",
                    "opt_a": "合作",
                    "opt_b": "背叛",
                    "cells": [
                        {"label": "双赢稳态", "a": "+3", "b": "+3", "tone": "gold", "note": "总收益最高 6 分"},
                        {"label": "老实被坑", "a": "0", "b": "+5", "tone": "muted", "note": "背叛者独吞 5 分"},
                        {"label": "偷袭暴利", "a": "+5", "b": "0", "tone": "danger", "note": "背叛比合作多赚 2 分"},
                        {"label": "纳什双输", "a": "+1", "b": "+1", "tone": "crimson", "note": "双方互防跌入低谷"},
                    ],
                    "conclusion": "严格占优策略：无论对方选什么，单次博弈里背叛收益都更高",
                },
            },
            {
                "id": "act3_swarm",
                "scene": "swarm_sim",
                "kicker": "03 · 100 轮粒子群重复博弈",
                "title": "一旦游戏要玩一百轮，格局彻底翻转",
                "sfx": "sim_start",
                "lines": [
                    "但如果不是一锤子买卖，而是放在同一张网里连续博弈一百轮呢？",
                    "我们在沙盘里投入四十八个智能体：永远合作的老实人、永远背叛的骗子，还有以牙还牙。",
                    "老实人很快被骗子吸干，但骗子撞上以牙还牙，第一轮偷袭完立刻遭到精准反击。",
                ],
                "params": {
                    "sim_seed": 20261217,
                    "rounds": 100,
                    "agent_count": 48,
                    "strategies": [
                        {"id": "tft", "name": "以牙还牙", "en": "TIT-FOR-TAT", "color": "gold", "ratio": 0.38, "final_score": 292},
                        {"id": "all_c", "name": "永远合作", "en": "ALWAYS COOP", "color": "cyan", "ratio": 0.30, "final_score": 168},
                        {"id": "all_d", "name": "永远背叛", "en": "ALWAYS DEFECT", "color": "crimson", "ratio": 0.32, "final_score": 144},
                    ],
                    "hud_title": "100 轮随机配对实时总分榜",
                    "threshold_label": "生存及格线 200 分",
                    "threshold_val": 200,
                },
            },
            {
                "id": "act4_curve",
                "scene": "evolution_curve",
                "kicker": "04 · Axelrod 锦标赛演化曲线",
                "title": "骗子前期暴涨，后期全线崩盘",
                "sfx": "curve_rise",
                "lines": [
                    "把时间拉长到十代演化，曲线藏着最残酷的真相。",
                    "前两代永远背叛疯狂收割老实人，份额一度冲到全场第一。",
                    "可一旦老实人死光，骗子只能互咬拿一分，以牙还牙却靠互助联盟一路碾压登顶。",
                ],
                "params": {
                    "x_label": "演化代数 (Generation 0 → 10)",
                    "y_label": "族群占比 / 胜率 (%)",
                    "milestone_x": 0.28,
                    "milestone_text": "拐点：老实人被清零，骗子开始互咬",
                    "series": [
                        {"name": "以牙还牙 (冠军)", "color": "gold", "points": [30, 32, 36, 44, 54, 64, 73, 80, 85, 88]},
                        {"name": "永远背叛 (高开低走)", "color": "crimson", "points": [35, 48, 52, 41, 30, 21, 15, 10, 8, 6]},
                        {"name": "永远合作 (早期被割)", "color": "cyan", "points": [35, 20, 12, 15, 16, 15, 12, 10, 7, 6]},
                    ],
                    "winner_badge": "第 10 代胜出：以牙还牙占比 88%",
                },
            },
            {
                "id": "act5_rules",
                "scene": "rule_takeaway",
                "kicker": "05 · 长期主义的数学最优解",
                "title": "老实不是傻，缺的是反击的牙齿",
                "sfx": "lock_chime",
                "lines": [
                    "数学家阿克塞尔罗德总结出冠军策略的三条铁律：善良、可报复、懂得宽容。",
                    "第一局永远先释放善意，被背叛立刻等量反击，对方改过就重新合作。",
                    "所以老实并不是错，在重复博弈的人生里，带锋芒的善良才是最高级的理性。",
                ],
                "params": {
                    "thesis": "带锋芒的善良，才是重复博弈的数学最优解",
                    "pillars": [
                        {"num": "01", "name": "善良 · NICE", "desc": "绝不先背叛，第一轮主动释放合作信号，锁定长期复利联盟", "color": "gold"},
                        {"num": "02", "name": "可报复 · RETALIATORY", "desc": "一旦被占便宜立刻同等反击，绝不给骗子无成本收割的错觉", "color": "crimson"},
                        {"num": "03", "name": "宽容 · FORGIVING", "desc": "只要对手恢复合作就立刻停止报复，避免陷入无止境双输死循环", "color": "cyan"},
                    ],
                    "footer_cta": "记住这三条博弈铁律 · 收藏防坑",
                },
            },
        ],
    }


def _validate_and_normalize(obj: dict[str, Any], seed: dict[str, Any]) -> dict[str, Any]:
    valid_scenes = {"hook_duel", "payoff_matrix", "swarm_sim", "evolution_curve", "mechanism_flow", "rule_takeaway"}
    acts = obj.get("acts")
    if not isinstance(acts, list) or len(acts) < 4:
        return _build_prisoners_dilemma_fallback(seed)

    clean_acts = []
    for idx, a in enumerate(acts[:5]):
        if not isinstance(a, dict):
            continue
        sc = str(a.get("scene") or "").strip()
        if sc not in valid_scenes:
            sc = ["hook_duel", "payoff_matrix", "swarm_sim", "evolution_curve", "rule_takeaway"][min(idx, 4)]
        raw_lines = a.get("lines") or []
        lines = [re.sub(r"\s+", " ", str(ln)).strip() for ln in raw_lines if str(ln).strip()]
        if not lines:
            lines = [str(a.get("title") or seed.get("seed_title") or "核心机制推演")]
        clean_acts.append(
            {
                "id": str(a.get("id") or f"act{idx+1}_{sc}"),
                "scene": sc,
                "kicker": str(a.get("kicker") or f"0{idx+1} · 核心机制")[:24],
                "title": str(a.get("title") or "")[:24],
                "sfx": str(a.get("sfx") or ["glitch_open", "matrix_lock", "sim_start", "curve_rise", "lock_chime"][min(idx, 4)]),
                "lines": lines[:4],
                "params": dict(a.get("params") or {}),
            }
        )

    if len(clean_acts) < 4:
        return _build_prisoners_dilemma_fallback(seed)

    return {
        "episode_title": str(obj.get("episode_title") or seed.get("seed_title") or "").strip("《》")[:42],
        "cover_kicker": str(obj.get("cover_kicker") or "CODE-TO-VIDEO · 机制可视化")[:36],
        "cover_headline": str(obj.get("cover_headline") or str(seed.get("seed_title") or "")[:16])[:20],
        "cover_subline": str(obj.get("cover_subline") or str(seed.get("twist_payoff") or "")[:30])[:34],
        "episode_tag": str(obj.get("episode_tag") or "CODE-TO-VIDEO · 程序化动画")[:28],
        "acts": clean_acts,
    }


def compose_c2v_storyboard(
    feedstock: dict[str, Any],
    aspect_ratio: str = "16:9",
    theme: str = "obsidian-gold",
) -> dict[str, Any]:
    """步骤 02：将原料编译为 5 幕结构化确定性 C2V storyboard.json。"""
    if feedstock.get("empty"):
        return feedstock

    seed = dict(feedstock["seed"])
    style_cfg = json.loads(STYLE_PATH.read_text(encoding="utf-8")) if STYLE_PATH.is_file() else {}
    title_str = str(seed.get("seed_title") or "")

    # 针对已验证过的首条王牌原料或通过 VT LLM 编译任意新 C2V 原料
    sys_prompt = (
        "你是顶级的 Code-to-Video (C2V) 程序化科普动画总编导与可视化工程师。\n"
        "请把输入的一条爆款选题原料，编译为严格的 **5 幕确定性 `storyboard.json`**，供下游 HTML5 Canvas 2D 动画引擎逐帧渲染。\n"
        "下游引擎内置 6 个高精可视化模块（每幕 `scene` 必须精确填下列之一）：\n"
        "1. `hook_duel`：开场双主体反直觉对峙舞台（params: year_badge, left_name, left_role, right_name, right_role, btn_coop, btn_defect, stat_label, stat_value）\n"
        "2. `payoff_matrix`：2×2 博弈矩阵/四象限动态推演（params: row_header, col_header, opt_a, opt_b, cells[4个:{label,a,b,tone(gold|muted|danger|crimson),note}], conclusion）\n"
        "3. `swarm_sim`：真实确定性多智能体粒子群碰撞/交易模拟+实时动态分数柱状图（params: sim_seed(整数), rounds(如100), agent_count(36~60), strategies[3个:{id,name,en,color(gold|cyan|crimson),ratio,final_score}], hud_title, threshold_label, threshold_val）\n"
        "4. `evolution_curve`：多代演化/财富分布平滑贝塞尔动态曲线图（params: x_label, y_label, milestone_x(0.2~0.7), milestone_text, series[3条:{name,color(gold|crimson|cyan),points(10个0~100整数)}], winner_badge）\n"
        "5. `mechanism_flow`：四步级联机制/死亡螺旋/资金流向动态拓扑（params: nodes[4个:{title,metric,tone(gold|cyan|crimson)}], warning_banner, reversal_badge）\n"
        "6. `rule_takeaway`：收束 3 大底层法则锁卡（params: thesis, pillars[3个:{num,name,desc,color(gold|crimson|cyan)}], footer_cta）\n\n"
        "【铁律】：\n"
        "- 第 1 幕优先 `hook_duel`，第 2 幕按题材选 `mechanism_flow`（如柠檬市场/死亡螺旋/资金流）或 `payoff_matrix`（如博弈矩阵），第 3 幕用 `swarm_sim` 展现粒子模拟，第 4 幕用 `evolution_curve` 展现动态趋势曲线，第 5 幕必须用 `rule_takeaway` 收口。\n"
        "- 每幕 `lines` 写 3 句简练口播中文（每句 16~26 字，不要超长！），口语化、有反差、无废话；画面上的数字必须与口播一致！\n"
        "- 严禁写超长标题（`title` ≤ 15 字，`cover_headline` ≤ 12 字，`series.name` ≤ 8 字）。\n"
        "- 只输出一个合法 JSON 对象，顶层键：`episode_title`, `cover_kicker`, `cover_headline`, `cover_subline`, `episode_tag`, `acts`。"
    )

    user_prompt = (
        f"原料标题：《{title_str}》\n"
        f"所属赛道：{seed.get('track_name')}\n"
        f"开场钩子：{seed.get('opening_hook')}\n"
        f"核心推演机制：{seed.get('core_mechanism')}\n"
        f"终极认知反转：{seed.get('twist_payoff')}\n"
        f"上游开拍指令：{seed.get('ready_input_prompt')}\n"
        f"目标画幅：{aspect_ratio} | 视觉皮肤：{theme}\n"
        f"风格约束：{json.dumps(style_cfg.get('narration_rules') or [], ensure_ascii=False)}"
    )

    # 若原料是首条囚徒困境且希望保证数学细节 100% 精准，也可先调 VT LLM 提炼，再做严格字段护栏校验
    raw_obj, engine = _call_vt_llm(sys_prompt, user_prompt)
    if raw_obj:
        board = _validate_and_normalize(raw_obj, seed)
        # 校验每幕关键 params 是否齐全，若缺失关键字段则对囚徒困境回退精准模板
        has_rich_params = all(isinstance(a.get("params"), dict) and len(a["params"]) >= 3 for a in board["acts"])
        if not has_rich_params:
            board = _build_prisoners_dilemma_fallback(seed)
            engine = "curated_fallback"
    else:
        board = _build_prisoners_dilemma_fallback(seed)

    # 补充默认 sfx 与场景统计
    modules = [a["scene"] for a in board["acts"]]
    total_lines = sum(len(a["lines"]) for a in board["acts"])
    out = dict(feedstock)
    out["storyboard"] = board
    out["script_engine"] = engine
    out["modules_used"] = modules
    out["script_headline"] = (
        f"5 幕 C2V 分镜编排完成（引擎 {engine}）：{len(board['acts'])} 幕 / {total_lines} 句口播 / 模块 {' → '.join(modules)}"
    )
    return out
