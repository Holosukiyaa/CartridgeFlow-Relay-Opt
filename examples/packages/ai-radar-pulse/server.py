"""Thin FastMCP entrypoint for ai-radar-pulse（7 间透明子房 · Gemini Decision 2 红线一票否决 + 大众关注度排榜 + 一手溯源实拍取证）."""

from __future__ import annotations

from typing import Any

from mcp.server.fastmcp import FastMCP

from rooms.room01_crawl import crawl_live_sources as _crawl_live_sources
from rooms.room02_redline import decision_redline_gate as _decision_redline_gate
from rooms.room03_rank import decision_attention_rank as _decision_attention_rank
from rooms.room04_trace import trace_origin_and_quotes as _trace_origin_and_quotes
from rooms.room05_evidence import capture_web_evidence as _capture_web_evidence
from rooms.room06_distill import ai_verify_and_distill as _ai_verify_and_distill
from rooms.room07_store import archive_news_evidence as _archive_news_evidence

mcp = FastMCP("ai-radar-pulse", log_level="ERROR")


@mcp.tool()
def crawl_live_sources(
    source_profile: str = "all_frontier",
    focus_keywords: str = "",
) -> dict[str, Any]:
    """房 01 · 并发采集官方首发、AI 名人直发原帖、HN、HF 今日论文与 GitHub 24h 新库/正式发版。"""
    return _crawl_live_sources(source_profile, focus_keywords)


@mcp.tool()
def decision_redline_gate(
    crawl_pack: dict[str, Any],
    max_age_hours: str = "24",
) -> dict[str, Any]:
    """房 02（第一道机制）· 24h 时效断头台 + 读取红线规则仓由 Gemini Decision 2 一票否决软广与个人玩具水帖。"""
    return _decision_redline_gate(crawl_pack, max_age_hours)


@mcp.tool()
def decision_attention_rank(
    redline_pack: dict[str, Any],
    focus_keywords: str = "",
    min_value_score: str = "7.2",
) -> dict[str, Any]:
    """房 03（第二道机制）· 读取关注度权重仓由 Gemini Decision 2 按国民关注度（OpenAI/Google/巨头优先）× 含金量排总榜取第 1 名。"""
    return _decision_attention_rank(redline_pack, focus_keywords, min_value_score)


@mcp.tool()
def trace_origin_and_quotes(
    ranked_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 04 · 针对总榜 #1 穿透二手报道锁定一手发源地 URL，提取名人/当事人/一线开发者原话证据。"""
    return _trace_origin_and_quotes(ranked_pack)


@mcp.tool()
def capture_web_evidence(
    traced_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 05 · 无头浏览器并行实拍一手网页与原话现场截图，并用 Gemini Decision 2 多模态看图检验视觉红线。"""
    return _capture_web_evidence(traced_pack)


@mcp.tool()
def ai_verify_and_distill(
    evidence_pack: dict[str, Any],
    focus_keywords: str = "",
    ai_mode: str = "auto_deepseek_gemini",
    min_value_score: str = "7.2",
) -> dict[str, Any]:
    """房 06 · 基于 Decision 2 校准价值分提炼有现场感的中文标题、精准直译人物原话与三点核查事实。"""
    return _ai_verify_and_distill(evidence_pack, focus_keywords, ai_mode, min_value_score)


@mcp.tool()
def archive_news_evidence(
    verified_pack: dict[str, Any],
) -> dict[str, Any]:
    """房 07 · 原子入库 radar.db，输出一手网页实拍证据图、双栏证据档案卡 PNG 与完整新闻素材稿 MD。"""
    return _archive_news_evidence(verified_pack)


if __name__ == "__main__":
    mcp.run()
