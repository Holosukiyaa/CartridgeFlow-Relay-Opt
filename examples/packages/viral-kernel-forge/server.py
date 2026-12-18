"""Thin FastMCP entrypoint for viral-kernel-forge（7 间透明子房 · 爆款作品选题与C2V做法逆向复刻厂）."""

from __future__ import annotations

from typing import Any

from mcp.server.fastmcp import FastMCP

from rooms.room01_crawl import crawl_viral_pool as _crawl_viral_pool
from rooms.room02_redline import decision_redline_gate as _decision_redline_gate
from rooms.room03_rank import decision_potential_rank as _decision_potential_rank
from rooms.room04_extract import extract_script_comments as _extract_script_comments
from rooms.room05_evidence import capture_hook_evidence as _capture_hook_evidence
from rooms.room06_forge import forge_kernel_feedstock as _forge_kernel_feedstock
from rooms.room07_store import archive_kernel_arsenal as _archive_kernel_arsenal

mcp = FastMCP("viral-kernel-forge", log_level="ERROR")


@mcp.tool()
def crawl_viral_pool(
    track_profile: str = "all_4_priority",
    vip_urls: str = "auto",
    focus_keywords: str = "",
) -> dict[str, Any]:
    """房 01 · 联动香港 VPS 探针与本机并发嗅探四大优先赛道（AI神器>搞钱>职场>心理）黑马候选及 VIP 定点吸功链接。"""
    return _crawl_viral_pool(track_profile, vip_urls, focus_keywords)


@mcp.tool()
def decision_redline_gate(
    crawl_pack: dict[str, Any],
    max_age_hours: str = "all_classic",
) -> dict[str, Any]:
    """房 02（第一道闸）· 去重与经典神作放行 + Gemini Decision 2 一票否决新闻工具盘点、真人实拍与卖课软广。"""
    return _decision_redline_gate(crawl_pack, max_age_hours)


@mcp.tool()
def decision_potential_rank(
    redline_pack: dict[str, Any],
    focus_keywords: str = "",
    min_kernel_score: str = "7.5",
) -> dict[str, Any]:
    """房 03（第二道闸）· Gemini Decision 2 按四赛道优先级梯度 × 黑马异动倍率 × 钩子与可量产迁移度排总榜取 #1。"""
    return _decision_potential_rank(redline_pack, focus_keywords, min_kernel_score)


@mcp.tool()
def extract_script_comments(
    ranked_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 04 · 对胜出样本（或 VIP 多样本组）免下载视频流秒抽完整口播字幕/正文 + Top 25 高赞网友痛点评论。"""
    return _extract_script_comments(ranked_pack)


@mcp.tool()
def capture_hook_evidence(
    extracted_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 05 · 拉取封面图 + 无头浏览器净版实拍原帖首屏视觉钩子，由 Decision 2 看图验真。"""
    return _capture_hook_evidence(extracted_pack)


@mcp.tool()
def forge_kernel_feedstock(
    evidence_pack: dict[str, Any],
    focus_keywords: str = "",
    forge_engine: str = "vt_deepseek_gemini",
    min_kernel_score: str = "7.5",
) -> dict[str, Any]:
    """房 06 · 调用 VT DeepSeek V4.1 Flash / Gemini 3.8 Flash 剥皮提炼『3秒钩子+槽位状态机+CF低成本产线蓝图』与『3颗脱敏选题净料』。"""
    return _forge_kernel_feedstock(evidence_pack, focus_keywords, forge_engine, min_kernel_score)


@mcp.tool()
def archive_kernel_arsenal(
    forged_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 07 · 原子入库 arsenal.db 与运行台待产队列 feedstock_queue.jsonl，输出双栏内核档案卡 PNG 与产线搭建蓝图 MD。"""
    return _archive_kernel_arsenal(forged_pack)


if __name__ == "__main__":
    mcp.run()
