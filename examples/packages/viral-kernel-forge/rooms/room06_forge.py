"""Room 06 · 爆款作品『选题逻辑 + 视听做法』深度拆解 & Code-to-Video / 强设定剧高流量复刻施工引擎。

双阶段工艺：
1. 视觉冷读（VT Gemini 3.8 Flash 多模态看 9 宫格真实分镜图，仅 ~258 图片 Token）：不猜不编，直接看清原片的真实画面工艺（几何图解 / 火柴人 / 3D木偶 / 漫画分镜 / HUD状态栏 / 配色与字幕排版）；
2. 逆向施工（VT DeepSeek V4.1 Flash / Gemini 3.8 Flash）：彻底拆透人家的【高流量选题切口】与【逐幕视听做法】，并转化为我方可上机量产的 `Code-to-Video frame(t) 代码画面原语规格`（或人生副本强设定剧规格）及 3 份高流量复刻施工单。
"""

from __future__ import annotations

import base64
import json
import os
import re
from pathlib import Path
from typing import Any

import requests

from rooms.probe_bridge import probe_post
from rooms.room02_redline import mark_candidate_seen

FLUFF_PHRASES = ("引发情感共鸣", "注意节奏紧凑", "语言生动有趣", "吸引观众眼球", "引起读者深思")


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


def _cold_read_storyboard_craft(shot_path_str: str, is_flow_video: bool = False) -> str:
    """用 VT Gemini 3.8 Flash 直接看 9 宫格真实分镜雪碧图，客观还原原片的画面制作做法与分镜运镜链。"""
    if not shot_path_str:
        return "（无分镜雪碧图，依据文稿与题材结构逆向推演画面做法）"
    p = Path(shot_path_str)
    if not p.is_file():
        return "（无分镜雪碧图）"
    try:
        b64 = base64.b64encode(p.read_bytes()).decode("ascii")
        if is_flow_video:
            prompt = (
                "这是一部高流量 AI 生成视频作品的全片 9 宫格真实时间轴抽帧板。请作为 AI 影视逆向导演『冷读』输出（250字以内紧凑给出）：\n"
                "1. 【AI视觉材质与光影圣经】：画风是什么（如：微缩移轴黏土/写实电影感/赛博悬疑/3D皮克斯毛绒/复古怪谈）？色温、焦段景深与光影质感如何？\n"
                "2. 【主角/主体跨镜锁脸锚点】：跨镜头反复出现的核心角色或主体长什么样（发型、服装色彩、标志性道具）是如何保持一致性的？\n"
                "3. 【9格景别运镜与字幕剧情链】：按第1格(黄金3s奇观钩子)→中段核心镜头→第9格(反转收尾)读出景别变化(特写/中景/全景)与关键内嵌字幕剧情。"
            )
        else:
            prompt = (
                "这是一部高流量自媒体视频的全片 9 宫格真实时间轴抽帧板（含画面内嵌字幕与 UI）。请作为动画与影视逆向工程师『冷读』输出（240字以内紧凑给出）：\n"
                "1. 【画面制作形态】：它是2D矢量图解/流程图动画、火柴人/几何粒子模拟、双轨AI漫剧分镜、3D卡通木偶，还是AI生成影视镜头+包装？\n"
                "2. 【舞台布局与UI】：背景底色、主视觉构图、字幕位置/花字样式、是否有规则框/进度条/数字计数器等视觉锚点？\n"
                "3. 【9格字幕与剧情推进链】：直接读出第1格（开场钩子）→ 中段核心格 → 第9格（结尾）画面上的关键内嵌字幕/图表内容与叙事转折。"
            )
        res = probe_post("/probe/vision_cold_read", {"image_b64": b64, "prompt": prompt}, timeout=45)
        if res and res.get("visual_craft_notes"):
            return str(res["visual_craft_notes"]).strip()
    except Exception:
        pass
    return "（分镜图已落盘存证）"


def _call_vt_via_vps(model_name: str, sys_prompt: str, user_prompt: str) -> dict[str, Any] | None:
    res = probe_post(
        "/v1/chat/completions",
        {
            "model": model_name,
            "temperature": 0.28,
            "max_tokens": 2900,
            "response_format": {"type": "json_object"},
            "messages": [
                {"role": "system", "content": sys_prompt},
                {"role": "user", "content": user_prompt},
            ],
        },
        timeout=85,
    )
    if not res:
        return None
    choices = res.get("choices") or []
    if not choices:
        return None
    content = str(((choices[0].get("message") or {}).get("content")) or "")
    return _extract_json_obj(content)


