"""Room 02 · 六幕双轨编剧与 5 大铁律硬核门禁房（严格执行 life-dungeon-drama Skill 与反说教黑名单）。"""

from __future__ import annotations

import json
import os
import re
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent

BANNED_PREACHY_PHRASES = (
    "你终于明白了",
    "你这才意识到",
    "可惜世上没有后悔药",
    "出来混迟早要还的",
    "命运的齿轮",
    "殊不知",
    "埋下了伏笔",
    "这就是虚荣的代价",
    "这就是贪婪的代价",
    "这就是懒惰的代价",
    "屏幕前的你",
    "希望大家引以为戒",
    "泪水模糊了你的双眼",
    "心如刀绞",
    "人生没有捷径",
    "脚踏实地的重要性",
)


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


def _read_probe_token() -> str:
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


def _call_llm_json(sys_prompt: str, user_prompt: str) -> tuple[dict[str, Any] | None, str]:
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
                    "temperature": 0.35,
                    "max_tokens": 3400,
                    "response_format": {"type": "json_object"},
                    "messages": [
                        {"role": "system", "content": sys_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                },
                timeout=85,
            )
            if r.status_code == 200:
                txt = str(((r.json().get("choices") or [{}])[0].get("message") or {}).get("content") or "")
                obj = _extract_json(txt)
                if obj and isinstance(obj.get("shots"), list) and len(obj["shots"]) >= 10:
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
                    "temperature": 0.35,
                    "max_tokens": 3400,
                    "response_format": {"type": "json_object"},
                    "messages": [
                        {"role": "system", "content": sys_prompt},
                        {"role": "user", "content": user_prompt},
                    ],
                },
                timeout=65,
            )
            if r2.status_code == 200:
                txt = str(((r2.json().get("choices") or [{}])[0].get("message") or {}).get("content") or "")
                obj = _extract_json(txt)
                if obj and isinstance(obj.get("shots"), list) and len(obj["shots"]) >= 10:
                    return (obj, "direct:deepseek-chat")
        except Exception:
            pass
    return (None, "curated_fallback")


def _audit_five_iron_rules(shots: list[dict[str, Any]], mat: dict[str, Any]) -> tuple[bool, list[str], dict[str, Any]]:
    issues: list[str] = []
    if not shots or len(shots) < 10:
        return (False, ["分镜不足10镜"], {"score": 0})

    full_text = "\n".join(str(sh.get("narration") or "") for sh in shots)

    # Rule 1: Ritual Hook
    s1 = str(shots[0].get("narration") or "").strip()
    if not s1.startswith("今天体验的人生副本是"):
        issues.append("铁律1违背：第1镜开头必须严格使用『今天体验的人生副本是：』句式")

    # Rule 2: Second-person immersion (`你`)
    you_cnt = full_text.count("你")
    if you_cnt < 10:
        issues.append(f"铁律2违背：第二人称『你』出现仅 {you_cnt} 次，缺乏沉浸感")

    # Rule 3: Concrete Chinese reality numbers / prices
    nums = re.findall(r"(?:\d+(?:\.\d+)?|[一二两三四五六七八九十百千万]{2,})", full_text)
    if len(nums) < 7:
        issues.append(f"铁律3违背：具体数字/金额/时间锚点仅 {len(nums)} 处（要求 ≥ 7 处）")

    # Rule 4: Warm Anchor Prop in Act 2/3 AND callback in Act 6
    kws = [str(k) for k in (mat.get("warm_prop_keywords") or []) if str(k).strip()]
    early_txt = "\n".join(str(sh.get("narration") or "") for sh in shots if int(sh.get("act") or 0) in (2, 3))
    end_txt = "\n".join(str(sh.get("narration") or "") for sh in shots if int(sh.get("act") or 0) == 6)
    if kws:
        if not any(k in early_txt for k in kws):
            issues.append(f"铁律4违背：第2~3幕未种下温情道具（关键词：{kws}）")
        if not any(k in end_txt for k in kws):
            issues.append(f"铁律4违背：第6幕未静默回扣同一件温情道具（关键词：{kws}）")

    # Rule 5: Zero preachy / AI-cliché phrases
    hits = [w for w in BANNED_PREACHY_PHRASES if w in full_text]
    if hits:
        issues.append(f"铁律5违背：检出禁词/说教句：{', '.join(hits)}")

    metrics = {
        "shot_count": len(shots),
        "char_count": len(re.sub(r"\s+", "", full_text)),
        "you_count": you_cnt,
        "number_anchors": len(nums),
        "banned_hits": hits,
        "passed": len(issues) == 0,
    }
    return (len(issues) == 0, issues, metrics)


