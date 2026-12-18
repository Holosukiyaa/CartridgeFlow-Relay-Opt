"""Room 05 · AI 反通胀严苛新闻价值核验 + 发源地与名人原话中英精炼。

铁律：
1. 必须将「真实发布距今 X 小时」、「一手发源地类型与链接」、「提取到的名人/当事人原话」完整喂给大模型。
2. 彻底废除 JSON 示例里的 `8.5` 锚点，强制执行金字塔严苛打分尺（普通更新 5.5~6.8，9.0+ 仅限全球级头条首发）。
3. 低于 `min_value_score`（默认 7.2 分）的平庸动态当场拦截，记入 `seen_candidates` 避免下一轮重复烧 Token，绝不污染精选证据库。
"""

from __future__ import annotations

import json
import os
import re
from pathlib import Path
from typing import Any

import requests

from rooms.room02_redline import canonicalize_url, mark_candidate_seen


def _read_env_or_hkcu(var_name: str) -> str:
    val = (os.environ.get(var_name) or "").strip()
    if val:
        return val
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
            v, _ = winreg.QueryValueEx(key, var_name)
            return str(v).strip()
    except Exception:
        return ""


def _extract_json_obj(raw: str) -> dict[str, Any] | None:
    s = (raw or "").strip()
    if not s:
        return None
    s = re.sub(r"^```(?:json)?\s*", "", s, flags=re.I)
    s = re.sub(r"\s*```$", "", s)
    try:
        obj = json.loads(s)
        return obj if isinstance(obj, dict) else None
    except Exception:
        pass
    m = re.search(r"\{[\s\S]*\}", s)
    if m:
        try:
            obj = json.loads(m.group(0))
            return obj if isinstance(obj, dict) else None
        except Exception:
            return None
    return None


def _call_openai_compat(base_url: str, api_key: str, model: str, system_prompt: str, user_prompt: str) -> dict[str, Any]:
    url = base_url.rstrip("/") + "/chat/completions"
    payload: dict[str, Any] = {
        "model": model,
        "temperature": 0.2,
        "max_tokens": 760,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt},
        ],
    }
    if "deepseek" in base_url.lower():
        payload["response_format"] = {"type": "json_object"}
    r = requests.post(
        url,
        headers={"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"},
        json=payload,
        timeout=28,
    )
    r.raise_for_status()
    content = r.json()["choices"][0]["message"]["content"]
    parsed = _extract_json_obj(content)
    if not parsed:
        raise ValueError("LLM 返回无法解析为 JSON")
    return parsed


def _rule_fallback(item: dict[str, Any]) -> dict[str, Any]:
    title = str(item.get("title") or "").strip()
    comm = int(item.get("community_score") or 0)
    has_vip = item.get("source_kind") == "vip_post"
    has_shot = bool(item.get("origin_screenshot_path"))
    base_sc = 6.3 + min(1.6, comm / 140.0) + (0.6 if has_vip else 0.0) + (0.3 if has_shot else 0.0)
    score = round(min(8.8, max(5.2, base_sc)), 1)
    verdict = "头条重磅" if score >= 9.0 else ("一手好料" if score >= 7.5 else "常规动态")
    lead_q = (item.get("quotes") or [{}])[0]
    excerpt = str(item.get("full_excerpt") or item.get("snippet") or "")
    sents = [p.strip() for p in re.split(r"[。！？.!?]\s+", excerpt) if len(p.strip()) >= 18][:3]
    while len(sents) < 3:
        sents.append(f"一手发源地：{item.get('origin_type')}（发布于 {item.get('age_hours', 1.0):.1f}h 前）。")
    return {
        "zh_title": title[:60],
        "category": "名人观点" if has_vip else "AI 一手动态",
        "value_score": score,
        "verdict": verdict,
        "origin_summary": f"{item.get('origin_type')}（{item.get('origin_host') or item.get('source_name')}）",
        "key_person": str(lead_q.get("speaker") or item.get("author") or "一手发布方"),
        "key_person_role": str(lead_q.get("role") or item.get("origin_type") or ""),
        "quote_original": str(lead_q.get("quote_text") or "")[:320],
        "quote_zh": str(lead_q.get("quote_text") or "详见原帖实拍截图与一手原文。")[:220],
        "takeaways": [s[:110] for s in sents[:3]],
        "why_it_matters": f"24h 内鲜活线索（距今 {item.get('age_hours', 1.0):.1f}h），已溯源发源地并完成网页实拍取证。",
        "tags": list(item.get("matched_keywords") or [])[:3] or ["24h一手"],
    }


