"""Room 02 · AI 主编串联口播与人物原话引述（读取下挂『晨报主编口播口径仓』，输出完整主播串词与高亮字幕）。"""

from __future__ import annotations

import json
import os
import re
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
STYLE_CFG_PATH = ROOT_DIR / "config" / "editorial" / "editorial_style.json"
STYLE_BIBLE_PATH = ROOT_DIR / "config" / "editorial" / "EDITORIAL_BIBLE.md"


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
        if isinstance(obj, dict):
            return obj
    except Exception:
        pass
    m = re.search(r"\{[\s\S]*\}", s)
    if m:
        try:
            obj = json.loads(m.group(0))
            if isinstance(obj, dict):
                return obj
        except Exception:
            return None
    return None


def _ensure_highlight_braces(caption_zh: str, fallback_kw: str) -> str:
    txt = (caption_zh or "").strip()
    if "{" in txt and "}" in txt:
        return txt
    kw = (fallback_kw or "").strip()[:10]
    if kw and kw in txt:
        return txt.replace(kw, f"{{{kw}}}", 1)
    if len(txt) >= 10:
        mid = min(len(txt), 11)
        return f"{{{txt[:mid]}}}{txt[mid:]}"
    return f"{{{txt}}}" if txt else f"{{{kw}}}"


def _clean_banned(text: str, banned: list[str]) -> str:
    out = (text or "").strip()
    for phrase in banned:
        if phrase and phrase in out:
            out = out.replace(phrase, "")
    out = re.sub(r"[！!]{2,}", "。", out)
    return out.strip()


def _fallback_story_editorial(st: dict[str, Any], style_key: str) -> dict[str, Any]:
    zh_h = st["zh_headline"]
    facts = list(st.get("facts") or [])
    person = st.get("key_person") or ""
    role = st.get("key_person_role") or ""
    q_zh = st.get("quote_zh") or ""
    f0 = facts[0] if facts else zh_h
    f1 = facts[1] if len(facts) > 1 else ""
    f2 = facts[2] if len(facts) > 2 else ""

    who_str = f"{role} {person}".strip() if (role and person and person not in role) else (person or st["source_short"])
    quote_clause = ""
    if q_zh:
        q_short = q_zh.rstrip("。！？.!?")
        if len(q_short) > 48:
            q_short = q_short[:47].rstrip("，、 ") + "。"
        quote_clause = f"{who_str}指出，{q_short}。"

    if style_key == "insider_brief":
        speech = f"第{st['seq']}条，{f0.rstrip('。')}。{quote_clause or (f1.rstrip('。') + '。' if f1 else '')}"
    elif style_key == "deep_analyst":
        tail = f"{f1.rstrip('。')}。" if f1 else ""
        tail2 = f"{f2.rstrip('。')}。" if f2 else ""
        speech = f"来看第{st['seq']}条焦点：{f0.rstrip('。')}。{quote_clause}{tail}{tail2}"
    else:
        tail = f"{f2.rstrip('。')}。" if f2 else (f"{f1.rstrip('。')}。" if f1 else "")
        speech = f"{f0.rstrip('。')}。{quote_clause}{tail}"

    # 切出 4-7 字简短章节标题
    short_ch = re.sub(r"^[0-9\s·:：]+", "", zh_h)
    short_ch = re.split(r"[，,：:、]", short_ch)[0][:8]

    cap_main = _ensure_highlight_braces(zh_h[:28], short_ch[:6])
    cap_sub = (f"{who_str}：{q_zh[:26]}" if q_zh else (f1 or st["origin_summary"]))[:36]

    labels = ["核心进展", "关键表态", "行业影响"]
    pts: list[dict[str, str]] = []
    for i, ft in enumerate((facts[:3] or [zh_h])):
        pts.append({"label": labels[i] if i < len(labels) else f"要点 0{i+1}", "text": ft[:72]})

    specs = [
        {"label": "报道领域", "value": (st["category"] or "科技焦点")[:10], "desc": f"来源：{st['source_short'][:20]}"},
        {"label": "发布时间", "value": f"{st['age_hours']}h 前", "desc": f"站点：{st['source_host'][:22]}"},
        {"label": "关键人物", "value": (person or st["source_short"])[:12], "desc": (role or st["category"])[:24]},
        {"label": "消息形式", "value": "公开报道" if st.get("origin_screenshot_path") else "原文披露", "desc": st["source_host"][:24]},
    ]

    return {
        "seq": st["seq"],
        "short_chapter": short_ch,
        "display_headline": zh_h[:32],
        "speech": speech.strip(),
        "caption_zh": cap_main,
        "caption_sub": cap_sub,
        "three_points": pts,
        "key_specs": specs,
    }


