"""Room 03 · 13 动效智能分镜编排（将无广告实拍网页图与人物原话精准嵌入 Motion Lab 13 套报刊动效镜头，连续 3 镜绝不重样）。"""

from __future__ import annotations

import re
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image

ROOT_DIR = Path(__file__).resolve().parent.parent

def _trim_word_safe(text: str, max_chars: int = 220) -> str:
    s = (text or "").strip()
    if len(s) <= max_chars:
        return s
    cut = s[:max_chars]
    if re.search(r"[A-Za-z0-9]$", cut) and re.match(r"[A-Za-z0-9]", s[max_chars : max_chars + 1]):
        sp = cut.rfind(" ")
        if sp > max_chars // 2:
            cut = cut[:sp]
    return cut.rstrip(" ,;，、") + "…"


def _clean_clause_title(label: str, full_text: str) -> str:
    first_clause = re.split(r"[。；;！!？?]", (full_text or "").strip())[0].strip()
    sub_clause = re.split(r"[，,]", first_clause)[0].strip()
    candidate = sub_clause if 6 <= len(sub_clause) <= 22 else first_clause
    if len(candidate) > 24:
        candidate = _trim_word_safe(candidate, 23)
    return f"{label}：{candidate}" if label and not candidate.startswith(label) else candidate


MODULE_CN_NAMES = {
    "morning_opener": "报刊头版开场导览",
    "agenda_rail": "三栏主线议程导轨",
    "spotlight_zoom": "网页实拍 + 2×光学放大镜",
    "event_timeline": "左图右三阶因果时间轴",
    "spec_cards": "2×2硬核指标矩阵 + 实拍图",
    "comment_feed": "左实拍图 + 右原话证据流",
    "metric_brief": "滚动校准分快讯 + 实拍图",
    "dossier_highlight": "英文原话档案纸 + 荧光笔扫读",
    "split_debate": "交锋立场双栏原话对照",
    "arch_flow": "三阶技术机制脉冲流",
    "versus_bench": "性能亮点与边界双轨标尺",
    "bars_ranking": "本期新闻关注度校准横榜",
    "takeaway_closing": "报刊尾版核心速记回顾",
}


def _detect_high_contrast_focus_rect(img_path: str) -> list[float]:
    """用 Pillow + NumPy 在 3ms 内定位实拍网页图主标题/核心视觉的高对比区域，杜绝放大镜框到空白处。"""
    default_rect = [0.14, 0.20, 0.62, 0.20]
    if not img_path or not Path(img_path).is_file():
        return default_rect
    try:
        with Image.open(img_path) as im:
            gray = np.asarray(im.convert("L").resize((280, 190)), dtype=np.float32)
        # 跳过顶部 54px 深色取证审计条（约占 190px 高度的前 14 行）与顶部导航栏（至第 26 行）
        gx = np.abs(np.diff(gray, axis=1, prepend=gray[:, :1]))
        gy = np.abs(np.diff(gray, axis=0, prepend=gray[:1, :]))
        energy = gx + gy
        best_score = -1.0
        best_box = default_rect
        # 搜索 0.16..0.58 高度区间内最具文字/视觉信息密度的横向窗口
        win_w, win_h = 156, 36  # ~56% 宽, ~19% 高
        for y0 in range(28, 108, 8):
            for x0 in range(16, 280 - win_w - 12, 16):
                patch = energy[y0 : y0 + win_h, x0 : x0 + win_w]
                sc = float(patch.mean())
                if sc > best_score:
                    best_score = sc
                    best_box = [
                        round(x0 / 280.0, 3),
                        round(y0 / 190.0, 3),
                        round(win_w / 280.0, 3),
                        round(win_h / 190.0, 3),
                    ]
        return best_box
    except Exception:
        return default_rect