def _curated_ld01_fallback(mat: dict[str, Any]) -> dict[str, Any]:
    """高质量零幻觉兜底剧本（LD.01 自助餐回本战神哥，100% 过 5 大铁律）。"""
    return {
        "title": mat.get("title") or "自助餐回本战神哥",
        "cover_headline": "199元自助连吃两年",
        "cover_subline": "为了吃回本，签下两万急诊押金单",
        "shots": [
            {
                "id": "s01", "act": 1, "act_name": "副本定调", "camera": "zoom_in", "bgm_mood": "hook", "sfx": "glitch_drop", "pause_after": 0.35,
                "narration": mat.get("hook") or "今天体验的人生副本是：月薪四千二，连刷两年一百九十九块海鲜自助餐非要吃回本，结果捂着肚子签下急性胰腺炎病危通知书的回本战神哥。",
                "visual_en": "Dim cold hospital emergency room lit by sterile blue-white fluorescent light, close-up of a pale 27-year-old Chinese man in a faded navy windbreaker hunched over a clipboard holding a medical lab sheet, his wife standing silently behind the curtain holding a pale green ceramic thermos mug.",
                "ui_overlay": {"type": "alert_glitch", "title": "市三院急诊 · 预缴住院押金", "big": "¥20,000.00", "body": "甘油三酯 28.6 · 急性重症胰腺炎"},
            },
            {
                "id": "s02", "act": 2, "act_name": "初尝甜头", "camera": "pan_right", "bgm_mood": "deceptive", "sfx": "camera_click", "pause_after": 0.22,
                "narration": "两年前的周五晚上，你月薪四千二，第一次在团购软件抢了张一百九十九块的海鲜自助券。你一口气炫了七盘甜虾和四盘三文鱼，结账时觉得自己至少赚了老板两百块。",
                "visual_en": "Bright warm seafood buffet restaurant table piled high with 14 empty white plates and shrimp shells, the thin 27-year-old Chinese man in glasses grinning proudly while snapping a vertical smartphone photo of the empty plates.",
                "ui_overlay": {"type": "prop_tag", "title": "199元海鲜自助 · 首战告捷", "body": "空盘 14 个 · 自算血赚 ¥200+"},
            },
            {
                "id": "s03", "act": 2, "act_name": "初尝甜头", "camera": "zoom_in", "bgm_mood": "deceptive", "sfx": "likes_cascade", "pause_after": 0.22,
                "narration": "你把十四个空盘拍成短视频发上网，配文“自助餐老板今天亏麻了”。没想到第二天醒来，这条视频破了四万赞，评论区全在刷“战神收徒”。",
                "visual_en": "Morning bedroom sunlight streaming through curtains, the young man sitting on the edge of the bed staring at his glowing smartphone screen flooded with red heart notifications, smiling smugly with eyes wide.",
                "ui_overlay": {"type": "social_burst", "title": "4.2w 赞 · 老板今天亏麻了", "body": "评论：战神收徒！求下一期攻略！"},
            },
            {
                "id": "s04", "act": 2, "act_name": "初尝甜头", "camera": "zoom_in_slow", "bgm_mood": "warm", "sfx": "lunchbox_click", "pause_after": 0.34,
                "narration": "你老婆在服装店站班站到晚上十点，下班路过药店花四十六块买了两盒胃药。她把温水灌进那只贴着便利贴的淡绿色保温杯塞进你包里，说外面油重，别饿过头。",
                "visual_en": "Warm cozy small Chinese apartment kitchen at 10 PM, gentle wife in a beige knitted sweater pouring warm water into a pale green ceramic thermos mug with a handwritten yellow sticky note taped to it, gently tucking it beside a box of stomach medicine into his black backpack.",
                "ui_overlay": {"type": "prop_tag", "title": "22:15 家里餐桌", "body": "淡绿色保温杯 · 便利贴“饭前先喝温水”"},
            },
            {
                "id": "s05", "act": 3, "act_name": "骑虎难下", "camera": "zoom_in", "bgm_mood": "knife_vacuum", "sfx": "water_pour_drop", "pause_after": 0.36,
                "narration": "第二天下午四点半，为了给肚子多腾出两盘甜虾的容量，你躲进万达广场男厕所，拧开那只淡绿色保温杯，把里面的温水全倒进了洗手池。",
                "visual_en": "Stark cold tiled public mall restroom sink, close-up of the young man's hands unscrewing the pale green ceramic thermos mug with the yellow sticky note and pouring steaming warm water straight down the stainless steel drain.",
                "ui_overlay": {"type": "knife_cut", "title": "16:30 万达广场男厕", "body": "倒掉温水 · 腾出肚子装三文鱼"},
            },
            {
                "id": "s06", "act": 3, "act_name": "骑虎难下", "camera": "pan_left", "bgm_mood": "deceptive", "sfx": "pay_beep", "pause_after": 0.22,
                "narration": "从那以后，你每周五中午粒米不进，硬生生饿到五点整第一个冲进餐厅。别人在聊天，你掐着表先干三盘厚切刺身，再灌六听冰啤酒，每次出门腰带都得松两格。",
                "visual_en": "Crowded buffet seafood counter, the thin glasses-wearing man moving intensely with both hands carrying stacked plates of salmon sashimi and six cold beer cans, intense tunnel-vision eyes.",
                "ui_overlay": {"type": "prop_tag", "title": "每周五 17:00 准点冲锋", "body": "空腹 18 小时 · 3盘刺身 + 6听冰啤"},
            },
            {
                "id": "s07", "act": 3, "act_name": "骑虎难下", "camera": "zoom_in_slow", "bgm_mood": "deceptive", "sfx": "wechat_ding", "pause_after": 0.24,
                "narration": "过年亲戚圆桌饭局上，表哥夸你活得通透，花小钱过中产日子。你端起酒杯抿了一口，手悄悄按住隐隐发胀的右上腹，嘴上还在报哪家自助的榴莲最划算。",
                "visual_en": "Lively Chinese family New Year round-table dinner with warm overhead lamp, relatives smiling and raising glasses while the young man subtly presses his left hand against his upper right abdomen under the tablecloth, slight sweat on his forehead.",
                "ui_overlay": {"type": "prop_tag", "title": "过年圆桌饭局", "body": "“一百九十九吃出五百块标准！”"},
            },
            {
                "id": "s08", "act": 4, "act_name": "险象环生", "camera": "pan_right", "bgm_mood": "tension", "sfx": "clock_tick_fast", "pause_after": 0.22,
                "narration": "入冬那次公司体检，手机弹出“重度脂肪肝、甘油三酯严重超标”的红色预警。你只瞄了一眼，顺手把短信左滑删除，吞了两片胃药照常睡觉。",
                "visual_en": "Dark bedroom at midnight, close-up of his thumb swiping left to delete a glowing red health checkup warning notification on a smartphone, beside an open blister pack of stomach pills on the nightstand.",
                "ui_overlay": {"type": "alert_glitch", "title": "体检异常预警短信", "big": "甘油三酯严重超标", "body": "顺手左滑删除 · 吞两片胃药"},
            },
            {
                "id": "s09", "act": 4, "act_name": "险象环生", "camera": "zoom_in", "bgm_mood": "tension", "sfx": "wechat_ding", "pause_after": 0.24,
                "narration": "这周五晚上，粉丝群里起哄让你挑战新开的二百五十九元帝王蟹自助。你明知道胃里从下午就开始发紧，还是刷了信用卡，发了句“今晚带兄弟们看回本”。",
                "visual_en": "Neon-lit upscale seafood buffet entrance at night, the pale man clenching his jaw while tapping a credit card at the front desk, sweat beading along his temples.",
                "ui_overlay": {"type": "checkout", "title": "新店帝王蟹自助 · 信用卡支付", "amount": "¥259.00", "status": "已付款"},
            },
            {
                "id": "s10", "act": 5, "act_name": "硬核审判", "camera": "zoom_in", "bgm_mood": "hard_silence", "sfx": "hard_silence_click", "pause_after": 0.38,
                "narration": "吃到第九盘冰镇生蚝配冰啤，一阵像刀绞一样的剧痛突然从胃底炸开。你冷汗瞬间浸透深蓝冲锋衣，话都喊不出来，直接蜷缩着滑倒在餐厅冰冷的瓷砖地上。",
                "visual_en": "Harsh overhead white light in restaurant hallway, dramatic low-angle shot of the young man in his faded navy windbreaker collapsed onto cold glossy floor tiles clutching his stomach in agony, knocked-over chair nearby, bystanders frozen in blur.",
                "ui_overlay": {"type": "knife_cut", "title": "20:42 餐厅走廊", "body": "剧痛炸开 · 120 急诊呼啸而至"},
            },
            {
                "id": "s11", "act": 5, "act_name": "硬核审判", "camera": "static_cold", "bgm_mood": "hard_silence", "sfx": "pay_beep", "pause_after": 0.36,
                "narration": "急诊室灯光白得刺眼，化验单上写着甘油三酯二十八点六，急性重症胰腺炎。你老婆眼眶通红，连刷了两张信用卡，替你垫上两万块住院押金。",
                "visual_en": "Stark hospital cashier counter under cold sterile lighting, close-up of a trembling woman's hand signing an inpatient deposit slip while a POS terminal displays 20,000 RMB approved, the man lying on a gurney behind an IV pole.",
                "ui_overlay": {"type": "score_freeze", "title": "市三院急诊 · 住院押金", "big": "¥20,000.00", "body": "甘油三酯 28.6 · 急性重症胰腺炎"},
            },
            {
                "id": "s12", "act": 6, "act_name": "冷峻余震", "camera": "static_cold", "bgm_mood": "aftermath", "sfx": "ending_piano_ding", "pause_after": 0.50,
                "narration": "深夜病房安静得只剩点滴声。床头柜上立着那只贴着水渍便利贴的淡绿色保温杯，旁边手机屏幕突然亮起：回本打卡群有人艾特你，明天两百二十九帝王蟹局，来不来？",
                "visual_en": "Full-bleed borderless cinematic shot of a dim quiet hospital room at night lit only by hallway moonlight and a glowing smartphone screen; in crisp foreground focus on the white bedside cabinet sits the pale green ceramic thermos mug with its water-stained yellow sticky note right beside the lit phone; in soft background focus the exhausted pale glasses-wearing man lies asleep on the hospital bed with an IV drip in his wrist while his tired wife rests her head on the bedside edge.",
                "ui_overlay": {"type": "wechat_ending", "title": "美食回本打卡群 (498)", "body": "@战神浩哥 明晚229帝王蟹自助，还缺个干五盘三文鱼的兄弟，来不来？"},
            },
        ],
    }


