"""Thin FastMCP entrypoint for life-dungeon-drama (卡带房间制 · 7 颗原子步骤).

Zero monolithic business logic here — delegates cleanly to 4 isolated rooms:
  - rooms/room01_script.py : pick_topic_blueprint -> draft_six_act_script -> audit_five_iron_rules
  - rooms/room02_visual.py : lock_character_cast -> render_comic_panels
  - rooms/room03_audio.py  : produce_voice_and_bgm
  - rooms/room04_render.py : render_final_video
"""

from __future__ import annotations

from typing import Any

from mcp.server.fastmcp import FastMCP

from rooms.room01_script import (
    audit_five_iron_rules as _audit_five_iron_rules,
    draft_six_act_script as _draft_six_act_script,
    pick_topic_blueprint as _pick_topic_blueprint,
)
from rooms.room02_visual import (
    lock_character_cast as _lock_character_cast,
    render_comic_panels as _render_comic_panels,
)
from rooms.room03_audio import produce_voice_and_bgm as _produce_voice_and_bgm
from rooms.room04_render import render_final_video as _render_final_video

mcp = FastMCP("life-dungeon-drama")


@mcp.tool()
def pick_topic_blueprint(
    episode_topic: str = "ep01_civil_exam",
    custom_premise: str = "",
    duration_tier: str = "pilot_60s",
) -> dict[str, Any]:
    """房 01 · 步骤 1：从 12 集选题仓（或自定义梗概）锁定本集五要素蓝图（00:00钩子/主角/温情道具）。"""
    return _pick_topic_blueprint(episode_topic, custom_premise, duration_tier)


@mcp.tool()
def draft_six_act_script(blueprint_pack: dict[str, Any]) -> dict[str, Any]:
    """房 01 · 步骤 2：读取挂仓 skill/SKILL.md 与写作圣经，编排六幕双轨口播与分镜剧本。"""
    return _draft_six_act_script(blueprint_pack)


@mcp.tool()
def audit_five_iron_rules(script_pack: dict[str, Any]) -> dict[str, Any]:
    """房 01 · 步骤 3：独立质检门禁，逐条核验五大铁律、现实颗粒度密度与反说教黑名单。"""
    return _audit_five_iron_rules(script_pack)


@mcp.tool()
def lock_character_cast(
    audited_script: dict[str, Any],
    visual_mode: str = "auto_gemini_or_comic",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """房 02 · 步骤 4：生成或复用主角与核心温情道具定妆参考图，自动沉淀至共享仓 life-dungeon-cast。"""
    return _lock_character_cast(audited_script, visual_mode, aspect_ratio)


@mcp.tool()
def render_comic_panels(
    audited_script: dict[str, Any],
    cast_pack: dict[str, Any],
    visual_mode: str = "auto_gemini_or_comic",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """房 02 · 步骤 5：携带定妆参考图链式锁脸，通过 Nano Banana 3（带哈希缓存）批量出图并拼接触表。"""
    return _render_comic_panels(audited_script, cast_pack, visual_mode, aspect_ratio)


@mcp.tool()
def produce_voice_and_bgm(
    audited_script: dict[str, Any],
    audio_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """房 03 · 步骤 6：纯正文 Gemini 3.8 Flash TTS 男中音 + 48kHz 分幕情绪 BGM（第 5 幕硬切静音）。"""
    return _produce_voice_and_bgm(audited_script, audio_mode)


@mcp.tool()
def render_final_video(
    audited_script: dict[str, Any],
    panels_pack: dict[str, Any],
    audio_pack: dict[str, Any],
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """房 04 · 步骤 7：24fps 动态运镜、25 句逐句同步短剧字幕烧录与 1080p MP4 成片导出。"""
    return _render_final_video(audited_script, panels_pack, audio_pack, aspect_ratio)


if __name__ == "__main__":
    mcp.run()