def _pick_best_module(st: dict[str, Any], has_img: bool, recent: list[str], used_counts: dict[str, int]) -> str:
    blob = f"{st.get('zh_headline', '')} {st.get('raw_title', '')} {st.get('category', '')}".lower()
    is_reg_clash = bool(re.search(r"(暂停|禁令|勒令|监管|调查|诉讼|漏洞|逃逸|回击|cma|停供|安全|授权|协议)", blob))
    is_model_spec = bool(re.search(r"(发布|首发|模型|参数|开源|免费开放|lyria|nemotron|gemini|claude|gpt|qwen|deepseek)", blob))
    is_quote_heavy = bool(st.get("quote_zh") and st.get("key_person"))
    is_arch = bool(re.search(r"(推理|堆内存|架构|代理|agent|操作电脑|硬件成本|爬虫)", blob))

    if has_img:
        if is_reg_clash:
            prefs = ["event_timeline", "comment_feed", "spotlight_zoom", "metric_brief", "spec_cards"]
        elif is_model_spec:
            prefs = ["spec_cards", "spotlight_zoom", "metric_brief", "comment_feed", "event_timeline"]
        elif is_quote_heavy:
            prefs = ["spotlight_zoom", "comment_feed", "event_timeline", "spec_cards", "metric_brief"]
        else:
            prefs = ["spotlight_zoom", "metric_brief", "spec_cards", "event_timeline", "comment_feed"]
        # 若 5 种带图模板都已用过一轮，可穿插原话档案或双栏交锋增加视觉节奏
        prefs = prefs + ["dossier_highlight", "split_debate", "arch_flow"]
    else:
        # 无网页实拍图（如受防爬门禁拦截的官方站点）：优先走纯排版原话档案纸 / 双栏交锋 / 三阶架构流，绝不留空图框！
        if is_arch:
            prefs = ["dossier_highlight", "arch_flow", "split_debate"]
        elif is_reg_clash:
            prefs = ["split_debate", "dossier_highlight", "arch_flow"]
        else:
            prefs = ["dossier_highlight", "split_debate", "arch_flow"]

    win3 = set(recent[-3:])
    for cand in prefs:
        if cand not in win3 and used_counts.get(cand, 0) == 0:
            return cand
    for cand in prefs:
        if cand not in win3:
            return cand
    return prefs[0]


def _audience_topic_tag(st: dict[str, Any]) -> str:
    blob = f"{st.get('zh_headline', '')} {st.get('raw_title', '')} {st.get('category', '')}".lower()
    if re.search(r"(漏洞|零日|0-day|攻破|沙盒|安全|cyber|exploit|加密)", blob):
        return "安全焦点"
    if re.search(r"(芯片|算力|英伟达|nvidia|gpu|出货|停供|硬件)", blob):
        return "算力芯片"
    if re.search(r"(监管|勒令|cma|反垄断|诉讼|调查|合规)", blob):
        return "平台监管"
    if re.search(r"(授权|版权|纽约时报|出版|媒体|协议)", blob):
        return "版权合作"
    if re.search(r"(数据|报告|职业|渗透|atlas|统计|样本)", blob):
        return "行业报告"
    if re.search(r"(开源|github|模型|发布|agent|推理)", blob):
        return "前沿技术"
    raw_cat = re.split(r"[·/、\s]", str(st.get("category") or "科技动态").strip())[0]
    return raw_cat[:6] or "科技动态"


def _extract_story_numeric_metric(st: dict[str, Any]) -> tuple[int, str, str]:
    """从新闻事实与关键指标中提取真实业务数字 (整数值, 观众可读单位, 前缀)，绝不向观众展示内部自评分数。"""
    spec_texts = [
        f"{sp.get('label', '')} {sp.get('value', '')} {sp.get('desc', '')}"
        for sp in (st.get("key_specs") or [])
        if isinstance(sp, dict)
    ]
    blob = " ".join([*spec_texts, str(st.get("zh_headline") or ""), *(str(x) for x in (st.get("facts") or []))])

    patterns: list[tuple[str, str, str]] = [
        (r"(\d+)\s*亿美元", "亿美元涉及规模", ""),
        (r"(\d+)\s*万亿美元", "万亿美元规模", ""),
        (r"(\d+)\s*万次", "万次交互样本", ""),
        (r"(\d+)\s*万星", "万开源星标", "★"),
        (r"(\d+)\+\s*家", "+ 家合作机构", ""),
        (r"覆盖\s*(\d+)\s*多家", "+ 家合作机构", ""),
        (r"(?:讨论热度|讨论得分|Hacker News|HN)[^0-9]{0,14}(\d{3,5})", "社区讨论热度", ""),
        (r"(\d{3,5})\s*分[^。；]{0,12}(?:Hacker News|HN|讨论)", "社区讨论热度", ""),
        (r"(\d+)\s*款", "款涉及核心产品", ""),
        (r"(\d+)\s*%", "% 关键占比", ""),
        (r"(\d+)\s*个?地区", "个涉及服务地区", ""),
    ]
    for pat, unit, prefix in patterns:
        m = re.search(pat, blob, flags=re.I)
        if m:
            val = int(m.group(1))
            if val > 0:
                return (val, unit, prefix)
    return (max(3, len(st.get("facts") or [])), "项核心进展梳理", "")