def _call_llm_editor(
    stories: list[dict[str, Any]],
    date_label: str,
    episode_no: int,
    style_key: str,
    style_cfg: dict[str, Any],
) -> tuple[dict[str, Any] | None, str]:
    style_entry = (style_cfg.get("styles") or {}).get(style_key) or {}
    style_name = style_entry.get("name") or "干练早报主播"
    style_inst = style_entry.get("prompt_instruction") or ""
    lo_c, hi_c = (style_entry.get("target_chars_per_story") or [75, 115])[:2]
    banned = style_cfg.get("banned_phrases") or []

    compact_inputs = []
    for st in stories:
        compact_inputs.append({
            "seq": st["seq"],
            "headline": st["zh_headline"],
            "raw_title": st["raw_title"],
            "category": st["category"],
            "tier": st["tier_code"],
            "score": st["value_score"],
            "age_hours": st["age_hours"],
            "source": st["origin_summary"],
            "key_person": st["key_person"],
            "key_person_role": st["key_person_role"],
            "quote_zh": st["quote_zh"],
            "quote_original": st["quote_original"],
            "facts": st["facts"],
        })

    sys_prompt = (
        "你是《AI 晨报》总主编。请根据上游已核验的 24h 一手新闻证据包，撰写一整期连贯的晨报视频演播文稿 JSON。\n"
        f"当前口播口径：【{style_name}】{style_inst}\n"
        "硬性铁律：\n"
        "1. 严禁编造任何原文未出现的数字、金额、跑分或人物引语；所有数据必须 100% 忠于输入 facts 与 quote。\n"
        f"2. 每条新闻的口播稿 `speech` 控制在 {lo_c}~{hi_c} 个汉字，句式自然顺口适合真人朗读，且必须点名引述输入里的 `key_person`（及其身份）说了什么核心原话（若 key_person 为空则点名一手发布机构/记者）。不要机械重复『第一条、第二条』，可用自然串场词（如『先看算力焦点』『安全领域同样有重磅预警』『视线转向开源与产品侧』等）。\n"
        "3. 每条主字幕 `caption_zh` 18~28 字，必须且只能用一对英文花括号 `{关键词}` 圈出最核心的焦点词（例如：`英伟达被曝暂停对华出货 {L20 等四款 AI 芯片}`）；副字幕 `caption_sub` 20~34 字补充原话立场或关键影响。\n"
        "4. 为每条提炼：`short_chapter`（4~7字短章节名）、`display_headline`（16~28字报刊大标题，不截断）、`three_points`（3个 `{label, text}`，label 2~4字，text 18~36字）、`key_specs`（4个 `{label, value, desc}`，其中 value 必须是 2~9 字符的醒目短数字/短代号，如 `L20 等 4 款`、`350亿美元`、`8B 参数`、`80% 职业`、`0-Day`）。\n"
        f"5. 绝对禁止出现以下套话：{', '.join(banned)}。\n"
        "只输出严格合法的 JSON 对象，结构如下：\n"
        "{\n"
        '  "episode_title": "2026-12-16 AI 晨报｜...",\n'
        '  "lead_summary": "一句话报刊头版导语（28~46字）",\n'
        '  "opener_speech": "主播开场白（45~75字，点出日期、条数与三大看点）",\n'
        '  "agenda_groups": [\n'
        '    {"title": "4~6字板块名", "story_seqs": [1, 2]}\n'
        "  ],\n"
        '  "agenda_speech": "议程串词（30~50字）",\n'
        '  "closing_speech": "主播收尾结语（35~55字）",\n'
        '  "items": [\n'
        "    {\n"
        '      "seq": 1,\n'
        '      "short_chapter": "英伟达停供",\n'
        '      "display_headline": "...",\n'
        '      "speech": "...",\n'
        '      "caption_zh": "...{焦点词}...",\n'
        '      "caption_sub": "...",\n'
        '      "three_points": [{"label": "起因", "text": "..."}, {"label": "交锋", "text": "..."}, {"label": "影响", "text": "..."}],\n'
        '      "key_specs": [{"label": "...", "value": "...", "desc": "..."}]\n'
        "    }\n"
        "  ]\n"
        "}"
    )
    user_payload = json.dumps(
        {"date_label": date_label, "episode_no": episode_no, "stories": compact_inputs},
        ensure_ascii=False,
    )

    ds_key = _read_env_or_hkcu("DEEPSEEK_API_KEY")
    if ds_key:
        try:
            resp = requests.post(
                "https://api.deepseek.com/chat/completions",
                headers={"Authorization": f"Bearer {ds_key}", "Content-Type": "application/json"},
                json={
                    "model": "deepseek-chat",
                    "temperature": 0.35,
                    "response_format": {"type": "json_object"},
                    "messages": [
                        {"role": "system", "content": sys_prompt},
                        {"role": "user", "content": user_payload},
                    ],
                },
                timeout=50,
            )
            if resp.status_code == 200:
                content = ((resp.json().get("choices") or [{}])[0].get("message") or {}).get("content") or ""
                parsed = _extract_json_obj(content)
                if parsed and isinstance(parsed.get("items"), list) and len(parsed["items"]) >= len(stories):
                    return (parsed, "deepseek-chat")
        except Exception:
            pass

    gm_key = _read_env_or_hkcu("GEMINI_API_KEY")
    if gm_key:
        try:
            resp = requests.post(
                "https://generativelanguage.googleapis.com/v1beta/models/gemini-flash-latest:generateContent",
                headers={"x-goog-api-key": gm_key, "Content-Type": "application/json"},
                json={
                    "systemInstruction": {"parts": [{"text": sys_prompt}]},
                    "contents": [{"parts": [{"text": user_payload}]}],
                    "generationConfig": {"temperature": 0.35, "responseMimeType": "application/json"},
                },
                timeout=50,
            )
            if resp.status_code == 200:
                cands = resp.json().get("candidates") or []
                parts = ((cands[0].get("content") or {}).get("parts") or []) if cands else []
                txt = "".join(str(p.get("text") or "") for p in parts)
                parsed = _extract_json_obj(txt)
                if parsed and isinstance(parsed.get("items"), list) and len(parsed["items"]) >= len(stories):
                    return (parsed, "gemini-flash-latest")
        except Exception:
            pass

    return (None, "rule-editorial-fallback")


