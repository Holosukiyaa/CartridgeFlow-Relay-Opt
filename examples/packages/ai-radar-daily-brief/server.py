"""AI 晨报 · 雷达实拍证据与 13 动效制片厂 MCP Server（5 房间透明流水线）。"""

from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

from mcp.server.fastmcp import FastMCP

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from rooms.room01_select import select_radar_stories as _room01_select
from rooms.room02_script import compose_editorial_script as _room02_script
from rooms.room03_choreograph import choreograph_motion_shots as _room03_choreo
from rooms.room04_voice import synthesize_news_voice as _room04_voice
from rooms.room05_render import render_and_commit_brief as _room05_render

mcp = FastMCP("ai-daily-brief", log_level="ERROR")


@mcp.tool()
def select_radar_stories(story_count: str = "6", pick_mode: str = "unbroadcast_top") -> dict[str, Any]:
    """01 · 从共享 radar.db 证据素材仓按 L3/L2 关注度梯队提料并自动防重排片。"""
    return _room01_select(story_count=story_count, pick_mode=pick_mode)


@mcp.tool()
def compose_editorial_script(selection: dict[str, Any], editorial_style: str = "crisp_anchor") -> dict[str, Any]:
    """02 · 读取『晨报主编口播口径仓』，撰写点名引述人物原话的演播口播串词与双行高亮字幕。"""
    return _room02_script(selection=selection, editorial_style=editorial_style)


@mcp.tool()
def choreograph_motion_shots(editorial_pack: dict[str, Any], theme: str = "night-desk") -> dict[str, Any]:
    """03 · 将无广告网页实拍图与人物原话智能编入 Motion Lab 13 套 1080p 报刊动效分镜。"""
    return _room03_choreo(editorial_pack=editorial_pack, theme=theme)


@mcp.tool()
def synthesize_news_voice(
    deck: dict[str, Any],
    voice: str = "yunyang",
    editorial_style: str = "crisp_anchor",
) -> dict[str, Any]:
    """04 · 4 路并发神经配音，拼合自然呼吸气口并测算毫秒级字幕与章节时间轴。"""
    return _room04_voice(deck=deck, voice=voice, editorial_style=editorial_style)


@mcp.tool()
def render_and_commit_brief(
    deck: dict[str, Any],
    voice_plan: dict[str, Any],
    theme: str = "night-desk",
    pick_mode: str = "unbroadcast_top",
) -> dict[str, Any]:
    """05 · 合成 1080p@24fps 报刊成片、5 比例封面与 SRT，并回写 radar.db 防重播报账本。"""
    return _room05_render(deck=deck, voice_plan=voice_plan, theme=theme, pick_mode=pick_mode)


if __name__ == "__main__":
    mcp.run(transport="stdio")