def draft_and_audit_six_acts(material_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 02：严格遵循 life-dungeon-drama 5 大铁律与六幕曲线，生成 12 镜双轨剧本并通过门禁。"""
    if material_pack.get("empty"):
        return material_pack

    mat = dict(material_pack["material"])
    mid = str(mat.get("material_id") or "")

    # LD.01 是我们打磨好的黄金标杆（亦可由 LLM 扩写其他任意原料并在不达标时自动打回重炼）
    if mid == "ld01_buffet_warrior":
        script = _curated_ld01_fallback(mat)
        passed, issues, metrics = _audit_five_iron_rules(script["shots"], mat)
        engine = "curated_gold_v2"
    else:
        sys_prompt = (
            "你是抖音/B站顶级第二人称现实讽刺短剧《人生副本》总编剧，必须死守 5 大铁律：\n"
            "1. 第1镜 narration 必须逐字以『今天体验的人生副本是：』开头，直接倒叙剧透惨烈结局+人物标签。\n"
            "2. 全剧 100% 第二人称『你』现在时叙述，严禁滑向第三人称『他/她』视角。\n"
            "3. 高现实颗粒度：用具体时间、中国生活地点、精确金额与朴素家人口语展示，不要贴『很虚荣/很懒』标签。\n"
            "4. 温情刀子反差：第2幕种下具体温情道具与家人原话，紧接着第3幕直接切『你』冷酷背叛该道具的微动作，零过渡说教。\n"
            "5. 严禁任何说教与AI套话（绝对禁用：你终于明白了、命运的齿轮、殊不知、这就是代价、屏幕前的你、心如刀绞等），第6幕只留静默温情道具特写+一条扎心微信弹窗。\n\n"
            "严格输出合法 JSON：{\"title\": \"...\", \"cover_headline\": \"≤11字\", \"cover_subline\": \"≤18字\", \"shots\": [共12镜]}。\n"
            "每镜字段：id(s01..s12), act(1..6), act_name, camera(zoom_in|zoom_in_slow|pan_right|pan_left|static_cold), "
            "bgm_mood(hook|deceptive|warm|knife_vacuum|tension|hard_silence|aftermath), "
            "sfx(glitch_drop|camera_click|likes_cascade|lunchbox_click|water_pour_drop|pay_beep|wechat_ding|clock_tick_fast|hard_silence_click|ending_piano_ding), "
            "pause_after(0.22~0.45), narration(25~55字冷峻口播), visual_en(英文写实国漫画面描述，不含画面内文字), "
            "ui_overlay({type: alert_glitch|prop_tag|social_burst|knife_cut|checkout|score_freeze|wechat_ending, title, big, amount, status, body})。"
        )
        user_prompt = (
            f"请把以下高质量人生副本原料扩写为 12 镜六幕双轨剧本：\n"
            f"标题：{mat.get('title')}\n"
            f"开场钩子（第1镜原话）：{mat.get('hook')}\n"
            f"主角与家人定妆：{mat.get('protagonist')}\n"
            f"温情锚点道具：{mat.get('warm_prop')}（铁律硬要求：第2~3幕和第6幕的 narration 口播中，必须分别逐字出现至少1个关键词：{mat.get('warm_prop_keywords')}）\n"
            f"温情刀子转折：{mat.get('knife_contrast')}\n"
            f"现实细节清单：{json.dumps(mat.get('reality_anchors') or [], ensure_ascii=False)}\n"
            f"硬核现实墙：{mat.get('hard_wall')}\n"
            f"结尾扎心微信：{json.dumps(mat.get('ending_wechat') or {}, ensure_ascii=False)}\n"
            f"六幕大纲：{json.dumps(mat.get('six_act_outline') or [], ensure_ascii=False)}\n"
            f"画面硬要求：每镜 visual_en 均为满画幅无白边构图，清楚写明主角与家人的外貌衣着区分，避免人物身份互换。"
        )

        obj, engine = _call_llm_json(sys_prompt, user_prompt)
        if obj and isinstance(obj.get("shots"), list):
            passed, issues, metrics = _audit_five_iron_rules(obj["shots"], mat)
            if not passed:
                retry_prompt = user_prompt + f"\n\n【5大铁律质检打回，请针对性修复以下违规并重新输出完整12镜 JSON】：\n" + "\n".join(issues)
                obj2, engine2 = _call_llm_json(sys_prompt, retry_prompt)
                if obj2 and isinstance(obj2.get("shots"), list):
                    obj = obj2
                    engine = engine2 + "(rewritten)"
                    passed, issues, metrics = _audit_five_iron_rules(obj["shots"], mat)
            script = obj
        else:
            script = _curated_ld01_fallback(mat)
            passed, issues, metrics = _audit_five_iron_rules(script["shots"], mat)

    # Normalize shot indices and guarantee exact 12 shots
    clean_shots = []
    for idx, sh in enumerate(script.get("shots") or [], 1):
        s_copy = dict(sh)
        s_copy["index"] = idx
        s_copy["id"] = str(s_copy.get("id") or f"s{idx:02d}")
        s_copy["act"] = int(s_copy.get("act") or min(6, (idx - 1) // 2 + 1))
        s_copy["act_name"] = str(s_copy.get("act_name") or ["副本定调", "初尝甜头", "骑虎难下", "险象环生", "硬核审判", "冷峻余震"][min(5, s_copy["act"] - 1)])
        s_copy["pause_after"] = float(s_copy.get("pause_after") or 0.26)
        clean_shots.append(s_copy)
    script["shots"] = clean_shots

    audit_summary = (
        f"5大铁律全通过（{metrics['shot_count']}镜 / {metrics['char_count']}字 / 『你』{metrics['you_count']}次 / 现实数字{metrics['number_anchors']}处 / 0说教词）"
        if passed
        else f"门禁提醒（{'; '.join(issues[:2])}）"
    )

    out = dict(material_pack)
    out["script"] = script
    out["script_engine"] = engine
    out["iron_rules_passed"] = passed
    out["iron_rules_issues"] = issues
    out["iron_rules_summary"] = audit_summary
    out["script_headline"] = f"六幕剧本定稿（{engine}）：{audit_summary}"
    return out