def _call_direct_openai_compat(base_url: str, api_key: str, model: str, sys_prompt: str, user_prompt: str) -> dict[str, Any] | None:
    url = base_url.rstrip("/") + "/chat/completions"
    payload: dict[str, Any] = {
        "model": model,
        "temperature": 0.28,
        "max_tokens": 2900,
        "messages": [
            {"role": "system", "content": sys_prompt},
            {"role": "user", "content": user_prompt},
        ],
    }
    if "deepseek" in base_url.lower():
        payload["response_format"] = {"type": "json_object"}
    r = requests.post(
        url,
        headers={"Authorization": f"Bearer {api_key}", "Content-Type": "application/json"},
        json=payload,
        timeout=50,
    )
    r.raise_for_status()
    content = r.json()["choices"][0]["message"]["content"]
    return _extract_json_obj(content)


def _audit_forged_quality(obj: dict[str, Any]) -> tuple[bool, str]:
    if not isinstance(obj, dict):
        return (False, "not_dict")
    zh_t = str(obj.get("zh_title") or "").strip()
    hook_f = str(obj.get("hook_3s_formula") or "").strip()
    slots = obj.get("slot_state_machine") or []
    seeds = obj.get("feedstock_seeds") or []
    cf_spec = obj.get("cf_pipeline_spec") or {}
    if len(zh_t) < 6 or len(hook_f) < 12:
        return (False, "missing_title_or_hook")
    if not isinstance(slots, list) or len(slots) < 3:
        return (False, "insufficient_slots")
    if not isinstance(seeds, list) or len(seeds) < 2:
        return (False, "insufficient_seeds")
    if not isinstance(cf_spec, dict) or not cf_spec.get("writer_system_prompt"):
        return (False, "missing_cf_writer_prompt")
    raw_dump = json.dumps(obj, ensure_ascii=False)
    fluff_hits = [w for w in FLUFF_PHRASES if w in raw_dump]
    if len(fluff_hits) >= 2:
        return (False, f"fluff_detected:{','.join(fluff_hits)}")
    return (True, "ok")