def compose_editorial_script(
    selection: dict[str, Any],
    editorial_style: str = "crisp_anchor",
) -> dict[str, Any]:
    """读取『晨报主编口播口径仓』，把入选新闻证据包串联为点名引述原话的演播口播稿与双行高亮字幕。"""
    style_cfg: dict[str, Any] = {}
    if STYLE_CFG_PATH.is_file():
        style_cfg = json.loads(STYLE_CFG_PATH.read_text(encoding="utf-8"))
    banned = list(style_cfg.get("banned_phrases") or [])
    styles_map = style_cfg.get("styles") or {}
    style_key = editorial_style if editorial_style in styles_map else "crisp_anchor"
    style_label = (styles_map.get(style_key) or {}).get("name") or "干练早报主播"

    stories: list[dict[str, Any]] = list(selection.get("stories") or [])
    date_label = str(selection.get("date_label") or "")
    episode_no = int(selection.get("episode_no") or 1)

    llm_doc, engine_used = _call_llm_editor(stories, date_label, episode_no, style_key, style_cfg)

    llm_by_seq: dict[int, dict[str, Any]] = {}
    if llm_doc and isinstance(llm_doc.get("items"), list):
        for idx, it in enumerate(llm_doc["items"], 1):
            if isinstance(it, dict):
                seq_k = int(it.get("seq") or idx)
                llm_by_seq[seq_k] = it

    enriched_stories: list[dict[str, Any]] = []
    script_preview: list[dict[str, Any]] = []
    quote_cited_cnt = 0

    for st in stories:
        fb = _fallback_story_editorial(st, style_key)
        ov = llm_by_seq.get(int(st["seq"])) or {}

        short_ch = _clean_banned(str(ov.get("short_chapter") or fb["short_chapter"]), banned)[:14] or fb["short_chapter"]
        disp_hl = _clean_banned(str(ov.get("display_headline") or fb["display_headline"]), banned) or fb["display_headline"]
        speech = _clean_banned(str(ov.get("speech") or fb["speech"]), banned) or fb["speech"]
        cap_zh = _ensure_highlight_braces(
            _clean_banned(str(ov.get("caption_zh") or fb["caption_zh"]), banned),
            short_ch[:6],
        )
        cap_sub = _clean_banned(str(ov.get("caption_sub") or fb["caption_sub"]), banned) or fb["caption_sub"]

        pts_raw = ov.get("three_points")
        pts: list[dict[str, str]] = []
        if isinstance(pts_raw, list):
            for p in pts_raw[:3]:
                if isinstance(p, dict) and (p.get("label") or p.get("text")):
                    pts.append({
                        "label": str(p.get("label") or "核查要点")[:12],
                        "text": _clean_banned(str(p.get("text") or ""), banned)[:96],
                    })
        if len(pts) < 2:
            pts = fb["three_points"]

        specs_raw = ov.get("key_specs")
        specs: list[dict[str, str]] = []
        if isinstance(specs_raw, list):
            for sp in specs_raw[:4]:
                if isinstance(sp, dict) and sp.get("value"):
                    specs.append({
                        "label": str(sp.get("label") or "核心指标")[:12],
                        "value": str(sp.get("value") or "")[:14],
                        "desc": _clean_banned(str(sp.get("desc") or ""), banned)[:40],
                    })
        if len(specs) < 4:
            specs = (specs + fb["key_specs"])[:4]

        if st.get("key_person") or st.get("quote_zh") or st.get("quote_original"):
            quote_cited_cnt += 1

        merged = {
            **st,
            "short_chapter": short_ch,
            "display_headline": disp_hl,
            "speech": speech,
            "caption_zh": cap_zh,
            "caption_sub": cap_sub,
            "three_points": pts,
            "key_specs": specs,
        }
        enriched_stories.append(merged)
        script_preview.append({
            "镜序": f"第 {st['seq']:02d} 条 · {short_ch}",
            "报刊标题": disp_hl,
            "一手原话核对": (
                f"{st['key_person']}{f'（{st['key_person_role']}）' if st.get('key_person_role') else ''}：“{(st['quote_zh'] or st['quote_original'])[:64]}”"
                if (st.get("quote_zh") or st.get("quote_original"))
                else st["origin_summary"]
            ),
            "主播口播串词": speech,
            "双行高亮字幕": f"{cap_zh}  ｜  {cap_sub}",
        })

    top_cats = list(dict.fromkeys(s["category"] for s in enriched_stories if s.get("category")))[:3]
    focus_str = "、".join(top_cats) or "前沿模型、算力监管与安全攻防"
    top_hl_short = enriched_stories[0]["short_chapter"] if enriched_stories else "前沿速览"

    episode_title = _clean_banned(
        str((llm_doc or {}).get("episode_title") or f"{date_label} AI 晨报｜{top_hl_short}等 {len(enriched_stories)} 条科技动态"),
        banned,
    )
    lead_summary = _clean_banned(
        str((llm_doc or {}).get("lead_summary") or f"今日精选 {len(enriched_stories)} 条 AI 与科技前沿动态，聚焦 {focus_str}。"),
        banned,
    )
    opener_speech = _clean_banned(
        str(
            (llm_doc or {}).get("opener_speech")
            or f"早上好，欢迎收看 {date_label} AI 晨报。今天为您梳理 {len(enriched_stories)} 条重点科技动态，聚焦{focus_str}。"
        ),
        banned,
    )
    agenda_groups = (llm_doc or {}).get("agenda_groups")
    if not isinstance(agenda_groups, list) or not agenda_groups:
        n = len(enriched_stories)
        agenda_groups = []
        buckets: list[list[dict[str, Any]]] = [[], [], []]
        for idx_s, s_obj in enumerate(enriched_stories):
            buckets[min(2, (idx_s * 3) // max(1, n))].append(s_obj)
        for bi, b_list in enumerate(buckets):
            if b_list:
                b_cats = list(dict.fromkeys(x["category"] for x in b_list if x.get("category")))
                agenda_groups.append({
                    "title": (" · ".join(b_cats[:2]))[:10] or f"焦点主线 0{bi+1}",
                    "story_seqs": [x["seq"] for x in b_list],
                })

    p_titles = "、".join(str(g.get("title") or "") for g in agenda_groups if isinstance(g, dict) and g.get("title"))
    agenda_speech = _clean_banned(
        str((llm_doc or {}).get("agenda_speech") or f"今日 {len(enriched_stories)} 条重点动态，按{p_titles}依次展开。"),
        banned,
    )
    closing_speech = _clean_banned(
        str(
            (llm_doc or {}).get("closing_speech")
            or f"以上就是今日 {len(enriched_stories)} 条 AI 晨报的全部内容，感谢收看，我们下期见。"
        ),
        banned,
    )

    return {
        "editorial_summary": (
            f"第 {episode_no:02d} 期主编写稿完成（口径：{style_label} · 写稿引擎：{engine_used} · "
            f"共 {len(enriched_stories)} 条新闻口播 + {quote_cited_cnt} 处人物原话点名引述）"
        ),
        "episode_title": episode_title,
        "opener_speech": opener_speech,
        "script_preview": script_preview,
        "closing_speech": closing_speech,
        "brand_name": style_cfg.get("brand_name") or "AI 晨报",
        "brand_en": style_cfg.get("brand_en") or "MORNING TECH BRIEFING",
        "date_label": date_label,
        "episode_no": episode_no,
        "episode_tag": selection.get("episode_tag") or f"{date_label} 第{episode_no:02d}期",
        "style_key": style_key,
        "style_label": style_label,
        "script_engine": engine_used,
        "lead_summary": lead_summary,
        "agenda_groups": agenda_groups,
        "agenda_speech": agenda_speech,
        "commit_ledger": bool(selection.get("commit_ledger", True)),
        "pick_mode": selection.get("pick_mode") or "unbroadcast_top",
        "db_path": selection.get("db_path") or "",
        "stories": enriched_stories,
    }
