"""FastMCP server for google-flow-drama (Google Flow I2V Short Drama Factory).

Demonstrates CartridgeFlow's two native platform primitives end-to-end:
  - Native Human Relay Steps (`human_relay` via CF_RELAY_STATE_DIR)
  - Cross-Card Shared Media Asset Vault (`media_vault` via CF_MEDIA_VAULT_ROOT)

4-Step Pipeline:
  1. plan_cast_relay          - Character & core scene sheets (writes/reuses shared `drama-cast` vault)
  2. plan_first_frames_relay  - Storyboard beats + first-frame prompts anchored to locked cast images
  3. plan_i2v_clips_relay     - Pairs each first-frame image with Veo I2V motion prompts, receives .mp4 clips
  4. assemble_drama_video     - Real FFmpeg + Edge-TTS + Pillow subtitle overlay assembly -> final playable MP4
"""

from __future__ import annotations

import asyncio
import json
import os
import re
import shutil
import subprocess
import time
from datetime import datetime
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP

HERE = Path(__file__).resolve().parent
mcp = FastMCP("google-flow-drama")

VOICE_LABELS: dict[str, str] = {
    "zh-CN-YunxiNeural": "云希 · 悬疑男声",
    "zh-CN-XiaoxiaoNeural": "晓晓 · 叙事女声",
    "zh-CN-YunjianNeural": "云健 · 剧场深沉男声",
}


def _relay_state_dir() -> Path:
    raw = (os.environ.get("CF_RELAY_STATE_DIR") or "").strip()
    if raw:
        return Path(raw)
    return HERE / "out" / "relay_state"


def _media_vault_root() -> Path:
    raw = (os.environ.get("CF_MEDIA_VAULT_ROOT") or "").strip()
    if raw:
        return Path(raw)
    # 回退到跨卡带标准共享目录 ../../vaults
    cand = (HERE / ".." / ".." / "vaults").resolve()
    return cand


def _load_relay_state(step_id: str) -> dict[str, Any]:
    path = _relay_state_dir() / f"{step_id}.json"
    if not path.is_file():
        return {}
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
        items = doc.get("items")
        return items if isinstance(items, dict) else {}
    except Exception:
        return {}


def _load_locked_vault_assets(vault_id: str = "drama-cast") -> list[dict[str, Any]]:
    vdir = _media_vault_root() / vault_id
    mpath = vdir / "manifest.json"
    if not mpath.is_file():
        return []
    try:
        doc = json.loads(mpath.read_text(encoding="utf-8"))
        raw_items = doc.get("items") or []
    except Exception:
        return []
    out: list[dict[str, Any]] = []
    for it in raw_items:
        if not isinstance(it, dict) or not it.get("locked_for_reuse"):
            continue
        rel = str(it.get("rel_file") or "").strip()
        abs_p = str(it.get("abs_path") or "").strip()
        fp = (vdir / rel) if rel else Path(abs_p)
        if not fp.is_file() and abs_p:
            fp = Path(abs_p)
        if fp.is_file():
            rec = dict(it)
            rec["resolved_path"] = str(fp.resolve())
            out.append(rec)
    return out


def _load_style(style_id: str) -> dict[str, Any]:
    styles_dir = HERE / "styles"
    clean = re.sub(r"[^a-zA-Z0-9_-]", "", (style_id or "neon-noir").strip()) or "neon-noir"
    p = styles_dir / f"{clean}.json"
    if not p.is_file():
        p = styles_dir / "neon-noir.json"
    if p.is_file():
        try:
            return json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            pass
    return {
        "id": clean,
        "name": "霓虹都市悬疑 · Neon Noir",
        "lighting": "rain-slicked midnight fluorescent glow mixed with cyan and amber reflections",
        "lens": "35mm anamorphic cinema lens, shallow depth of field, crisp facial detail",
        "color_grade": "teal shadows, warm highlights, cinematic film grain",
        "motion_style": "slow atmospheric dolly-in, subtle handheld tension",
    }


def _load_overrides() -> dict[str, dict[str, Any]]:
    p = HERE / "episode_overrides.json"
    if not p.is_file():
        return {}
    try:
        doc = json.loads(p.read_text(encoding="utf-8"))
        items = doc.get("items")
        return items if isinstance(items, dict) else {}
    except Exception:
        return {}


def _load_step_strategy(step_id: str) -> dict[str, Any]:
    raw = (os.environ.get("CF_RELAY_PRESET_FILE") or "").strip()
    if not raw or not Path(raw).is_file():
        return {}
    try:
        doc = json.loads(Path(raw).read_text(encoding="utf-8"))
        steps = doc.get("steps") or {}
        st = steps.get(step_id)
        return st if isinstance(st, dict) else {}
    except Exception:
        return {}


def _apply_override(item: dict[str, Any], overrides: dict[str, dict[str, Any]]) -> dict[str, Any]:
    ov = overrides.get(item["id"])
    if isinstance(ov, dict):
        for k in ("title", "prompt", "prompt_zh", "camera_notes", "dialogue", "duration_sec"):
            if ov.get(k) not in (None, ""):
                item[k] = ov[k]
    return item


