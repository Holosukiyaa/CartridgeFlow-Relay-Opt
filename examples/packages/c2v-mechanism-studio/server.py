"""Thin FastMCP entrypoint for c2v-mechanism-studio（5 间透明子房 · 下游 C2V 程序化机制动画制片厂）."""

from __future__ import annotations

from typing import Any

from mcp.server.fastmcp import FastMCP

from rooms.room01_pickup import pickup_c2v_feedstock as _pickup_c2v_feedstock
from rooms.room02_script import compose_c2v_storyboard as _compose_c2v_storyboard
from rooms.room03_voice import synthesize_c2v_audio as _synthesize_c2v_audio
from rooms.room04_render import render_c2v_video as _render_c2v_video
from rooms.room05_commit import verify_and_commit_episode as _verify_and_commit_episode

mcp = FastMCP("c2v-mechanism-studio", log_level="ERROR")


@mcp.tool()
def pickup_c2v_feedstock(
    pick_mode: str = "next_ready",
    seed_override: str = "",
) -> dict[str, Any]:
    """房 01 · 直连 viral-kernel-forge 的 arsenal.db 原料仓，提取 1 条未消化 2D C2V 原料。"""
    return _pickup_c2v_feedstock(pick_mode, seed_override)


@mcp.tool()
def compose_c2v_storyboard(
    feedstock: dict[str, Any],
    aspect_ratio: str = "16:9",
    theme: str = "obsidian-gold",
) -> dict[str, Any]:
    """房 02 · 将原料编译为 5 幕结构化 C2V storyboard.json（含口播短句、博弈参数与模拟场景指令）。"""
    return _compose_c2v_storyboard(feedstock, aspect_ratio, theme)


@mcp.tool()
def synthesize_c2v_audio(
    storyboard: dict[str, Any],
    voice_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """房 03 · 以配音为时钟：生成中文解说人声 + 立体声脉冲底噪与卡点音效，锁定每幕毫秒时间轴与 SRT。"""
    return _synthesize_c2v_audio(storyboard, voice_mode)


@mcp.tool()
def render_c2v_video(
    timed_plan: dict[str, Any],
    aspect_ratio: str = "16:9",
    theme: str = "obsidian-gold",
) -> dict[str, Any]:
    """房 04 · 调用 Node 22 + 无头 Chrome Canvas 2D 确定性 frame(t) 引擎渲染 1080p MP4、封面与 6 格抽帧接触表。"""
    return _render_c2v_video(timed_plan, aspect_ratio, theme)


@mcp.tool()
def verify_and_commit_episode(
    render_pack: dict[str, Any],
    pick_mode: str = "next_ready",
) -> dict[str, Any]:
    """房 05 · ffprobe 硬核验收成片参数，回写 arsenal.db 标记原料已消化，输出发布文案 MD。"""
    return _verify_and_commit_episode(render_pack, pick_mode)


if __name__ == "__main__":
    mcp.run()
