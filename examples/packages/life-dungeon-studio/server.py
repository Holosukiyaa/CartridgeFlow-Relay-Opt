"""Thin FastMCP entrypoint for life-dungeon-studio（6 间透明子房 · 人生副本 V2 原料消料与锁脸漫剧制片厂）."""

from __future__ import annotations

from typing import Any

from mcp.server.fastmcp import FastMCP

from rooms.room01_pickup import pickup_dungeon_material as _pickup_dungeon_material
from rooms.room02_script_gate import draft_and_audit_six_acts as _draft_and_audit_six_acts
from rooms.room03_cast_panels import render_locked_manga_panels as _render_locked_manga_panels
from rooms.room04_audio_clock import synthesize_drama_audio as _synthesize_drama_audio
from rooms.room05_render_drama import render_drama_mp4 as _render_drama_mp4
from rooms.room06_verify_commit import verify_and_commit_dungeon as _verify_and_commit_dungeon

mcp = FastMCP("life-dungeon-studio", log_level="ERROR")


@mcp.tool()
def pickup_dungeon_material(
    pick_mode: str = "next_ready",
    material_override: str = "",
) -> dict[str, Any]:
    """房 01 · 从 6 套高质量人生副本原料仓（及上游 arsenal.db）按序提取 1 条未拍原料。"""
    return _pickup_dungeon_material(pick_mode, material_override)


@mcp.tool()
def draft_and_audit_six_acts(
    material_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 02 · 扩写 12 镜第二人称六幕双轨剧本，并强制通过 5 大铁律反说教质检门禁。"""
    return _draft_and_audit_six_acts(material_pack)


@mcp.tool()
def render_locked_manga_panels(
    script_pack: dict[str, Any],
    visual_mode: str = "nano_banana_3",
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """房 03 · 用 Nano Banana 3 先锁主角+温情道具定妆，再 3 路并发连画 12 镜写实国漫并叠印现实 UI 道具。"""
    return _render_locked_manga_panels(script_pack, visual_mode, aspect_ratio)


@mcp.tool()
def synthesize_drama_audio(
    script_pack: dict[str, Any],
    audio_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """房 04 · 配音定钟（Gemini 3.8 Flash TTS Charon），叠加六幕情绪 BGM 与第 5 幕硬切彻底静音混音。"""
    return _synthesize_drama_audio(script_pack, audio_mode)


@mcp.tool()
def render_drama_mp4(
    script_pack: dict[str, Any],
    panels_pack: dict[str, Any],
    audio_pack: dict[str, Any],
    aspect_ratio: str = "9:16",
) -> dict[str, Any]:
    """房 05 · 施加 30fps Ken Burns 运镜、第 1 幕故障闪切与无孤字平衡字幕，压制 1080p 成片与高清封面。"""
    return _render_drama_mp4(script_pack, panels_pack, audio_pack, aspect_ratio)


@mcp.tool()
def verify_and_commit_dungeon(
    video_pack: dict[str, Any],
    pick_mode: str = "next_ready",
) -> dict[str, Any]:
    """房 06 · ffprobe 硬核验收成片，回写 dungeon_bank.db 标记原料已消化，输出双轨剧本与发布文案 MD。"""
    return _verify_and_commit_dungeon(video_pack, pick_mode)


if __name__ == "__main__":
    mcp.run()