def _extract_episode_title(premise: str) -> str:
    clean = re.sub(r"\s+", " ", (premise or "").strip())
    if not clean:
        return "午夜未来小票"
    first = re.split(r"[，。；！？!?,.]", clean)[0].strip()
    return first[:22] if first else "午夜未来小票"


def _aspect_prompt_tag(aspect_ratio: str) -> str:
    ar = (aspect_ratio or "9:16").strip()
    if ar == "16:9":
        return "widescreen 16:9 cinema aspect ratio"
    return "vertical 9:16 short-drama aspect ratio"


def _attach_relay_submission(
    item: dict[str, Any],
    relay_state: dict[str, Any],
    fallback_vault_asset: dict[str, Any] | None = None,
) -> tuple[dict[str, Any], bool]:
    st = relay_state.get(item["id"])
    if isinstance(st, dict):
        fp = str(st.get("file_path") or "").strip()
        status = str(st.get("status") or "pending").strip()
        if fp and Path(fp).is_file():
            item["submitted_path"] = fp
            item["submitted_name"] = str(st.get("orig_name") or Path(fp).name)
            item["status"] = status
            if st.get("vault_asset_id"):
                item["vault_asset_id"] = st["vault_asset_id"]
            if st.get("feedback_note"):
                item["feedback_note"] = st["feedback_note"]
            return item, status != "needs_tweak"
    if fallback_vault_asset and fallback_vault_asset.get("resolved_path"):
        item["submitted_path"] = fallback_vault_asset["resolved_path"]
        item["submitted_name"] = f"共享仓复用 · {fallback_vault_asset.get('name') or fallback_vault_asset.get('id')}"
        item["vault_asset_id"] = fallback_vault_asset.get("id") or ""
        item["status"] = "approved"
        return item, True
    item["status"] = "empty"
    return item, False