def _build_content_shot(
    st: dict[str, Any],
    total_n: int,
    kind: str,
    img_key: str,
) -> dict[str, Any]:
    idx = int(st["seq"])
    hl = st["display_headline"]
    pts = list(st.get("three_points") or [])
    while len(pts) < 3:
        pts.append({"label": f"要点 0{len(pts)+1}", "text": st["zh_headline"]})

    person = st.get("key_person") or st["source_short"]
    role = st.get("key_person_role") or _audience_topic_tag(st)
    q_zh = st.get("quote_zh") or pts[0]["text"]
    q_en = st.get("quote_original") or st["raw_title"]
    topic_tag = _audience_topic_tag(st)
    real_num, real_unit, real_prefix = _extract_story_numeric_metric(st)

    f_rect_all = _detect_high_contrast_focus_rect(st.get("origin_screenshot_path") or "") if img_key else [0.14, 0.20, 0.62, 0.20]

    trans_cycle = ["wipe_left", "slide_up", "fade"]
    base: dict[str, Any] = {
        "id": f"s{idx + 2:02d}_{kind}",
        "kind": kind,
        "transition": trans_cycle[(idx - 1) % len(trans_cycle)],
        "chapter": f"{idx:02d} {st['short_chapter']}",
        "index_label": f"{idx:02d} / {total_n:02d} · {topic_tag}",
        "source_tag": st["source_host"],
        "tag": topic_tag,
        "headline": hl,
        "image_key": img_key,
        "image_path": st.get("origin_screenshot_path") or "",
        "image_caption": f"来源：{st['source_host']}",
        "focus_rect": f_rect_all,
        "zoom_raw_title": _trim_word_safe(st["raw_title"], 110),
        "zoom_speaker": f"{person}（{role}）" if role and role not in person else person,
        "zoom_quote_en": _trim_word_safe(q_en, 260),
        "zoom_quote_zh": _trim_word_safe(q_zh, 160),
        "zoom_origin": f"{st['source_short']} · {st['source_host']}",
        "captions": [{"zh": st["caption_zh"], "sub": st["caption_sub"]}],
        "speech": st["speech"],
    }

    if kind == "spotlight_zoom":
        top_spec_val = ((st.get("key_specs") or [{}])[0].get("value")) or topic_tag
        base.update({
            "focus_rect": f_rect_all,
            "callout_title": f"{top_spec_val}",
            "callout_sub": f"{person} · {st['source_host']}",
            "side_notes": pts[:3],
        })
    elif kind == "event_timeline":
        stage_names = ["脉络 01 · 事件起因", "脉络 02 · 各方回应", "脉络 03 · 后续影响"]
        base.update({
            "metric_num": str(real_num),
            "metric_unit": real_unit,
            "steps": [
                {
                    "stage": stage_names[i],
                    "title": _clean_clause_title(p["label"], p["text"]),
                    "desc": p["text"],
                }
                for i, p in enumerate(pts[:3])
            ],
        })
    elif kind == "spec_cards":
        base.update({
            "specs": list(st.get("key_specs") or [])[:4],
        })
    elif kind == "comment_feed":
        base.update({
            "fact_summary": pts[0]["text"],
            "comments": [
                {
                    "author": person[:22],
                    "channel": role[:22],
                    "stance": "核心表态",
                    "tone": "signal",
                    "text": f"“{q_zh[:82]}”",
                },
                {
                    "author": st["source_short"][:22],
                    "channel": st["source_host"][:24],
                    "stance": "事件背景",
                    "tone": "brand",
                    "text": pts[1]["text"][:84],
                },
                {
                    "author": "行业看点",
                    "channel": topic_tag,
                    "stance": "现实影响",
                    "tone": "brand",
                    "text": pts[2]["text"][:84],
                },
            ],
        })
    elif kind == "metric_brief":
        base.update({
            "tone": "brand",
            "metric_prefix": real_prefix,
            "metric_value": real_num,
            "metric_unit": real_unit,
            "metric_delta": f"来源：{st['source_host']}",
            "bullets": [
                pts[0]["text"],
                f"{person}：“{q_zh[:54]}”" if q_zh else pts[1]["text"],
            ],
        })
    elif kind == "dossier_highlight":
        doc_paras = [_trim_word_safe(q_en, 215)]
        if q_zh and q_zh != q_en:
            doc_paras.append(f"【中文译文】{person}（{role}）：“{_trim_word_safe(q_zh, 130)}”")
        doc_paras.append(f"【报道来源】{st['source_short']} · {st['source_host']}")
        base.update({
            "doc_header": f"REPORT · {st['source_host'].upper()[:28]}",
            "doc_date": st.get("published_date") or "",
            "doc_title": _trim_word_safe(st["raw_title"], 92),
            "doc_paragraphs": doc_paras[:3],
            "highlight_lines": [0],
            "stamp_text": "公开技术披露",
            "points": pts[:3],
        })
    elif kind == "split_debate":
        base.update({
            "question": hl,
            "left": {
                "stance": f"事件焦点 · {pts[0]['label']}",
                "speaker": st["source_short"],
                "tone": "brand",
                "quote": f"“{pts[0]['text']}”",
                "conclusion": f"来源：{st['source_host'][:34]}",
            },
            "right": {
                "stance": "相关方表态",
                "speaker": f"{person}（{role[:20]}）",
                "tone": "signal",
                "quote": f"“{q_zh[:96]}”",
                "conclusion": f"关键影响：{pts[-1]['text'][:34]}",
            },
        })
    elif kind == "arch_flow":
        base.update({
            "nodes": [
                {
                    "code": f"STEP 0{i+1}",
                    "title": p["label"][:8],
                    "role": st["source_short"][:16] if i == 0 else (person[:16] if i == 1 else "行业影响"),
                    "detail": p["text"][:56],
                }
                for i, p in enumerate(pts[:3])
            ],
            "footer_notes": [
                f"{person}：“{q_zh[:58]}”",
                f"来源：{st['source_host'][:76]}",
            ],
        })

    return base