def ai_verify_and_distill(
    evidence_pack: dict[str, Any],
    focus_keywords: str = "",
    ai_mode: str = "auto_deepseek_gemini",
    min_value_score: str = "7.2",
) -> dict[str, Any]:
    """步骤 05：严苛反通胀新闻核验打分，提炼发源地事实与名人/核心当事人原话中译。"""
    if evidence_pack.get("empty"):
        return evidence_pack

    item = evidence_pack["item"]
    try:
        gate_score = max(0.0, min(9.5, float(str(min_value_score or "7.2").strip())))
    except Exception:
        gate_score = 7.2

    mode = (ai_mode or "auto_deepseek_gemini").strip()
    ds_key = _read_env_or_hkcu("DEEPSEEK_API_KEY")
    gm_key = _read_env_or_hkcu("GEMINI_API_KEY")

    providers: list[tuple[str, str, str, str]] = []
    if mode == "deepseek_only" and ds_key:
        providers.append(("deepseek-chat", "https://api.deepseek.com/v1", ds_key, "deepseek-chat"))
    elif mode == "gemini_only" and gm_key:
        providers.append(("gemini-flash-latest", "https://generativelanguage.googleapis.com/v1beta/openai", gm_key, "gemini-flash-latest"))
    elif mode == "auto_deepseek_gemini":
        if ds_key:
            providers.append(("deepseek-chat", "https://api.deepseek.com/v1", ds_key, "deepseek-chat"))
        if gm_key:
            providers.append(("gemini-flash-latest", "https://generativelanguage.googleapis.com/v1beta/openai", gm_key, "gemini-flash-latest"))

    quotes_raw = item.get("quotes") or []
    quotes_prompt_lines = []
    for idx, q in enumerate(quotes_raw[:4], 1):
        quotes_prompt_lines.append(
            f"[{idx}] 发言人: {q.get('speaker')} | 身份/渠道: {q.get('role')} | 原话: \"{q.get('quote_text')}\""
        )
    quotes_block = "\n".join(quotes_prompt_lines) if quotes_prompt_lines else "(未提取到引号直接引语，仅有官方正文摘要)"

    system_prompt = (
        "你是极其严苛的科技深度新闻主编，专门为科技短视频与深度报道筛选『24小时内、有发源地、有名人/当事人原话、有截图实锤』的一手新闻素材。\n"
        "【严苛反通胀打分铁律（禁止当老好人普遍给8分！）】：\n"
        "- 9.0~9.8（头条重磅）：仅限影响全行业的重大一手首发（旗舰大模型发布、重大架构/硬件突破、顶级领袖爆炸性表态、重大安全事件），全球每天不超过1~3条。\n"
        "- 7.5~8.9（一手好料）：24h内新发生、一手发源地清晰、有硬核实测数据/新奇极客创意，或有知名人物/原作者高信息量原话，非常适合做成新闻节目素材。\n"
        "- 5.5~7.4（常规动态）：普通版本小修小补、缺乏冲突或突破的日常技术帖、信息增量一般。\n"
        "- 1.0~5.4（水帖淘汰）：公关软文、无实质证据、老生常谈。\n\n"
        "严格输出单个 JSON 对象（严禁编造输入中不存在的人物或引语）：\n"
        "{\n"
        '  "zh_title": "有新闻现场感的精炼中文标题(15-30字，点出主体/人物与核心动作)",\n'
        '  "category": "大模型首发|名人表态|AI Agent|开源新锐|前沿论文|硬件与具身|安全与行业 之一",\n'
        '  "value_score": <1.0到9.8的浮点数，严禁盲目给8.5，按上述铁律诚实给分>,\n'
        '  "verdict": "头条重磅|一手好料|常规动态|水帖淘汰 之一",\n'
        '  "origin_summary": "一句话点明一手发源地（如：OpenAI 官方安全博客首发 / HuggingFace 联创 Thomas Wolf 直发原帖 / comma.ai 官方发版公告）",\n'
        '  "key_person": "最核心的发言人或署名作者姓名（无具体人名则填官方团队名）",\n'
        '  "key_person_role": "该人物的准确头衔/身份（如 HuggingFace 联合创始人、项目原作者、HN 高赞一线工程师）",\n'
        '  "quote_original": "挑选最有新闻张力的一句英文/中文原话原文（忠实保留原句，不超240字）",\n'
        '  "quote_zh": "上述原话的精准、地道中文直译（若原话已是中文则精炼呈现）",\n'
        '  "takeaways": ["核心事实1（何时何地谁发布了什么，22-52字）", "硬核证据/数据亮点2（22-52字）", "争议点或行业影响3（22-52字）"],\n'
        '  "why_it_matters": "作为新闻报道/视频选题的切入角度与看点（25-60字）",\n'
        '  "tags": ["标签1", "标签2", "标签3"]\n'
        "}"
    )

    user_prompt = (
        f"真实发布时间：{item.get('published_str')}（距今 {float(item.get('age_hours', 0)):.1f} 小时，严格在24h内）\n"
        f"发现渠道：{item.get('discovery_source_name')} ({item.get('discovery_url')})\n"
        f"溯源锁定的一手发源地：{item.get('origin_type')} -> {item.get('origin_url')}\n"
        f"实拍网页证据状态：{item.get('evidence_note')}\n"
        f"社区互动热度：{item.get('community_score', 0)}（评论 {item.get('comments', 0)}）\n"
        f"用户关注方向：{focus_keywords or 'AI 与科技硬核新闻'}\n"
        f"原标题：{item.get('title')}\n\n"
        f"【抓取到的当事人/名人/一线原话候选】：\n{quotes_block}\n\n"
        f"【一手页面正文摘录】：\n{str(item.get('full_excerpt') or item.get('snippet') or '')[:2600]}"
    )

    distilled: dict[str, Any] | None = None
    engine_used = "rule-fast"
    llm_error = ""

    for label, base_url, api_key, model in providers:
        try:
            res = _call_openai_compat(base_url, api_key, model, system_prompt, user_prompt)
            zh_title = str(res.get("zh_title") or "").strip()
            takeaways = [str(x).strip() for x in (res.get("takeaways") or []) if str(x).strip()][:3]
            if zh_title and takeaways:
                llm_sc = float(res.get("value_score") or 7.0)
                # 优先采用 Gemini Decision 2 校准价值分（70% 权重）+ 正文核验微调（30% 权重），彻底杜绝聊天模型好人卡通胀
                d2_sc = float(item.get("calibrated_value_score") or llm_sc)
                sc = round(min(9.8, max(1.0, d2_sc * 0.72 + llm_sc * 0.28)), 1)
                verdict = "头条重磅" if sc >= 8.7 else ("一手好料" if sc >= 7.3 else "常规动态")
                lead_q = quotes_raw[0] if quotes_raw else {}
                distilled = {
                    "zh_title": zh_title[:64],
                    "category": str(res.get("category") or "AI 一手动态").strip()[:16],
                    "value_score": sc,
                    "verdict": verdict,
                    "attention_tier": str(item.get("attention_tier") or "L2 行业知名标杆"),
                    "origin_summary": str(res.get("origin_summary") or item.get("origin_type") or "").strip()[:96],
                    "key_person": str(res.get("key_person") or lead_q.get("speaker") or "一手发布方").strip()[:64],
                    "key_person_role": str(res.get("key_person_role") or lead_q.get("role") or "").strip()[:72],
                    "quote_original": str(res.get("quote_original") or lead_q.get("quote_text") or "").strip()[:360],
                    "quote_zh": str(res.get("quote_zh") or "").strip()[:280],
                    "quote_url": str(lead_q.get("quote_url") or item.get("origin_url") or ""),
                    "takeaways": takeaways,
                    "why_it_matters": str(res.get("why_it_matters") or "").strip()[:140],
                    "tags": [str(t).strip()[:16] for t in (res.get("tags") or []) if str(t).strip()][:4],
                }
                engine_used = label
                break
        except Exception as e:
            llm_error = f"{label}: {str(e)[:90]}"

    if not distilled:
        distilled = _rule_fallback(item)
        lead_q = quotes_raw[0] if quotes_raw else {}
        distilled["quote_url"] = str(lead_q.get("quote_url") or item.get("origin_url") or "")

    score_val = float(distilled["value_score"])
    rejected_low_score = score_val < gate_score
    if rejected_low_score:
        # 记入已审去重表，下一分钟不再重复拉这条低分动态烧钱；并清理未入库的临时截图
        mark_candidate_seen(
            str(item.get("canon_url") or ""),
            str(item.get("title_hash") or ""),
            str(item.get("title") or ""),
            f"below_gate_{score_val:.1f}<{gate_score:.1f}",
        )
        if item.get("origin_url"):
            mark_candidate_seen(
                canonicalize_url(str(item["origin_url"])),
                str(item.get("title_hash") or ""),
                str(item.get("title") or ""),
                f"origin_below_gate_{score_val:.1f}",
            )
        for p_key in ("origin_screenshot_path", "secondary_evidence_path"):
            p_str = str(item.get(p_key) or "")
            if p_str and Path(p_str).is_file():
                try:
                    Path(p_str).unlink()
                    item[p_key] = ""
                except Exception:
                    pass

    return {
        "empty": False,
        "rejected_low_score": rejected_low_score,
        "gate_score": gate_score,
        "item": item,
        "distilled": distilled,
        "llm_engine": engine_used,
        "llm_note": llm_error,
        "existing_db_count": evidence_pack.get("existing_db_count", 0),
        "stats": evidence_pack.get("stats", {}),
    }