@mcp.tool()
def plan_cast_relay(
    story_premise: str,
    visual_style: str = "neon-noir",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 1 (Human Relay): Generate Google Flow character & core scene prompts and collect approved sheets."""
    style = _load_style(visual_style)
    overrides = _load_overrides()
    relay_state = _load_relay_state("cast_design")
    vault_assets = _load_locked_vault_assets("drama-cast")
    strategy = _load_step_strategy("cast_design")
    ar_tag = _aspect_prompt_tag(aspect_ratio)
    title = _extract_episode_title(story_premise)

    # 匹配共享仓中已有锁定角色/场景（优先按 source_item_id 精准匹配，其次按分类匹配）
    def _match_vault(item_id: str, category: str, idx_in_cat: int) -> dict[str, Any] | None:
        for va in vault_assets:
            if va.get("source_item_id") == item_id:
                return va
        same_cat = [va for va in vault_assets if va.get("category") == category]
        if idx_in_cat < len(same_cat):
            return same_cat[idx_in_cat]
        return None

    base_items: list[dict[str, Any]] = [
        {
            "id": "char_lead",
            "title": "主角 A · 夜班店员林默（定妆参考）",
            "category": "character",
            "media_kind": "image",
            "prompt": (
                f"Photorealistic cinematic character reference portrait, {ar_tag}, "
                f"a 24-year-old Chinese male convenience store night-shift clerk named Lin Mo, "
                f"slightly tousled dark hair, tired sharp observant eyes, wearing a clean dark navy store vest over a faded gray hoodie, "
                f"holding a narrow paper receipt strip, neutral three-quarter pose plus crisp facial close-up framing for consistent video identity, "
                f"story world: {story_premise[:120]}, "
                f"{style['lighting']}, {style['lens']}, {style['color_grade']}, ultra-detailed skin texture, no text, no watermark."
            ),
            "prompt_zh": "主角林默定妆参考照：24岁夜班便利店实习生，深蓝马甲配浅灰卫衣，眼神敏锐微倦，供后续全集首帧保持人脸一致。",
            "camera_notes": "正侧面清晰面部光比，方便作为 Google Flow Ingredients 角色锚点",
            "required": True,
        },
        {
            "id": "char_visitor",
            "title": "主角 B · 黑衣寻妹女子（定妆参考）",
            "category": "character",
            "media_kind": "image",
            "prompt": (
                f"Photorealistic cinematic character reference portrait, {ar_tag}, "
                f"a 26-year-old Chinese woman with sharp cool cheekbones and rain-damp shoulder-length dark hair, "
                f"wearing a structured black wool trench coat with upturned collar and silver watch, "
                f"intense restrained urgency in her gaze, clean medium close-up for consistent I2V character identity, "
                f"story world: {story_premise[:120]}, "
                f"{style['lighting']}, {style['lens']}, {style['color_grade']}, photorealistic cinema still, no text, no watermark."
            ),
            "prompt_zh": "黑衣女子定妆参考照：26岁短发冷冽气质，雨夜黑风衣竖领，眼神焦急克制，存入共享仓后全季直接复用。",
            "camera_notes": "突出人物轮廓与风衣质感，避免杂乱背景",
            "required": True,
        },
        {
            "id": "scene_core",
            "title": "核心场景 · 02:17 深夜便利店收银台",
            "category": "scene",
            "media_kind": "image",
            "prompt": (
                f"Photorealistic empty cinematic environment reference plate, {ar_tag}, "
                f"quiet late-night Asian convenience store counter at 2:17 AM, rain droplets streaking glass storefront outside, "
                f"vintage beige thermal receipt printer glowing subtly beside neat snack shelves and chilled drink cabinets, "
                f"moody wet street reflections outside, {style['lighting']}, {style['lens']}, {style['color_grade']}, "
                f"clean architectural composition with no people, no watermark."
            ),
            "prompt_zh": "主场景参考图：凌晨 02:17 雨夜便利店收银台与复古热敏小票机，无人空镜，锁定全集统一空间与光色。",
            "camera_notes": "无人空镜设定图，确保每镜背景连贯",
            "required": True,
        },
    ]

    relay_items: list[dict[str, Any]] = []
    cast_assets: list[dict[str, Any]] = []
    completed = 0
    cat_seen: dict[str, int] = {}
    auto_reuse = strategy.get("mode") == "fast_reuse"

    for raw_item in base_items:
        item = _apply_override(dict(raw_item), overrides)
        cat = item["category"]
        idx_c = cat_seen.get(cat, 0)
        cat_seen[cat] = idx_c + 1
        vault_match = _match_vault(item["id"], cat, idx_c) if auto_reuse else None
        # 如果共享仓已有该 item_id 精准锁定资产，也自动优先带出
        if vault_match is None:
            for va in vault_assets:
                if va.get("source_item_id") == item["id"]:
                    vault_match = va
                    break
        merged, is_ok = _attach_relay_submission(item, relay_state, vault_match)
        if is_ok:
            completed += 1
            cast_assets.append({
                "id": merged["id"],
                "title": merged["title"],
                "category": merged["category"],
                "path": merged["submitted_path"],
                "vault_asset_id": merged.get("vault_asset_id") or "",
            })
        relay_items.append(merged)

    all_ready = completed >= len(relay_items)
    return {
        "ok": True,
        "episode_title": title,
        "visual_style": style["id"],
        "style_name": style["name"],
        "aspect_ratio": aspect_ratio,
        "external_tool_name": "Google Flow",
        "external_tool_url": "https://labs.google/flow",
        "vault_id": "drama-cast",
        "relay_mode": "image",
        "relay_status": "ready" if all_ready else "awaiting_human",
        "relay_completed": completed,
        "relay_total": len(relay_items),
        "relay_summary": (
            f"角色与场景定妆已全部就位（{completed}/{len(relay_items)}），已可继续进入第 2 步分镜首帧！"
            if all_ready
            else f"已就位 {completed}/{len(relay_items)} 项；复制提示词到 Google Flow 生图后，点「📥 扫描最新下载」一键填入并点「⭐ 存共享仓复用」。"
        ),
        "relay_items": relay_items,
        "cast_assets": cast_assets,
        "vault_locked_count": len(vault_assets),
    }


def _build_story_beats(premise: str, shot_count: int) -> list[dict[str, Any]]:
    clean = re.sub(r"\s+", " ", (premise or "").strip())
    templates = [
        {
            "id": "shot_01",
            "title": "镜头 01 · 未来小票吐出（黄金3秒钩子）",
            "cast_refs": ["char_lead", "scene_core"],
            "scene_en": (
                "Extreme close-up to medium shot behind the convenience store counter at 2:17 AM: "
                "Lin Mo looks down in shock as an old thermal receipt printer slowly extrudes a glowing paper receipt showing a future timestamp '02:22'"
            ),
            "zh": "黄金开场：复古收银机突然自行吐出小票，林默低头看清上面印着 5 分钟后的精准时间，瞳孔骤缩。",
            "motion_en": "Slow tense push-in toward the printing receipt paper, fingers trembling slightly as Lin Mo lifts the slip, subtle fluorescent flicker, ambient rain humming softly outside.",
            "camera_notes": "特写缓慢推进至收银小票与主角惊愕眼神",
            "dialogue": "凌晨两点十七分，这台旧收银机，吐出了一张五分钟后的小票。",
            "duration_sec": 4.8,
        },
        {
            "id": "shot_02",
            "title": "镜头 02 · 雨夜风铃与黑衣女子推门",
            "cast_refs": ["char_visitor", "scene_core"],
            "scene_en": (
                "Atmospheric over-the-shoulder view toward the rain-streaked glass convenience store door: "
                "the woman in the black wool trench coat pushes the door open, neon street glare outlining her wet silhouette as she scans the aisle urgently"
            ),
            "zh": "钩子兑现：玻璃门风铃响起，小票预言的黑衣女子分秒不差推门闯入，雨夜霓虹在她身后拉出冷峻剪影。",
            "motion_en": "Glass door swings open smoothly, rain mist drifts inside, woman steps forward looking straight toward the counter, camera glides gently right with suspenseful pacing.",
            "camera_notes": "玻璃门逆光中景，推门瞬间慢半拍拉出压迫感",
            "dialogue": "小票上写着，两点二十二分，穿黑风衣的女人会推门进来找妹妹。",
            "duration_sec": 5.0,
        },
        {
            "id": "shot_03",
            "title": "镜头 03 · 柜台对峙与小票摊牌",
            "cast_refs": ["char_lead", "char_visitor"],
            "scene_en": (
                "Tense two-shot across the glowing convenience store checkout counter: "
                "Lin Mo holds up the printed future receipt between them while the black-coated woman freezes, staring at her missing sister's name printed in ink"
            ),
            "zh": "核心冲突：林默将还带着余温的小票推过柜台，黑衣女子看清纸上妹妹的名字，脸色瞬间失控。",
            "motion_en": "Subtle handheld micro-push between the two faces across the counter, woman's eyes widen and breath catches, crisp shallow-focus rack from the paper receipt to her expression.",
            "camera_notes": "柜台双人过肩焦段切换，从纸条拉焦到女主眼神",
            "dialogue": "你别急着问我是谁——先看看五分钟前，机器给我打了什么。",
            "duration_sec": 5.0,
        },
        {
            "id": "shot_04",
            "title": "镜头 04 · 新的预言小票响起（悬念卡点）",
            "cast_refs": ["char_lead", "char_visitor", "scene_core"],
            "scene_en": (
                "Dramatic high-tension cliffhanger frame: both Lin Mo and the woman turn sharply toward the old cash register as it suddenly buzzes and prints a second urgent receipt, "
                "red neon warning reflection flashing across the dark storefront glass"
            ),
            "zh": "强反转结尾：两人刚达成同盟，收银机突然急促蜂鸣吐出第二张小票，红光映在玻璃上——真正的危险已在门外。",
            "motion_en": "Sudden whip-tilt down to the buzzing thermal printer spitting a second receipt, both characters turn heads in alarm as red neon light sweeps across the glass window.",
            "camera_notes": "急促摇镜切回打印机蜂鸣，红蓝冷暖光交替卡黑收尾",
            "dialogue": "等等，它又响了——下一张小票写着，门外的人已经到了。",
            "duration_sec": 4.8,
        },
        {
            "id": "shot_05",
            "title": "镜头 05 · 货架盲区与监控异动",
            "cast_refs": ["char_lead", "scene_core"],
            "scene_en": (
                "Lin Mo glances up at the flickering overhead CCTV monitor showing an empty wet alley outside while a shadow shifts behind the corner"
            ),
            "zh": "追加悬念：林默抬头盯住闪烁的监控屏，湿漉漉的巷口拐角闪过一道熟悉身影。",
            "motion_en": "Slow tilt up to the CRT security monitor with subtle static flicker, camera holds tension as a distant dark figure steps out of frame.",
            "camera_notes": "仰拍监控屏幕与主角半张侧脸同框",
            "dialogue": "监控盲区里，还有第三个人一直在看我们。",
            "duration_sec": 4.5,
        },
        {
            "id": "shot_06",
            "title": "镜头 06 · 拉闸熄灯与逆转逃生",
            "cast_refs": ["char_lead", "char_visitor"],
            "scene_en": (
                "Lin Mo reaches for the main wall breaker while the black-coated woman grips the receipt tightly, preparing to slip through the rear stockroom door into neon mist"
            ),
            "zh": "高燃收尾：林默果断拉下总闸，黑衣女子紧攥小票冲向后仓暗门，留下下集钩子。",
            "motion_en": "Crisp dramatic action: hand pulls the metal breaker switch, overhead lights drop to deep blue emergency glow as both turn toward the rear door.",
            "camera_notes": "拉闸瞬间明暗巨变，冷蓝应急灯勾勒人物剪影",
            "dialogue": "还有三分钟，跟我走后门，这一次我们改写小票。",
            "duration_sec": 4.8,
        },
    ]
    n = max(2, min(len(templates), int(shot_count or 4)))
    beats = templates[:n]
    # 把用户自定义故事梗概自然注入首镜提示词上下文
    if clean:
        beats[0]["scene_en"] = f"Story premise context: {clean[:140]}. " + beats[0]["scene_en"]
    return beats


@mcp.tool()
def plan_first_frames_relay(
    cast_pack: dict[str, Any],
    story_premise: str,
    visual_style: str = "neon-noir",
    shot_count: str = "4",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 2 (Human Relay): Build storyboard beats + first-frame prompts anchored to locked cast images."""
    style = _load_style(visual_style)
    overrides = _load_overrides()
    relay_state = _load_relay_state("storyboard_frames")
    vault_assets = _load_locked_vault_assets("drama-cast")
    ar_tag = _aspect_prompt_tag(aspect_ratio)
    title = _extract_episode_title(story_premise)

    # 汇总全部可用角色/场景参考图（上游 Step 1 产出 + 跨卡带共享仓已锁定资产）
    cast_by_id: dict[str, dict[str, str]] = {}
    if isinstance(cast_pack, dict):
        for ca in cast_pack.get("cast_assets") or []:
            if isinstance(ca, dict) and ca.get("path") and Path(str(ca["path"])).is_file():
                cast_by_id[str(ca.get("id") or "")] = {
                    "label": str(ca.get("title") or ca.get("id") or "角色参考"),
                    "path": str(ca["path"]),
                }
    # 若第 1 步被预设旁路跳过（续集复用），直接从共享资产仓补齐全部已锁定角色/场景！
    for va in vault_assets:
        sid = str(va.get("source_item_id") or "")
        cat = str(va.get("category") or "")
        lbl = str(va.get("name") or va.get("id") or "共享仓资产")
        rp = str(va.get("resolved_path") or "")
        if not rp:
            continue
        if sid and sid not in cast_by_id:
            cast_by_id[sid] = {"label": f"共享仓 · {lbl}", "path": rp}
        elif cat == "character" and "char_lead" not in cast_by_id:
            cast_by_id["char_lead"] = {"label": f"共享仓 · {lbl}", "path": rp}
        elif cat == "character" and "char_visitor" not in cast_by_id:
            cast_by_id["char_visitor"] = {"label": f"共享仓 · {lbl}", "path": rp}
        elif cat == "scene" and "scene_core" not in cast_by_id:
            cast_by_id["scene_core"] = {"label": f"共享仓 · {lbl}", "path": rp}

    try:
        n_shots = int(str(shot_count or "4").strip())
    except ValueError:
        n_shots = 4
    beats = _build_story_beats(story_premise, n_shots)

    relay_items: list[dict[str, Any]] = []
    frames_ready: list[dict[str, Any]] = []
    completed = 0

    for beat in beats:
        refs = [cast_by_id[cid] for cid in beat["cast_refs"] if cid in cast_by_id]
        if not refs and cast_by_id:
            refs = list(cast_by_id.values())[:2]
        ref_note = (
            "Match exact facial identity, hair, and wardrobe of attached character/scene references. "
            if refs
            else ""
        )
        raw_item = {
            "id": beat["id"],
            "title": beat["title"],
            "category": "frame",
            "media_kind": "image",
            "prompt": (
                f"Photorealistic cinema keyframe still for short drama, {ar_tag}, {ref_note}"
                f"{beat['scene_en']}, {style['lighting']}, {style['lens']}, {style['color_grade']}, "
                f"crisp composition ready for image-to-video animation, no subtitles, no text overlay, no watermark."
            ),
            "prompt_zh": beat["zh"],
            "camera_notes": beat["camera_notes"],
            "motion_en": beat["motion_en"],
            "dialogue": beat["dialogue"],
            "duration_sec": beat["duration_sec"],
            "ref_images": refs,
            "required": True,
        }
        item = _apply_override(raw_item, overrides)
        merged, is_ok = _attach_relay_submission(item, relay_state)
        if is_ok:
            completed += 1
            frames_ready.append({
                "id": merged["id"],
                "title": merged["title"],
                "frame_path": merged["submitted_path"],
                "motion_en": merged.get("motion_en") or beat["motion_en"],
                "camera_notes": merged.get("camera_notes") or beat["camera_notes"],
                "dialogue": merged.get("dialogue") or beat["dialogue"],
                "duration_sec": merged.get("duration_sec") or beat["duration_sec"],
            })
        relay_items.append(merged)

    all_ready = completed >= len(relay_items)
    return {
        "ok": True,
        "episode_title": title,
        "visual_style": style["id"],
        "aspect_ratio": aspect_ratio,
        "external_tool_name": "Google Flow",
        "external_tool_url": "https://labs.google/flow",
        "vault_id": "drama-cast",
        "relay_mode": "image",
        "relay_status": "ready" if all_ready else "awaiting_human",
        "relay_completed": completed,
        "relay_total": len(relay_items),
        "cast_refs_bound": len(cast_by_id),
        "relay_summary": (
            f"全部 {completed}/{len(relay_items)} 镜首帧图已就位，可直接进入第 3 步 Google Flow 图生视频（I2V）！"
            if all_ready
            else f"已挂载 {len(cast_by_id)} 张定妆参考图，首帧已回填 {completed}/{len(relay_items)}；在 Flow 生成每镜首帧图后拖入或扫描下载目录一键回填。"
        ),
        "relay_items": relay_items,
        "frames": frames_ready,
    }


@mcp.tool()
def plan_i2v_clips_relay(
    frames_pack: dict[str, Any],
    visual_style: str = "neon-noir",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """Step 3 (Human Relay): Pair each approved first-frame PNG with Veo I2V motion prompt and collect .mp4 clips."""
    style = _load_style(visual_style)
    overrides = _load_overrides()
    relay_state = _load_relay_state("flow_video_clips")
    strategy = _load_step_strategy("flow_video_clips")
    veo_mode = str(strategy.get("mode") or "veo3_audio")
    title = str((frames_pack or {}).get("episode_title") or "午夜未来小票")

    frames: list[dict[str, Any]] = []
    if isinstance(frames_pack, dict) and isinstance(frames_pack.get("frames"), list) and frames_pack["frames"]:
        frames = frames_pack["frames"]
    else:
        # 若前步被预设旁路，从已持久化的 storyboard_frames 接力仓或默认节拍恢复清单
        fb_state = _load_relay_state("storyboard_frames")
        default_beats = _build_story_beats("", 4)
        for beat in default_beats:
            st = fb_state.get(beat["id"]) if isinstance(fb_state, dict) else None
            fp = str(st.get("file_path") or "") if isinstance(st, dict) else ""
            frames.append({
                "id": beat["id"],
                "title": beat["title"],
                "frame_path": fp,
                "motion_en": beat["motion_en"],
                "camera_notes": beat["camera_notes"],
                "dialogue": beat["dialogue"],
                "duration_sec": beat["duration_sec"],
            })

    audio_cue = (
        "Natural atmospheric ambient sound only (rain on glass, distant traffic hum, thermal printer buzz), no background music."
        if veo_mode == "veo3_audio"
        else "Silent cinematic motion focus, clean lip stillness for post-production Chinese voiceover."
    )

    relay_items: list[dict[str, Any]] = []
    video_clips: list[dict[str, Any]] = []
    completed = 0

    for fr in frames:
        sid = str(fr.get("id") or f"shot_{len(relay_items)+1:02d}")
        fp = str(fr.get("frame_path") or "").strip()
        refs = [{"label": "本镜首帧图（传给 Flow）", "path": fp}] if fp and Path(fp).is_file() else []
        raw_item = {
            "id": sid,
            "title": str(fr.get("title") or sid),
            "category": "clip",
            "media_kind": "video",
            "prompt": (
                f"Image-to-video cinematic shot from the exact starting frame ({aspect_ratio}): "
                f"{fr.get('motion_en') or 'Subtle cinematic camera push-in with natural character micro-expressions.'} "
                f"Maintain strict facial identity, lighting, and costume continuity from frame 1. "
                f"Motion style: {style['motion_style']}. {audio_cue} No text, no watermark."
            ),
            "prompt_zh": f"上传左侧「本镜首帧图」到 Google Flow Frames-to-Video，再复制英文运镜词生成约 {fr.get('duration_sec', 5)}s 片段。",
            "camera_notes": str(fr.get("camera_notes") or ""),
            "dialogue": str(fr.get("dialogue") or ""),
            "duration_sec": float(fr.get("duration_sec") or 5.0),
            "ref_images": refs,
            "required": True,
        }
        item = _apply_override(raw_item, overrides)
        merged, is_ok = _attach_relay_submission(item, relay_state)
        if is_ok:
            completed += 1
            video_clips.append({
                "id": merged["id"],
                "title": merged["title"],
                "video_path": merged["submitted_path"],
                "dialogue": merged.get("dialogue") or "",
                "duration_sec": float(merged.get("duration_sec") or 5.0),
            })
        relay_items.append(merged)

    all_ready = completed >= len(relay_items) and len(relay_items) > 0
    return {
        "ok": True,
        "episode_title": title,
        "aspect_ratio": aspect_ratio,
        "external_tool_name": "Google Flow (Veo I2V)",
        "external_tool_url": "https://labs.google/flow",
        "relay_mode": "video",
        "relay_status": "ready" if all_ready else "awaiting_human",
        "relay_completed": completed,
        "relay_total": len(relay_items),
        "relay_summary": (
            f"全部 {completed}/{len(relay_items)} 段 Google Flow 视频片段已就位，即将自动进入第 4 步 FFmpeg 剪辑配音成片！"
            if all_ready
            else f"视频片段已回传 {completed}/{len(relay_items)}；在 Google Flow 生成每镜 .mp4 后点「📥 扫描最新下载」一键按顺序填入，全部齐备点「继续往下跑」即自动成片。"
        ),
        "relay_items": relay_items,
        "video_clips": video_clips,
    }


def _find_binary(name: str) -> str:
    found = shutil.which(name)
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or os.environ.get("HOME") or Path.home())
    ext = ".exe" if os.name == "nt" else ""
    candidates = [
        home / "tools" / "ffmpeg" / "bin" / f"{name}{ext}",
        Path(r"C:\Users\Holo\tools\ffmpeg\bin") / f"{name}{ext}",
        Path(r"C:\ffmpeg\bin") / f"{name}{ext}",
        Path(r"C:\Program Files\ffmpeg\bin") / f"{name}{ext}",
    ]
    for cand in candidates:
        if cand.is_file():
            return str(cand)
    raise RuntimeError(f"未找到 `{name}` 可执行程序，请确认本机已安装 FFmpeg。")


def _probe_video(ffprobe: str, path: Path) -> tuple[float, bool]:
    res = subprocess.run(
        [
            ffprobe,
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type",
            "-of",
            "json",
            str(path),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    dur = 4.5
    has_audio = False
    try:
        info = json.loads(res.stdout or "{}")
        d_raw = info.get("format", {}).get("duration")
        if d_raw is not None:
            dur = max(0.5, float(d_raw))
        for st in info.get("streams") or []:
            if st.get("codec_type") == "audio":
                has_audio = True
    except Exception:
        pass
    return dur, has_audio


def _load_cjk_font(size: int):
    from PIL import ImageFont

    cands = [
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\NotoSansSC-VF.ttf",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    ]
    for p in cands:
        if Path(p).is_file():
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                continue
    return ImageFont.load_default()


def _render_subtitle_png(text: str, width: int, height: int, out_png: Path) -> None:
    from PIL import Image, ImageDraw

    img = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    clean = (text or "").strip()
    if not clean:
        img.save(out_png)
        return
    draw = ImageDraw.Draw(img)
    is_vertical = height > width
    font_size = int(width * 0.044) if is_vertical else int(height * 0.046)
    font = _load_cjk_font(max(24, min(56, font_size)))
    max_chars = 16 if is_vertical else 28

    lines: list[str] = []
    cur = ""
    for ch in clean:
        cur += ch
        if len(cur) >= max_chars or (len(cur) >= max_chars - 4 and ch in "，。！？；—"):
            lines.append(cur)
            cur = ""
    if cur:
        lines.append(cur)
    lines = lines[:2]

    line_sizes = []
    for ln in lines:
        bbox = draw.textbbox((0, 0), ln, font=font)
        line_sizes.append((bbox[2] - bbox[0], bbox[3] - bbox[1]))
    pad_x, pad_y, gap = 28, 16, 10
    box_w = max(w for w, _ in line_sizes) + pad_x * 2
    box_h = sum(h for _, h in line_sizes) + gap * (len(lines) - 1) + pad_y * 2
    bx0 = (width - box_w) // 2
    by0 = int(height * (0.81 if is_vertical else 0.83)) - box_h // 2

    draw.rounded_rectangle(
        [bx0, by0, bx0 + box_w, by0 + box_h],
        radius=16,
        fill=(14, 16, 24, 186),
        outline=(255, 255, 255, 42),
        width=2,
    )
    y = by0 + pad_y
    for ln, (lw, lh) in zip(lines, line_sizes):
        tx = (width - lw) // 2
        draw.text((tx + 2, y + 2), ln, font=font, fill=(0, 0, 0, 210))
        draw.text((tx, y), ln, font=font, fill=(255, 252, 244, 255))
        y += lh + gap

    img.save(out_png)


def _synthesize_shot_voice(text: str, voice_name: str, out_mp3: Path) -> bool:
    clean = (text or "").strip()
    if not clean:
        return False
    try:
        import edge_tts

        async def _go() -> None:
            comm = edge_tts.Communicate(text=clean, voice=voice_name, rate="+6%")
            await comm.save(str(out_mp3))

        asyncio.run(_go())
        return out_mp3.is_file() and out_mp3.stat().st_size > 200
    except Exception:
        return False


def _fmt_srt_time(sec: float) -> str:
    ms = max(0, int(round(sec * 1000)))
    h, rem = divmod(ms, 3_600_000)
    m, rem = divmod(rem, 60_000)
    s, ms_rem = divmod(rem, 1000)
    return f"{h:02d}:{m:02d}:{s:02d},{ms_rem:03d}"


@mcp.tool()
def assemble_drama_video(
    clips_pack: dict[str, Any],
    aspect_ratio: str = "9:16",
    audio_mode: str = "edge_tts_mix",
    voice_name: str = "zh-CN-YunxiNeural",
) -> dict[str, Any]:
    """Step 4 (Automated FFmpeg + Edge-TTS): Normalize, subtitle, voice-mix, and concatenate returned Flow .mp4 clips."""
    ffmpeg = _find_binary("ffmpeg")
    ffprobe = _find_binary("ffprobe")

    clips: list[dict[str, Any]] = []
    title = "午夜未来小票"
    if isinstance(clips_pack, dict):
        title = str(clips_pack.get("episode_title") or title)
        if isinstance(clips_pack.get("video_clips"), list):
            clips = [c for c in clips_pack["video_clips"] if isinstance(c, dict) and c.get("video_path")]

    # 支持「仅后制重剪」预设跳过前 3 步：直接读取已回传的 flow_video_clips 接力状态
    if not clips:
        st_map = _load_relay_state("flow_video_clips")
        overrides = _load_overrides()
        default_beats = _build_story_beats("", 6)
        beat_by_id = {b["id"]: b for b in default_beats}
        for sid in sorted(st_map.keys()):
            rec = st_map[sid]
            if not isinstance(rec, dict):
                continue
            vp = str(rec.get("file_path") or "").strip()
            if vp and Path(vp).is_file():
                b = beat_by_id.get(sid, {})
                ov = overrides.get(sid, {}) if isinstance(overrides.get(sid), dict) else {}
                clips.append({
                    "id": sid,
                    "title": str(ov.get("title") or b.get("title") or sid),
                    "video_path": vp,
                    "dialogue": str(ov.get("dialogue") or b.get("dialogue") or ""),
                    "duration_sec": float(ov.get("duration_sec") or b.get("duration_sec") or 4.8),
                })

    valid_clips = [c for c in clips if Path(str(c.get("video_path") or "")).is_file()]
    if not valid_clips:
        raise RuntimeError(
            "尚未收到任何 Google Flow 视频片段 (.mp4)。请先在第 3 步「首帧图生视频 I2V」接力工作台拖入或扫描下载目录填入至少 1 段 .mp4 后再剪辑成片。"
        )

    out_dir = HERE / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    work_dir = out_dir / f".work_{stamp}"
    work_dir.mkdir(parents=True, exist_ok=True)

    target_w, target_h = (1920, 1080) if (aspect_ratio or "").strip() == "16:9" else (1080, 1920)
    seg_paths: list[Path] = []
    chapters: list[dict[str, Any]] = []
    srt_lines: list[str] = []
    cur_t = 0.0
    tts_used_count = 0

    for idx, clip in enumerate(valid_clips):
        src_mp4 = Path(str(clip["video_path"]))
        clip_dur, has_audio = _probe_video(ffprobe, src_mp4)
        dialogue = str(clip.get("dialogue") or "").strip()

        sub_png = work_dir / f"sub_{idx+1:02d}.png"
        _render_subtitle_png(dialogue, target_w, target_h, sub_png)

        tts_mp3 = work_dir / f"tts_{idx+1:02d}.mp3"
        has_tts = False
        if audio_mode in ("edge_tts_mix", "tts_only") and dialogue:
            has_tts = _synthesize_shot_voice(dialogue, voice_name, tts_mp3)
            if has_tts:
                tts_used_count += 1

        seg_out = work_dir / f"seg_{idx+1:02d}.mp4"
        v_chain = (
            f"[0:v]scale={target_w}:{target_h}:force_original_aspect_ratio=increase,"
            f"crop={target_w}:{target_h},fps=24,setsar=1,format=rgba[base];"
            f"[base][1:v]overlay=0:0:shortest=1,format=yuv420p[vout]"
        )

        cmd = [ffmpeg, "-nostdin", "-y", "-i", str(src_mp4), "-loop", "1", "-i", str(sub_png)]
        if has_tts:
            cmd.extend(["-i", str(tts_mp3)])
            if audio_mode == "edge_tts_mix" and has_audio:
                a_chain = (
                    "[0:a]aresample=48000,aformat=channel_layouts=stereo,volume=0.28[bg];"
                    "[2:a]aresample=48000,aformat=channel_layouts=stereo,volume=1.15[vo];"
                    "[bg][vo]amix=inputs=2:duration=first:dropout_transition=0.2[aout]"
                )
            else:
                a_chain = "[2:a]aresample=48000,aformat=channel_layouts=stereo,apad[aout]"
            filter_complex = f"{v_chain};{a_chain}"
            cmd.extend(["-filter_complex", filter_complex, "-map", "[vout]", "-map", "[aout]"])
        elif has_audio:
            a_chain = "[0:a]aresample=48000,aformat=channel_layouts=stereo[aout]"
            filter_complex = f"{v_chain};{a_chain}"
            cmd.extend(["-filter_complex", filter_complex, "-map", "[vout]", "-map", "[aout]"])
        else:
            cmd.extend(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"])
            filter_complex = v_chain
            cmd.extend(["-filter_complex", filter_complex, "-map", "[vout]", "-map", "2:a"])

        cmd.extend([
            "-t", f"{clip_dur:.3f}",
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2",
            "-shortest",
            str(seg_out),
        ])
        proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
        if proc.returncode != 0 or not seg_out.is_file():
            raise RuntimeError(f"FFmpeg 处理镜头 #{idx+1} 失败：{proc.stderr[-600:]}")

        seg_paths.append(seg_out)
        chapters.append({
            "index": idx + 1,
            "id": clip.get("id") or f"shot_{idx+1:02d}",
            "label": clip.get("title") or f"镜头 #{idx+1}",
            "dialogue": dialogue,
            "start_sec": round(cur_t, 2),
            "duration_sec": round(clip_dur, 2),
            "timecode": f"{cur_t:.1f}s - {cur_t + clip_dur:.1f}s",
            "source_clip": str(src_mp4),
        })
        if dialogue:
            srt_lines.append(
                f"{len(srt_lines)+1}\n{_fmt_srt_time(cur_t)} --> {_fmt_srt_time(cur_t + clip_dur)}\n{dialogue}\n"
            )
        cur_t += clip_dur

    concat_list = work_dir / "concat.txt"
    concat_body = "\n".join(
        "file '{}'".format(str(p.resolve()).replace("\\", "/").replace("'", "'\\''"))
        for p in seg_paths
    )
    concat_list.write_text(concat_body, encoding="utf-8")

    final_mp4 = out_dir / f"drama_final_{stamp}.mp4"
    c_proc = subprocess.run(
        [
            ffmpeg, "-nostdin", "-y",
            "-f", "concat", "-safe", "0", "-i", str(concat_list),
            "-c", "copy", "-movflags", "+faststart",
            str(final_mp4),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    if c_proc.returncode != 0 or not final_mp4.is_file():
        raise RuntimeError(f"FFmpeg 拼接最终短剧失败：{c_proc.stderr[-600:]}")

    cover_png = out_dir / f"drama_cover_{stamp}.png"
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-ss", "0.2", "-i", str(final_mp4), "-vframes", "1", str(cover_png)],
        capture_output=True,
        check=False,
    )
    srt_path = out_dir / f"drama_subtitles_{stamp}.srt"
    srt_path.write_text("\n".join(srt_lines), encoding="utf-8")

    total_dur, _ = _probe_video(ffprobe, final_mp4)
    manifest_path = out_dir / f"drama_manifest_{stamp}.json"
    result = {
        "ok": True,
        "title": f"{title}（短剧成片）",
        "episode_title": title,
        "resolution": f"{target_w}x{target_h} ({aspect_ratio})",
        "duration_sec": round(total_dur, 2),
        "clip_count": len(valid_clips),
        "slide_count": len(valid_clips),
        "audio_mode": audio_mode,
        "voice_label": VOICE_LABELS.get(voice_name, voice_name) if tts_used_count else "Flow 原声 / 环境音",
        "tts_clips_synthesized": tts_used_count,
        "video_path": str(final_mp4.resolve()),
        "cover_path": str(cover_png.resolve()) if cover_png.is_file() else "",
        "srt_path": str(srt_path.resolve()),
        "manifest_path": str(manifest_path.resolve()),
        "chapters": chapters,
        "chapters_summary": " → ".join(c["label"] for c in chapters),
    }
    manifest_path.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    shutil.rmtree(work_dir, ignore_errors=True)
    return result


if __name__ == "__main__":
    mcp.run()