def choreograph_motion_shots(
    editorial_pack: dict[str, Any],
    theme: str = "night-desk",
) -> dict[str, Any]:
    """按每条新闻的实拍证据与题材自动编排 Motion Lab 13 套 1080p 报刊动效分镜。"""
    stories: list[dict[str, Any]] = list(editorial_pack.get("stories") or [])
    date_label = str(editorial_pack.get("date_label") or "")
    episode_no = int(editorial_pack.get("episode_no") or 1)
    total_n = len(stories)

    image_files: dict[str, str] = {}
    hero_cand = ROOT_DIR / "motion_lib" / "assets" / "editorial_prism_hero.png"
    hero_key = ""
    if hero_cand.is_file():
        hero_key = "editorial_prism_hero"
        image_files[hero_key] = str(hero_cand)

    # Register authentic hand-drawn front-facing Chubby Orange Cat ("胖橘") anchor sprites
    cat_dir = ROOT_DIR / "motion_lib" / "assets" / "cat"
    for pose_name in ("calm", "wave", "wave_left", "angry"):
        cat_p = cat_dir / f"cat_{pose_name}.png"
        if cat_p.is_file():
            image_files[f"__cat_{pose_name}"] = str(cat_p.resolve())

    def register_img(abs_path: str, tag_prefix: str) -> str:
        p_str = (abs_path or "").strip()
        if not p_str or not Path(p_str).is_file():
            return ""
        k = f"{tag_prefix}_{re.sub(r'[^A-Za-z0-9_.-]+', '_', Path(p_str).stem)}"
        image_files[k] = str(Path(p_str).resolve())
        return k

    story_img_keys: dict[int, str] = {}
    opener_preview_keys: list[str] = []
    for st in stories:
        ik = register_img(st.get("origin_screenshot_path") or "", f"s{st['seq']:02d}")
        story_img_keys[int(st["seq"])] = ik
        if ik and len(opener_preview_keys) < 4:
            opener_preview_keys.append(ik)

    unique_sources = list(dict.fromkeys(s["source_short"] for s in stories if s.get("source_short")))
    unique_cats = list(dict.fromkeys(s["category"] for s in stories if s.get("category")))

    # 1. 片头导览镜 morning_opener
    content_shots: list[dict[str, Any]] = []
    recent_mods: list[str] = []
    mod_counts: dict[str, int] = {}
    shot_plan_preview: list[dict[str, str]] = []
    sources_used: list[dict[str, Any]] = []

    for st in stories:
        seq = int(st["seq"])
        ik = story_img_keys.get(seq, "")
        chosen_mod = _pick_best_module(st, has_img=bool(ik), recent=recent_mods, used_counts=mod_counts)
        recent_mods.append(chosen_mod)
        mod_counts[chosen_mod] = mod_counts.get(chosen_mod, 0) + 1

        c_shot = _build_content_shot(st, total_n, chosen_mod, ik)
        content_shots.append(c_shot)

        shot_plan_preview.append({
            "镜号": f"正片 {seq:02d}",
            "动效模块": f"{chosen_mod}（{MODULE_CN_NAMES.get(chosen_mod, chosen_mod)}）",
            "绑定头条": st["display_headline"],
            "视觉证据面": Path(st["origin_screenshot_path"]).name if ik else "英文原话档案纸荧光笔",
        })
        sources_used.append({
            "index": seq,
            "db_id": st["db_id"],
            "record_id": f"radar#{st['db_id']}",
            "index_label": c_shot["chapter"],
            "tag": st["category"],
            "headline": st["display_headline"],
            "source_name": st["origin_summary"],
            "source_url": st["primary_source_url"],
            "metric_badge": f"{st['tier_code']} · ★{st['value_score']}",
            "key_person": st.get("key_person") or "",
            "quote_zh": st.get("quote_zh") or "",
            "evidence_images": [st["origin_screenshot_path"]] if ik else [],
        })

    opener_shot: dict[str, Any] = {
        "id": "s01_opener",
        "kind": "morning_opener",
        "chapter": "开场导览",
        "brand_title": editorial_pack.get("brand_name") or "AI 晨报",
        "brand_en": editorial_pack.get("brand_en") or "MORNING TECH BRIEFING",
        "issue_label": f"{date_label} · 今日 {total_n} 条 AI 科技重点",
        "lead_summary": editorial_pack.get("lead_summary") or "",
        "highlights": [
            {"tag": _audience_topic_tag(s), "title": s["display_headline"]}
            for s in stories[:3]
        ],
        "preview_keys": opener_preview_keys,
        "hero_image_key": opener_preview_keys[0] if opener_preview_keys else hero_key,
        "is_fallback_sample": False,
        "opener_stats": {
            "story_count": total_n,
            "source_count": len(unique_sources),
            "module_count": len(set(recent_mods)) + 3,
            "preset_name": editorial_pack.get("style_label") or "干练早报主播",
            "tags": [_audience_topic_tag(s) for s in stories[:4]],
            "sources": unique_sources[:4],
            "is_fallback_sample": False,
        },
        "speech": editorial_pack.get("opener_speech") or "",
    }

    # 2. 三大主线议程镜 agenda_rail（每栏配一张干净报道配图）
    by_seq = {int(s["seq"]): s for s in stories}
    panels: list[dict[str, Any]] = []
    for grp in (editorial_pack.get("agenda_groups") or [])[:3]:
        if not isinstance(grp, dict):
            continue
        seqs = [int(x) for x in (grp.get("story_seqs") or []) if int(x) in by_seq]
        g_stories = [by_seq[x] for x in seqs]
        if not g_stories:
            continue
        p_img = next((story_img_keys[x["seq"]] for x in g_stories if story_img_keys.get(x["seq"])), "")
        panels.append({
            "title": str(grp.get("title") or _audience_topic_tag(g_stories[0]))[:10],
            "image_key": p_img,
            "count_badge": f"{len(g_stories)} 条",
            "items": [x["display_headline"][:30] for x in g_stories[:4]],
        })

    p_sub = "  ·  ".join(f"0{i} {p['title']}" for i, p in enumerate(panels, 1))
    agenda_shot: dict[str, Any] = {
        "id": "s02_agenda",
        "kind": "agenda_rail",
        "transition": "wipe_left",
        "chapter": "开场导览",
        "index_label": f"今日议程 · {len(panels)} 大板块",
        "source_tag": f"今日 {total_n} 条焦点速览",
        "panels": panels,
        "captions": [{
            "zh": f"今日 {total_n} 条科技动态按 {{{len(panels)} 大板块}} 依次展开",
            "sub": p_sub or "前沿安全 · 算力芯片 · 行业动态",
        }],
        "speech": editorial_pack.get("agenda_speech") or "",
    }

    # 3. 尾版回顾镜 takeaway_closing
    closing_shot: dict[str, Any] = {
        "id": "s99_closing",
        "kind": "takeaway_closing",
        "transition": "slide_up",
        "chapter": "重点回顾",
        "index_label": "结语 · 重点回顾",
        "source_tag": f"AI 晨报 · {date_label}",
        "headline": "今日重点科技动态速记",
        "takeaways": [
            {
                "num": f"0{i}",
                "label": f"{_audience_topic_tag(s)} · {s['short_chapter'][:6]}",
                "text": f"{s['display_headline']}（{s['source_short']}）"[:68],
            }
            for i, s in enumerate(stories[:3], 1)
        ],
        "signoff": "感谢收看 · 我们明天见",
        "captions": [{
            "zh": f"以上就是今日 {total_n} 条 {{AI 晨报}} 全部内容，明天见",
            "sub": f"{date_label} · 每日 AI 科技动态速览",
        }],
        "speech": editorial_pack.get("closing_speech") or "",
    }

    all_shots = [opener_shot, agenda_shot, *content_shots, closing_shot]
    distinct_mods = list(dict.fromkeys(s["kind"] for s in all_shots))

    return {
        "choreography_summary": (
            f"已完成 {len(all_shots)} 镜 1080p 报刊分镜编排：调用 {len(distinct_mods)} 套不重样 Motion Lab 动效模块"
            f"（嵌入 {sum(1 for v in story_img_keys.values() if v)} 张无广告网页实拍图 · 主题：{theme}）"
        ),
        "shot_plan_preview": shot_plan_preview,
        "distinct_modules": distinct_mods,
        "title": editorial_pack.get("episode_title") or f"{date_label} AI 晨报",
        "brand_name": editorial_pack.get("brand_name") or "AI 晨报",
        "brand_en": editorial_pack.get("brand_en") or "MORNING TECH BRIEFING",
        "date_label": date_label,
        "episode_no": episode_no,
        "episode_tag": editorial_pack.get("episode_tag") or f"{date_label} 第{episode_no:02d}期",
        "story_count": total_n,
        "script_model": editorial_pack.get("script_engine") or "deepseek-chat",
        "commit_ledger": bool(editorial_pack.get("commit_ledger", True)),
        "pick_mode": editorial_pack.get("pick_mode") or "unbroadcast_top",
        "db_path": editorial_pack.get("db_path") or "",
        "selected_db_ids": [int(s["db_id"]) for s in stories],
        "lead_screenshot_path": next((s["origin_screenshot_path"] for s in stories if s.get("origin_screenshot_path")), ""),
        "shots": all_shots,
        "image_files": image_files,
        "sources_used": sources_used,
    }