def forge_kernel_feedstock(
    evidence_pack: dict[str, Any],
    focus_keywords: str = "",
    forge_engine: str = "vt_deepseek_gemini",
    min_kernel_score: str = "7.6",
) -> dict[str, Any]:
    """步骤 06：多模态冷读 9 宫格分镜 + 逆向拆解『选题爆点 + 视听做法 + C2V代码动画/漫剧复刻施工单』。"""
    if evidence_pack.get("empty"):
        return evidence_pack

    item = dict(evidence_pack["item"])
    vip_batch = list(evidence_pack.get("vip_batch") or [])
    is_multi = bool(evidence_pack.get("is_multi_vip") and len(vip_batch) > 1)

    try:
        gate_score = max(0.0, min(9.5, float(str(min_kernel_score or "7.6").strip())))
    except Exception:
        gate_score = 7.6

    is_flow_video = (
        str(item.get("track_id") or "") == "ai_gen_video_flow"
        or "google flow" in (focus_keywords or "").lower()
        or "ai短片" in (focus_keywords or "").lower()
    )

    # 第 1 步：多模态冷读 9 宫格分镜雪碧图，看清原片真实的画面与分镜做法
    visual_cold_read = _cold_read_storyboard_craft(str(item.get("origin_screenshot_path") or ""), is_flow_video=is_flow_video)
    item["visual_cold_read"] = visual_cold_read

    if is_flow_video:
        system_prompt = (
            "你是顶级的『百万 AI 生成视频逆向总导演 & Google Flow Creative Agent (Gemini 4 Neon) 多镜头成片架构师』。\n"
            "用户是 Google AI Ultra 订阅用户，拥有昨天刚上线的 **Google Flow Creative Agent（底层由 Gemini 4 Neon 驱动，支持一段总导演 Brief 自动锁角色定妆 + 连续生成多镜头 Veo 视频 + 原生环境音效与对白，且包含在 Ultra 订阅内 0 额外 API 现金消耗！）**。\n"
            "请对输入的爆款 AI 视频作品彻底拆透两件事——①人家这个【高概念脑洞/选题】为什么能拿高流量？②结合 9 宫格真实抽帧冷读，人家的【AI视觉材质风格、跨镜头锁脸锚点、逐镜景别运镜与反转卡点做法】到底是怎么做的？然后直接给出我方用 **Google Flow Creative Agent** 一键降维复刻的视觉圣经与 **3 份可直接整段粘进 Google Flow Agent 对话框出多镜头成片的导演工单**！\n\n"
            "【硬核输出铁律】：\n"
            "- 严禁写『画面精美、引发共鸣、节奏紧凑』等空话！\n"
            "- `cf_pipeline_spec.c2v_visual_primitives` 必须写清具体的 **Flow Agent 视觉圣经与锁脸运镜参数**（包含 `[Style Bible]` 光影焦段材质词 + `[Character Anchor]` 角色固定外貌服装道具锚点 + `[Camera & Audio]` 景别推进与音效卡点规律）。\n"
            "- 每个 `feedstock_seeds[i].ready_input_prompt` 必须是一段 **160-240 字可直接粘进 Google Flow Creative Agent 一键生成多镜头成片的结构化导演指令**，严格包含：`【视觉圣经】... 【锁定角色】... 【6镜连续分镜表：Shot1(0-3s 景别/运镜/动作/台词音效) -> ... -> Shot6(反转定格)】`。\n"
            "- 只输出一个合法 JSON 对象，字段严格如下：\n"
            "{\n"
            '  "zh_title": "一针见血点破该 AI 视频『脑洞选题母题 + 核心镜头做法』的拆解标题（16-30字）",\n'
            '  "kernel_score": <5.0到9.6的严苛评分浮点数>,\n'
            '  "verdict": "殿堂母版|高流好作|常规作品 之一",\n'
            '  "why_it_exploded": "【拆选题】深扒这个 AI 视频脑洞凭什么拿高播放？击中了什么视觉奇观反差、悬疑设定或人性爽点？（45-95字）",\n'
            '  "original_craft_breakdown": "【拆镜头做法】结合9宫格分镜冷读，还原原片的AI美术材质、角色锁脸锚点、首镜奇观钩子与景别切镜手法及可超越之处（45-105字）",\n'
            '  "top_comment_insight": "【观众爽点验尸】弹幕与评论区观众最震撼的镜头、讨论最疯的反转点或催更方向（35-85字）",\n'
            '  "hook_3s_formula": "带 [填空槽] 的 AI 视频首镜视觉奇观钩子 + 开场第一句悬念台词公式",\n'
            '  "visual_layout_dna": "Google Flow 画面构图与光影材质规范（画幅比例、镜头焦段、色调光影、角色定妆一致性锁点、字幕与音效层次）",\n'
            '  "slot_state_machine": [\n'
            '    {"slot_id": "S1", "slot_name": "镜组名(如:首镜奇观暴击/规则异变/终极视觉反转)", "ratio_pct": "20%", "mechanism": "景别运镜与悬念推进做法", "fill_template": "Flow分镜指令骨架(景别+运镜+主体动作) + 对应旁白/对白与音效"}\n'
            "  ],\n"
            '  "cf_pipeline_spec": {\n'
            '    "format_type": "Google Flow Agent 多镜头成片（Ultra 订阅 0 额外 API 费 · Gemini 4 Neon 编导 + Veo 多镜直出）",\n'
            '    "est_unit_cost": "¥0 额外 API 成本（走 Google AI Ultra 订阅内含 Flow Agent 多镜头额度）",\n'
            '    "c2v_visual_primitives": "Flow Agent 视觉圣经与锁脸运镜规范：[Style Bible] 材质/焦段/光影词 + [Character Lock] 跨镜锁脸外貌服饰锚点 + [Shot Grammar] 6~8镜景别切换与音效卡点法则",\n'
            '    "recommended_nodes": ["01 高概念AI视频脑洞种子", "02 Gemini 4 Neon 扩展角色定妆与视觉圣经", "03 Google Flow Agent 一键多镜头生成", "04 字幕压制与多平台发布"],\n'
            '    "writer_system_prompt": "可直接用于把任意脑洞扩写成『Google Flow Creative Agent 一键多镜头导演 Brief』的完整 System Prompt（150-280字）"\n'
            "  },\n"
            '  "feedstock_seeds": [\n'
            "    {\n"
            '      "seed_title": "同内核高流量 AI 视频新选题标题（极具点击欲的强奇观/强脑洞短片名）",\n'
            '      "opening_hook": "前3秒首镜极具冲击力的 AI 视觉奇观画面 + 第一句台词/音效",\n'
            '      "core_mechanism": "全片多镜头剧情递进、视觉反差升级与角色冲突过程（70-130字）",\n'
            '      "twist_payoff": "结尾最后一镜让人头皮发麻或拍案叫绝的视觉+剧情双反转（35-75字）",\n'
            '      "ready_input_prompt": "可直接整段复制粘贴进 Google Flow Creative Agent（Gemini 4 Neon）的一键多镜头总导演工单（含【视觉圣经】+【角色定妆锁点】+【Shot 1~Shot 6 逐镜景别/运镜/动作/对白音效】，160-240字）"\n'
            "    }\n"
            "  ]\n"
            "}"
        )
    else:
        system_prompt = (
            "你是顶级的『百万爆款作品逆向导演 & Code-to-Video (C2V) 程序化动画/强设定短剧总架构师』。\n"
            "用户拒绝做低壁垒的新闻搬运或工具推荐！用户手握三大高壁垒高流量生产武器：\n"
            "- 武器 A【Code-to-Video 程序化动画】：先写可执行的画面程序（Canvas 2D / SVG / Manim / HTML+CSS 时间函数 `frame(t)`，严禁靠昂贵像素视频API盲抽！），渲染出类似 Primer 博弈粒子模拟、3Blue1Brown 动态曲线原理解剖、商业资金流向状态机、极简几何/火柴人动态可视化动画；\n"
            "- 武器 B【强设定系列叙事剧 / 3D+2D混排】：类似『今天体验的人生副本是...』第二人称高概念闯关漫剧，或『3D小人代入闯祸故事场景 + 2D C2V 讲透底层科学/商业原理』；\n"
            "- 武器 C【Google Flow Creative Agent 多镜头 AI 短片】（当原片是 AI 生成影视/奇观短片时可调用用户 Ultra 订阅内含的 Gemini 4 Neon Flow Agent 零API费复刻）。\n\n"
            "请对输入的爆款作品彻底拆透两件事——①人家这个【选题】为什么能狂揽高流量？②人家的【视听与叙事做法】到底是怎么做的？然后直接给出我方降维复刻抢流量的完整施工单与 3 个同内核高流量新选题！\n\n"
            "【硬核输出铁律】：\n"
            "- 严禁写『引发共鸣、节奏紧凑、画面精美』等废话！\n"
            "- `cf_pipeline_spec.c2v_visual_primitives` 必须写出具体的代码画面原语（如：`Canvas 2D 网格锚点(A1-F6) + 两个博弈状态圆点 + 实时资产柱状计数器 + 红色警戒阈值线，画面严格作为 frame(t) 的确定性函数推进`）。\n"
            "- 只输出一个合法 JSON 对象，字段严格如下：\n"
            "{\n"
            '  "zh_title": "一针见血点破该作品『选题母题 + 核心做法』的拆解标题（16-30字）",\n'
            '  "kernel_score": <5.0到9.6的严苛评分浮点数>,\n'
            '  "verdict": "殿堂母版|高流好作|常规作品 之一",\n'
            '  "why_it_exploded": "【拆选题】深扒这个选题凭什么拿几十万/几百万播放？击中了大众什么猎奇设定、认知反差或人性痛点？（45-95字）",\n'
            '  "original_craft_breakdown": "【拆做法】结合9宫格分镜冷读与文稿，还原原片的制作做法：画面形态、视觉主锚点、悬念推进手法与优缺点（45-100字）",\n'
            '  "top_comment_insight": "【观众爽点验尸】评论区观众讨论最疯的桥段、槽点或呼声最高的下一期方向（35-85字）",\n'
            '  "hook_3s_formula": "带 [填空槽] 的高概念选题 & 前5秒开场钩子套词公式",\n'
            '  "visual_layout_dna": "我方复刻时的画面舞台布局规范（底色、主视觉区、HUD状态/字幕区、关键动效原语）",\n'
            '  "slot_state_machine": [\n'
            '    {"slot_id": "M1", "slot_name": "幕次名(如:高概念入场/抛出反直觉假说)", "ratio_pct": "15%", "mechanism": "叙事与画面配合做法", "fill_template": "具体台词骨架 + 对应的 C2V/分镜画面动作描述"}\n'
            "  ],\n"
            '  "cf_pipeline_spec": {\n'
            '    "format_type": "2D C2V 程序化模拟/图解动画 | 3D场景故事+2D C2V原理解剖 | 人生副本强设定闯关漫剧+C2V规则HUD 三选一",\n'
            '    "est_unit_cost": "单条预估API与渲染成本（如：< ¥0.15 纯代码渲染 frame(t) + TTS配音）",\n'
            '    "c2v_visual_primitives": "代码渲染画面原语规格（写清 Canvas/SVG/Manim 需要画哪几个动态组件、数据结构与时间函数 t 的状态跃迁）",\n'
            '    "recommended_nodes": ["01 高概念选题输入", "02 幕次剧本与 storyboard.json 生成", "03 C2V 逐场 frame(t) 代码生成与渲染自修", "04 静帧冷读质检 + 配音合成 MP4"],\n'
            '    "writer_system_prompt": "可直接复制到 CF 生产流程『编剧+C2V分镜规格节点』里的完整高执行力 System Prompt（150-280字）"\n'
            "  },\n"
            '  "feedstock_seeds": [\n'
            "    {\n"
            '      "seed_title": "同内核高流量复刻新选题标题（极具点击欲的高概念作品名，严禁像新闻！）",\n'
            '      "opening_hook": "前5秒第一句台词 + 首帧极具冲击力的画面动作设计",\n'
            '      "core_mechanism": "全片核心推演过程 / 规则陷阱升级 / 科学或商业底层原理解剖步骤（70-130字）",\n'
            '      "twist_payoff": "让人恍然大悟或头皮发麻的终极反转/认知暴击收尾（35-75字）",\n'
            '      "ready_input_prompt": "一段 120-200 字的完整作品开拍指令（包含选题设定、五幕剧本脉络与具体的 2D C2V 动态画面组件要求，直接喂给运行台即可开拍）"\n'
            "    }\n"
            "  ]\n"
            "}"
        )

    if is_multi:
        samples_txt = []
        for idx, sub_it in enumerate(vip_batch, 1):
            comms_txt = " / ".join(f"({c.get('likes',0)}赞){c.get('text','')[:90]}" for c in (sub_it.get("top_comments") or [])[:6])
            samples_txt.append(
                f"=== 对标作品 #{idx} ===\n标题：{sub_it.get('title')}\n链接：{sub_it.get('url')}\n"
                f"真实流量：播放 {sub_it.get('views')} | 点赞 {sub_it.get('likes')} | 收藏 {sub_it.get('favorites', 0)}\n"
                f"高赞评论：{comms_txt or '无'}\n文稿/章节摘录：{str(sub_it.get('full_transcript') or sub_it.get('snippet') or '')[:1800]}"
            )
        user_prompt = (
            f"【跨作品求同：吸取该系列爆款的选题法则与制作做法】（共 {len(vip_batch)} 部作品）：\n"
            f"首部作品 9 宫格分镜视觉冷读：{visual_cold_read}\n"
            f"题材偏好词：{focus_keywords}\n\n" + "\n\n".join(samples_txt)
        )
    else:
        comms = item.get("top_comments") or []
        comms_block = "\n".join(
            f"- [{c.get('likes', 0)}赞] {c.get('author')}: {c.get('text')}" for c in comms[:16]
        ) or "（暂无评论文本）"
        dur_s = int(item.get("duration_sec") or 0)
        dur_str = f"{dur_s // 60}分{dur_s % 60}秒" if dur_s > 0 else "未知时长"
        user_prompt = (
            f"所属作品猎场：{item.get('track_name')}\n"
            f"我方拟采用复刻武器栈：{item.get('tech_stack_hint')}\n"
            f"原作品来源：{item.get('source_name')} -> {item.get('url')}（作者：{item.get('author')}，时长：{dur_str}）\n"
            f"真实市场流量验证：播放量 {item.get('views')} | 点赞 {item.get('likes')} | 收藏 {item.get('favorites', 0)} | 评论/弹幕 {item.get('comments')}\n"
            f"用户偏好母题：{focus_keywords}\n"
            f"原作品标题：《{item.get('title')}》\n\n"
            f"【原作品全片 9 宫格真实分镜画面冷读（实测视觉做法）】：\n{visual_cold_read}\n\n"
            f"【提取到的作品字幕 / 章节结构 / 导语详情】：\n{str(item.get('full_transcript') or item.get('snippet') or '')[:4200]}\n\n"
            f"【观众高赞热评（爽点与槽点证据）】：\n{comms_block}"
        )

    eng_pref = (forge_engine or "vt_deepseek_gemini").strip()
    attempt_chain: list[tuple[str, Any]] = []
    if eng_pref == "vt_gemini_only":
        attempt_chain.append(("vt:gemini-3.8-flash", lambda sp, up: _call_vt_via_vps("gemini-3.8-flash", sp, up)))
        attempt_chain.append(("vt:gemini-4-hydrogen", lambda sp, up: _call_vt_via_vps("gemini-4-hydrogen", sp, up)))
    elif eng_pref == "vt_deepseek_gemini":
        attempt_chain.append(("vt:deepseek-v4.1-flash", lambda sp, up: _call_vt_via_vps("deepseek-v4.1-flash", sp, up)))
        attempt_chain.append(("vt:gemini-3.8-flash", lambda sp, up: _call_vt_via_vps("gemini-3.8-flash", sp, up)))

    ds_key = _read_env_or_hkcu("DEEPSEEK_API_KEY")
    gm_key = _read_env_or_hkcu("GEMINI_API_KEY")
    if ds_key:
        attempt_chain.append(
            ("direct:deepseek-chat", lambda sp, up: _call_direct_openai_compat("https://api.deepseek.com/v1", ds_key, "deepseek-chat", sp, up))
        )
    if gm_key:
        attempt_chain.append(
            (
                "direct:gemini-3.8-flash",
                lambda sp, up: _call_direct_openai_compat(
                    "https://generativelanguage.googleapis.com/v1beta/openai", gm_key, "gemini-3.8-flash", sp, up
                ),
            )
        )

    forged: dict[str, Any] | None = None
    engine_used = "none"
    last_err = ""

    for label, fn in attempt_chain:
        try:
            res = fn(system_prompt, user_prompt)
            if not res:
                continue
            ok_q, q_reason = _audit_forged_quality(res)
            if not ok_q:
                retry_up = user_prompt + f"\n\n【质检打回重炼：上次输出未过审（{q_reason}），必须完整拆出 4~5 幕做法槽位、具体的 C2V 代码画面原语规格以及 3 份高概念作品施工单！】"
                res2 = fn(system_prompt, retry_up)
                if res2 and _audit_forged_quality(res2)[0]:
                    res = res2
                    ok_q = True
            if ok_q:
                forged = res
                engine_used = label
                break
        except Exception as e:
            last_err = f"{label}:{str(e)[:90]}"

    if not forged:
        raise RuntimeError(f"作品逆向精炼调用失败（最后错误: {last_err}）")

    d2_sc = float(item.get("calibrated_kernel_score") or 8.0)
    llm_sc = float(forged.get("kernel_score") or d2_sc)
    final_sc = round(min(9.7, max(1.0, d2_sc * 0.60 + llm_sc * 0.40)), 1)
    forged["kernel_score"] = final_sc
    forged["verdict"] = "殿堂母版" if final_sc >= 8.6 else ("高流好作" if final_sc >= 7.6 else "常规作品")

    rejected = (not item.get("is_vip")) and (final_sc < gate_score)
    if rejected:
        mark_candidate_seen(
            str(item.get("canon_url") or ""),
            str(item.get("title_hash") or ""),
            str(item.get("title") or ""),
            f"forge_below_gate({final_sc:.1f}<{gate_score:.1f})",
        )

    out_pack = dict(evidence_pack)
    out_pack["item"] = item
    out_pack["forged"] = forged
    out_pack["forge_engine"] = engine_used
    out_pack["rejected_low_score"] = rejected
    return out_pack
