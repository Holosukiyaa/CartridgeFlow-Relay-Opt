"""AI Daily Tech Video Cartridge MCP Server (relay.package/1).

4-stage observable pipeline:
1. fetch_ai_rss       - Fetch real AI tech news from RSS/Atom feeds.
2. search_ai_trends   - Run read-only web search via DeepSeek web_search_20250305 API.
3. write_daily_script - Compose lively "real news + personal commentary" script via OpenAI-compatible LLM.
4. render_daily_video - Windows native SAPI TTS + replaceable motion templates + Pillow/NumPy + FFmpeg editing.
"""

from __future__ import annotations

import concurrent.futures
import datetime as dt
import html
import json
import math
import os
import re
import subprocess
import tempfile
import time
import wave
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, TypedDict

import numpy as np
import requests
from mcp.server.fastmcp import FastMCP
from PIL import Image, ImageDraw, ImageFont

ROOT_DIR = Path(__file__).parent
FEEDS_CFG = json.loads((ROOT_DIR / "feeds.json").read_text(encoding="utf-8"))

mcp = FastMCP("AI Daily Video Studio", log_level="ERROR")


class RssOutput(TypedDict):
    fetched_at: str
    feed_count: int
    item_count: int
    items: list[dict[str, str]]


class SearchOutput(TypedDict):
    provider: str
    query: str
    result_count: int
    summary: str
    sources: list[dict[str, str]]


class ScriptOutput(TypedDict):
    model: str
    date_label: str
    episode_title: str
    opening_subtitle: str
    opening_hook: str
    outro_cta: str
    web_sources_count: int
    items: list[dict[str, Any]]


class VideoOutput(TypedDict):
    episode_title: str
    template_id: str
    template_name: str
    aspect: str
    duration_sec: float
    news_count: int
    web_sources_count: int
    voice_engine: str
    video_path: str
    cover_path: str
    script_path: str


def _clean_text(raw: str, max_len: int = 240) -> str:
    text = html.unescape(raw or "")
    text = re.sub(r"<[^>]+>", " ", text)
    text = re.sub(r"\s+", " ", text).strip()
    if len(text) > max_len:
        return text[: max_len - 1] + "…"
    return text


def _fetch_single_feed(feed: dict[str, Any]) -> list[dict[str, str]]:
    name = feed["name"]
    url = feed["url"]
    filter_ai = bool(feed.get("filter_ai", False))
    ai_keywords = (
        "ai", "llm", "gpt", "claude", "deepseek", "gemini", "openai", "anthropic",
        "nvidia", "英伟达", "模型", "大模型", "人工智能", "智能体", "agent", "算力", "芯片", "机器人",
    )
    results: list[dict[str, str]] = []
    try:
        resp = requests.get(
            url,
            headers={"User-Agent": "CartridgeFlow-Relay-AIDaily/1.0"},
            timeout=12,
        )
        if resp.status_code != 200:
            return []
        root = ET.fromstring(resp.content)
        # RSS 2.0 <item> or Atom <entry>
        nodes = root.findall(".//item")
        is_atom = False
        if not nodes:
            nodes = root.findall(".//{http://www.w3.org/2005/Atom}entry")
            is_atom = True
        for node in nodes[:15]:
            if is_atom:
                ns = "{http://www.w3.org/2005/Atom}"
                title = _clean_text(node.findtext(f"{ns}title") or "", 140)
                desc = _clean_text(
                    node.findtext(f"{ns}summary") or node.findtext(f"{ns}content") or "",
                    220,
                )
                pub = (node.findtext(f"{ns}updated") or node.findtext(f"{ns}published") or "")[:25]
                link_el = node.find(f"{ns}link")
                link = link_el.attrib.get("href", "") if link_el is not None else ""
            else:
                title = _clean_text(node.findtext("title") or "", 140)
                desc = _clean_text(node.findtext("description") or "", 220)
                pub = (node.findtext("pubDate") or "")[:25]
                link = (node.findtext("link") or "").strip()

            if not title:
                continue
            if filter_ai:
                hay = f"{title} {desc}".lower()
                if not any(kw in hay for kw in ai_keywords):
                    continue
            results.append(
                {
                    "source": name,
                    "title": title,
                    "summary": desc,
                    "published": pub,
                    "link": link[:180],
                }
            )
            if len(results) >= 4:
                break
    except Exception:
        return []
    return results


@mcp.tool()
def fetch_ai_rss(topic_focus: str, max_items: str) -> RssOutput:
    """Fetch recent real AI tech news from configured RSS/Atom feeds."""
    feeds = FEEDS_CFG.get("feeds", [])
    collected: list[dict[str, str]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        for batch in pool.map(_fetch_single_feed, feeds):
            collected.extend(batch)

    seen: set[str] = set()
    unique: list[dict[str, str]] = []
    for item in collected:
        key = item["title"].lower()[:50]
        if key not in seen:
            seen.add(key)
            unique.append(item)

    limit = max(6, min(14, int(max_items or "3") * 4))
    unique = unique[:limit]
    if not unique:
        raise RuntimeError("未能从真实 RSS 源抓取到有效 AI 新闻，请检查网络连接")

    return {
        "fetched_at": dt.datetime.now().strftime("%Y-%m-%d %H:%M"),
        "feed_count": len(feeds),
        "item_count": len(unique),
        "items": unique,
    }


@mcp.tool()
def search_ai_trends(topic_focus: str, rss_brief: dict[str, Any]) -> SearchOutput:
    """Use DeepSeek web_search_20250305 API ONLY for live web search of trending AI discussions."""
    search_key = os.environ.get("CF_SEARCH_API_KEY", "").strip()
    if not search_key:
        return {
            "provider": "deepseek-web-search-disabled",
            "query": topic_focus,
            "result_count": 0,
            "summary": "未配置 CF_SEARCH_API_KEY，跳过联网补充搜索。",
            "sources": [],
        }

    rss_titles = [it.get("title", "") for it in (rss_brief.get("items") or [])[:5]]
    query = f"最近几天 {topic_focus} 最新重磅动态 开发者和网友热议焦点"
    prompt = (
        f"请联网搜索并整理最近几天关于「{topic_focus}」大家最关心的 3 个热点动态与社区讨论观点。"
        f"已知部分 RSS 标题供参考避重或深挖：{'; '.join(rss_titles)}。"
        "请只给出真实事实要点、讨论争议点和来源媒体名称，简洁控制在 350 字内。"
    )

    resp = requests.post(
        "https://api.deepseek.com/anthropic/v1/messages",
        headers={
            "x-api-key": search_key,
            "anthropic-version": "2023-06-01",
            "content-type": "application/json",
        },
        json={
            "model": "deepseek-flash",
            "max_tokens": 900,
            "tools": [{"type": "web_search_20250305", "name": "web_search", "max_uses": 2}],
            "messages": [{"role": "user", "content": prompt}],
        },
        timeout=45,
    )
    if resp.status_code != 200:
        raise RuntimeError(f"DeepSeek 联网搜索失败 HTTP {resp.status_code}: {resp.text[:200]}")

    data = resp.json()
    summary_parts: list[str] = []
    sources: list[dict[str, str]] = []
    for block in data.get("content", []):
        btype = block.get("type")
        if btype == "text":
            txt = (block.get("text") or "").strip()
            if txt:
                summary_parts.append(txt)
        elif btype == "web_search_tool_result":
            for item in block.get("content", []):
                if item.get("type") == "web_search_result" and len(sources) < 6:
                    sources.append(
                        {
                            "title": _clean_text(item.get("title", ""), 90),
                            "site": _clean_text(item.get("site_name", ""), 30),
                            "snippet": _clean_text(item.get("snippet", ""), 140),
                            "url": (item.get("url") or "")[:160],
                        }
                    )

    return {
        "provider": "deepseek-web-search-only",
        "query": query,
        "result_count": len(sources),
        "summary": "\n".join(summary_parts)[:1200],
        "sources": sources,
    }


def _extract_json_block(text: str) -> dict[str, Any]:
    s = text.strip()
    m = re.search(r"```(?:json)?\s*(\{.*?\})\s*```", s, flags=re.S)
    if m:
        s = m.group(1)
    else:
        start = s.find("{")
        end = s.rfind("}")
        if start != -1 and end > start:
            s = s[start : end + 1]
    return json.loads(s)


@mcp.tool()
def write_daily_script(
    topic_focus: str,
    news_count: str,
    rss_data: dict[str, Any],
    web_trends: dict[str, Any],
) -> ScriptOutput:
    """Generate a lively, human-sounding AI tech daily video storyboard using configured LLM (e.g. gpt-6.1-sol)."""
    base_url = os.environ.get("CF_LLM_BASE_URL", "").strip().rstrip("/")
    api_key = os.environ.get("CF_LLM_API_KEY", "").strip()
    model = os.environ.get("CF_LLM_MODEL", "gpt-6.1-sol").strip()
    if not base_url or not api_key:
        raise RuntimeError("缺少 CF_LLM_BASE_URL 或 CF_LLM_API_KEY，无法调用大模型写稿")

    count = 4 if str(news_count).strip() == "4" else 3
    today = dt.datetime.now().strftime("%Y.%m.%d")

    rss_lines = []
    for idx, it in enumerate((rss_data.get("items") or [])[:10], 1):
        rss_lines.append(
            f"{idx}. [{it.get('source','')}] {it.get('title','')} | 摘要: {it.get('summary','')[:120]}"
        )
    web_summary = (web_trends.get("summary") or "")[:900]
    web_sources_count = int(web_trends.get("result_count") or 0)

    sys_prompt = (
        "你是一位爆款 AI 科技短视频主理人，擅长把枯燥科技资讯讲出极强「活人感」。\n"
        "风格要求：\n"
        "1. 每条新闻严格拆成两段：「真实报道」客观交代事实、公司和来龙去脉，绝不编造；「个人观点评价」像跟懂行朋友聊天一样给锐评、吐槽、行业暗线或对普通人的真实影响。\n"
        "2. 禁止 AI 腔（严禁出现“总而言之、综上所述、值得注意的是、让我们拭目以待、赋能、抓手”）。多用短句、口语、反问和接地气的比喻。\n"
        "3. 严格只输出合法 JSON，不要输出任何额外说明文字。"
    )
    user_prompt = (
        f"今天是 {today}，主题方向：{topic_focus}。请结合下面【真实 RSS 新闻】和【DeepSeek 联网搜到的热议素材】，"
        f"挑选最值得聊的 {count} 条真实新闻，写成一条约 55~75 秒的 AI 科技日报短视频分镜脚本。\n\n"
        f"【真实 RSS 新闻】\n" + "\n".join(rss_lines) + "\n\n"
        f"【DeepSeek 联网搜索热议补充】\n{web_summary}\n\n"
        "请严格返回如下 JSON 结构：\n"
        "{\n"
        '  "episode_title": "12~20字抓眼球的中文视频标题",\n'
        '  "opening_subtitle": "8~16字封面副标题",\n'
        '  "opening_hook": "25~42字极强活人感的开场口播（例如：兄弟们，今天AI圈又没消停……）",\n'
        '  "items": [\n'
        "    {\n"
        '      "tag": "4字标签如 重磅发布 / 行业热议 / 开源炸场 / 巨头博弈",\n'
        '      "headline": "12~22字醒目中文标题",\n'
        '      "source": "真实来源媒体名（如 TechCrunch / OpenAI / 量子位 / Reuters）",\n'
        '      "heat_score": 95,\n'
        '      "fact_bullets": ["事实要点1（16~28字）", "事实要点2（16~28字）"],\n'
        '      "opinion_quote": "18~34字一针见血的屏幕高亮锐评金句",\n'
        '      "narration_fact": "45~65字口语化真实报道口播，讲清发生了什么",\n'
        '      "narration_opinion": "45~68字活人感拉满的个人辣评与延伸思考"\n'
        "    }\n"
        "  ],\n"
        '  "outro_cta": "28~45字接地气收尾加抛给观众的讨论问题"\n'
        "}"
    )

    resp = requests.post(
        f"{base_url}/chat/completions",
        headers={
            "Authorization": f"Bearer {api_key}",
            "Content-Type": "application/json",
        },
        json={
            "model": model,
            "messages": [
                {"role": "system", "content": sys_prompt},
                {"role": "user", "content": user_prompt},
            ],
            "temperature": 0.8,
            "max_tokens": 2200,
        },
        timeout=60,
    )
    if resp.status_code != 200:
        raise RuntimeError(f"模型写稿失败 HTTP {resp.status_code}: {resp.text[:240]}")

    raw_content = resp.json()["choices"][0]["message"]["content"]
    parsed = _extract_json_block(raw_content)
    items = parsed.get("items") or []
    if len(items) < 2:
        raise RuntimeError("模型生成的分镜条数不足")

    normalized_items = []
    for idx, it in enumerate(items[:count], 1):
        bullets = [str(b).strip()[:48] for b in (it.get("fact_bullets") or []) if str(b).strip()][:2]
        if not bullets:
            bullets = [str(it.get("narration_fact", ""))[:36]]
        normalized_items.append(
            {
                "index": idx,
                "tag": str(it.get("tag") or "AI热点")[:10],
                "headline": str(it.get("headline") or f"热点 {idx}")[:34],
                "source": str(it.get("source") or "AI 科技资讯")[:26],
                "heat_score": max(80, min(99, int(it.get("heat_score") or 92))),
                "fact_bullets": bullets,
                "opinion_quote": str(it.get("opinion_quote") or "")[:64],
                "narration_fact": str(it.get("narration_fact") or "")[:140],
                "narration_opinion": str(it.get("narration_opinion") or "")[:150],
            }
        )

    return {
        "model": model,
        "date_label": f"{today} · AI 科技日报",
        "episode_title": str(parsed.get("episode_title") or "今日 AI 科技日报")[:34],
        "opening_subtitle": str(parsed.get("opening_subtitle") or "真实报道 + 活人锐评")[:28],
        "opening_hook": str(parsed.get("opening_hook") or "大家好，带你一分钟刷完今天AI圈最值得聊的事。")[:110],
        "outro_cta": str(parsed.get("outro_cta") or "这几件事里你最看好哪一个？评论区聊聊你的真实体感。")[:110],
        "web_sources_count": web_sources_count,
        "items": normalized_items,
    }


# ==================== Step 4: Windows TTS + Replaceable Motion Templates + FFmpeg ====================

def _font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    win_root = os.environ.get("SystemRoot", r"C:\Windows")
    candidates = (
        [Path(win_root) / "Fonts" / "msyhbd.ttc", Path(win_root) / "Fonts" / "simhei.ttf"]
        if bold
        else [Path(win_root) / "Fonts" / "msyh.ttc", Path(win_root) / "Fonts" / "simsun.ttc"]
    )
    for p in candidates:
        if p.exists():
            return ImageFont.truetype(str(p), size=size)
    return ImageFont.load_default()


def _wrap_text(draw: ImageDraw.ImageDraw, text: str, font: ImageFont.FreeTypeFont, max_w: int, max_lines: int = 3) -> list[str]:
    lines: list[str] = []
    cur = ""
    for ch in text.replace("\n", " ").strip():
        cand = cur + ch
        if draw.textlength(cand, font=font) <= max_w:
            cur = cand
        else:
            if cur:
                lines.append(cur)
                if len(lines) >= max_lines:
                    lines[-1] = lines[-1][:-1] + "…"
                    return lines
            cur = ch
    if cur:
        lines.append(cur)
    return lines[:max_lines]


def _split_subtitles(text: str, max_chars: int = 18) -> list[str]:
    parts = [p.strip() for p in re.split(r"[，。！？；：、,.!?;]+", text) if p.strip()]
    chunks: list[str] = []
    for p in parts:
        while len(p) > max_chars:
            chunks.append(p[:max_chars])
            p = p[max_chars:]
        if p:
            chunks.append(p)
    return chunks or [text[:max_chars]]


def _synthesize_windows_tts(segments: list[tuple[str, str]], voice_rate: str, work_dir: Path) -> tuple[list[Path], str]:
    """Use Windows native System.Speech (Microsoft Huihui Desktop) to synthesize all WAV segments in one call."""
    rate_map = {"calm": -1, "normal": 1, "fast": 3}
    rate = rate_map.get(voice_rate, 1)
    manifest_in = work_dir / "tts_jobs.json"
    jobs = []
    out_paths: list[Path] = []
    for seg_id, text in segments:
        wav_path = work_dir / f"{seg_id}.wav"
        out_paths.append(wav_path)
        jobs.append({"text": text, "out": str(wav_path)})
    manifest_in.write_text(json.dumps(jobs, ensure_ascii=False), encoding="utf-8")

    ps_script = work_dir / "run_tts.ps1"
    ps_script.write_text(
        f"""
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$chosen = $null
foreach ($v in $synth.GetInstalledVoices()) {{
  if ($v.VoiceInfo.Culture.Name -like 'zh*') {{
    $chosen = $v.VoiceInfo.Name
    break
  }}
}}
if ($chosen) {{ $synth.SelectVoice($chosen) }}
$synth.Rate = {rate}
$synth.Volume = 100
$jobs = Get-Content -Raw -Encoding UTF8 '{str(manifest_in).replace("'", "''")}' | ConvertFrom-Json
foreach ($j in $jobs) {{
  $synth.SetOutputToWaveFile($j.out)
  $synth.Speak($j.text)
}}
$synth.SetOutputToNull()
$synth.Dispose()
Write-Output ($chosen ? $chosen : 'Windows Default SAPI')
""".replace("($chosen ? $chosen : 'Windows Default SAPI')", "$(if ($chosen) { $chosen } else { 'Windows Default SAPI' })"),
        encoding="utf-8-sig",
    )
    sys_root = os.environ.get("SystemRoot", r"C:\Windows")
    ps_exe = str(Path(sys_root) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe")
    proc = subprocess.run(
        [ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_script)],
        capture_output=True,
        text=True,
        timeout=90,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"Windows 原生配音失败: {proc.stderr.strip() or proc.stdout.strip()}")
    voice_name = (proc.stdout.strip().splitlines() or ["Microsoft Huihui Desktop"])[-1]
    return out_paths, voice_name


def _wav_duration_and_envelope(wav_path: Path, fps: int) -> tuple[float, list[float]]:
    with wave.open(str(wav_path), "rb") as wf:
        n_channels = wf.getnchannels()
        sampwidth = wf.getsampwidth()
        framerate = wf.getframerate()
        n_frames = wf.getnframes()
        raw = wf.readframes(n_frames)
    duration = max(0.8, n_frames / float(framerate))
    dtype = np.int16 if sampwidth == 2 else np.uint8
    samples = np.frombuffer(raw, dtype=dtype).astype(np.float32)
    if n_channels > 1:
        samples = samples.reshape(-1, n_channels).mean(axis=1)
    max_amp = max(1.0, float(np.max(np.abs(samples))))
    samples = np.abs(samples) / max_amp

    total_video_frames = max(1, int(round(duration * fps)))
    step = max(1, len(samples) // total_video_frames)
    env: list[float] = []
    for i in range(total_video_frames):
        chunk = samples[i * step : (i + 1) * step]
        rms = float(np.sqrt(np.mean(chunk * chunk))) if len(chunk) else 0.0
        env.append(min(1.0, rms * 2.4))
    return duration, env


def _build_gradient_bg(w: int, h: int, top_rgb: list[int], bot_rgb: list[int], grid_rgb: list[int]) -> Image.Image:
    y = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None, None]
    top = np.array(top_rgb, dtype=np.float32)[None, None, :]
    bot = np.array(bot_rgb, dtype=np.float32)[None, None, :]
    arr = np.broadcast_to(top * (1.0 - y) + bot * y, (h, w, 3)).astype(np.uint8).copy()
    # Subtle editorial grid lines
    g = np.array(grid_rgb, dtype=np.float32)
    for gx in range(0, w, 64):
        arr[:, gx : gx + 1, :] = (arr[:, gx : gx + 1, :] * 0.78 + g * 0.22).astype(np.uint8)
    for gy in range(0, h, 64):
        arr[gy : gy + 1, :, :] = (arr[gy : gy + 1, :, :] * 0.78 + g * 0.22).astype(np.uint8)
    return Image.fromarray(arr, mode="RGB")


def _ease_out_cubic(t: float) -> float:
    t = max(0.0, min(1.0, t))
    return 1.0 - (1.0 - t) ** 3


def _blend_rgb(c1: tuple[int, int, int], c2: tuple[int, int, int], alpha: float) -> tuple[int, int, int]:
    return (
        int(c1[0] * (1 - alpha) + c2[0] * alpha),
        int(c1[1] * (1 - alpha) + c2[1] * alpha),
        int(c1[2] * (1 - alpha) + c2[2] * alpha),
    )


def _make_orb_sprite(radius: int, color: list[int], strength: float = 0.34) -> tuple[Image.Image, Image.Image]:
    """Pre-bake a smooth radial glow sprite once (20x faster than per-frame full-screen alpha_composite)."""
    size = radius * 2
    yy, xx = np.mgrid[-radius:radius, -radius:radius].astype(np.float32)
    dist = np.sqrt(xx * xx + yy * yy) / float(max(1, radius))
    alpha = np.clip((1.0 - dist) ** 2.2 * 255.0 * strength, 0, 255).astype(np.uint8)
    rgb = np.zeros((size, size, 3), dtype=np.uint8)
    rgb[:, :, 0] = color[0]
    rgb[:, :, 1] = color[1]
    rgb[:, :, 2] = color[2]
    return Image.fromarray(rgb, mode="RGB"), Image.fromarray(alpha, mode="L")


def _paste_orb(img: Image.Image, sprite: tuple[Image.Image, Image.Image], cx: int, cy: int) -> None:
    rgb, mask = sprite
    r = rgb.width // 2
    img.paste(rgb, (cx - r, cy - r), mask)


def _draw_visualizer(
    draw: ImageDraw.ImageDraw,
    x: int,
    y: int,
    w: int,
    h: int,
    energy: float,
    t_sec: float,
    tpl: dict[str, Any],
) -> None:
    accent = tuple(tpl["accent"])
    warm = tuple(tpl["accent_warm"])
    bars = 24
    gap = 6
    bw = max(4, (w - gap * (bars - 1)) // bars)
    for i in range(bars):
        phase = math.sin(t_sec * 8.5 + i * 0.55) * 0.5 + 0.5
        wave_h = int(max(6, h * (0.18 + 0.82 * energy * (0.35 + 0.65 * phase))))
        bx = x + i * (bw + gap)
        by = y + (h - wave_h) // 2
        col = _blend_rgb(accent, warm, i / max(1, bars - 1))
        draw.rounded_rectangle((bx, by, bx + bw, by + wave_h), radius=3, fill=col)


def _draw_subtitle_and_ticker(
    draw: ImageDraw.ImageDraw,
    w: int,
    h: int,
    subtitle_text: str,
    ticker_text: str,
    t_global: float,
    tpl: dict[str, Any],
    f_sub: ImageFont.FreeTypeFont,
    f_small: ImageFont.FreeTypeFont,
) -> None:
    sub_bg = tuple(tpl["subtitle_bg"])
    sub_fg = tuple(tpl["subtitle_text"])
    accent = tuple(tpl["accent"])

    # Subtitle capsule
    sub_lines = _wrap_text(draw, subtitle_text, f_sub, w - 96, max_lines=2)
    box_h = 26 + len(sub_lines) * 34
    sub_y = h - 72 - box_h
    draw.rounded_rectangle((32, sub_y, w - 32, sub_y + box_h), radius=16, fill=sub_bg, outline=accent, width=2)
    for idx, line in enumerate(sub_lines):
        lw = draw.textlength(line, font=f_sub)
        draw.text(((w - lw) / 2, sub_y + 14 + idx * 34), line, font=f_sub, fill=sub_fg)

    # Bottom scrolling news ticker (draw scrolling text FIRST, then left badge ON TOP to cleanly mask!)
    tick_y = h - 54
    draw.rectangle((0, tick_y, w, h), fill=sub_bg)
    scroll_loop = f"   ///   {ticker_text}   ///   {ticker_text}"
    offset = int((t_global * 85) % max(400, int(draw.textlength(ticker_text, font=f_small) + 120)))
    draw.text((196 - offset, tick_y + 15), scroll_loop, font=f_small, fill=tuple(tpl["text_secondary"]))
    draw.rectangle((0, tick_y, 186, h), fill=accent)
    prefix = tpl.get("ticker_prefix", "AI DAILY")
    draw.text((16, tick_y + 15), prefix, font=f_small, fill=(10, 14, 24))


@mcp.tool()
def render_daily_video(
    script_data: dict[str, Any],
    template: str,
    aspect: str,
    voice_rate: str,
) -> VideoOutput:
    """Render real Windows TTS voiceover + replaceable motion-graphics template video via Pillow/NumPy + FFmpeg."""
    tpl_path = ROOT_DIR / "templates" / f"{template}.json"
    if not tpl_path.is_file():
        tpl_path = ROOT_DIR / "templates" / "cyber-editorial.json"
    tpl = json.loads(tpl_path.read_text(encoding="utf-8"))

    is_landscape = aspect == "landscape-16x9"
    W, H = (1280, 720) if is_landscape else (720, 1280)
    FPS = 20

    out_dir = Path(os.environ.get("CF_OUTPUT_DIR") or tempfile.gettempdir())
    out_dir.mkdir(parents=True, exist_ok=True)
    ffmpeg_bin = os.environ.get("CF_FFMPEG_BIN") or "ffmpeg"

    stamp = time.strftime("%Y%m%d_%H%M%S")
    video_out = out_dir / f"ai_daily_{stamp}_{tpl['id']}.mp4"
    cover_out = out_dir / f"cover_{stamp}_{tpl['id']}.png"
    script_out = out_dir / f"script_{stamp}.md"

    items = script_data.get("items") or []
    # Build ordered TTS segments
    tts_segments: list[tuple[str, str]] = [("intro", script_data.get("opening_hook", ""))]
    for idx, it in enumerate(items, 1):
        tts_segments.append((f"item{idx}_fact", it.get("narration_fact", "")))
        tts_segments.append((f"item{idx}_opinion", it.get("narration_opinion", "")))
    tts_segments.append(("outro", script_data.get("outro_cta", "")))

    with tempfile.TemporaryDirectory(prefix="cf-aidaily-") as tmp:
        tmp_dir = Path(tmp)
        wav_paths, voice_name = _synthesize_windows_tts(tts_segments, voice_rate, tmp_dir)

        # Measure each wav + build concatenated master wav with tiny natural pause
        seg_meta: list[dict[str, Any]] = []
        master_audio_chunks: list[np.ndarray] = []
        sample_rate = 22050
        with wave.open(str(wav_paths[0]), "rb") as wf0:
            sample_rate = wf0.getframerate()
            n_ch = wf0.getnchannels()
            sw = wf0.getsampwidth()

        pause_sec = 0.25
        pause_frames = int(sample_rate * pause_sec)
        pause_arr = np.zeros(pause_frames * n_ch, dtype=np.int16)

        for (seg_id, text), wpath in zip(tts_segments, wav_paths):
            dur, env = _wav_duration_and_envelope(wpath, FPS)
            with wave.open(str(wpath), "rb") as wf:
                raw = np.frombuffer(wf.readframes(wf.getnframes()), dtype=np.int16)
            master_audio_chunks.append(raw)
            master_audio_chunks.append(pause_arr)
            pad_frames = int(round(pause_sec * FPS))
            env.extend([0.05] * pad_frames)
            seg_meta.append(
                {
                    "id": seg_id,
                    "text": text,
                    "duration": dur + pause_sec,
                    "n_frames": len(env),
                    "env": env,
                    "subs": _split_subtitles(text, 24 if is_landscape else 17),
                }
            )

        master_wav = tmp_dir / "master_voice.wav"
        with wave.open(str(master_wav), "wb") as wf_out:
            wf_out.setnchannels(n_ch)
            wf_out.setsampwidth(sw)
            wf_out.setframerate(sample_rate)
            wf_out.writeframes(np.concatenate(master_audio_chunks).tobytes())

        # Fonts & base canvas
        f_hero = _font(54 if is_landscape else 52, bold=True)
        f_title = _font(36 if is_landscape else 34, bold=True)
        f_h2 = _font(26 if is_landscape else 25, bold=True)
        f_body = _font(23 if is_landscape else 24, bold=False)
        f_quote = _font(25 if is_landscape else 26, bold=True)
        f_sub = _font(25 if is_landscape else 24, bold=True)
        f_small = _font(18, bold=True)

        base_bg = _build_gradient_bg(W, H, tpl["bg_top"], tpl["bg_bottom"], tpl["grid_color"])
        orb_sprite_a = _make_orb_sprite(190, tpl["orb_a"], 0.36)
        orb_sprite_b = _make_orb_sprite(210, tpl["orb_b"], 0.34)
        ticker_text = "  •  ".join([f"[{it['tag']}] {it['headline']} ({it['source']})" for it in items])

        accent = tuple(tpl["accent"])
        warm = tuple(tpl["accent_warm"])
        card_bg = tuple(tpl["card_bg"])
        card_border = tuple(tpl["card_border"])
        op_bg = tuple(tpl["opinion_bg"])
        op_border = tuple(tpl["opinion_border"])
        fg1 = tuple(tpl["text_primary"])
        fg2 = tuple(tpl["text_secondary"])

        # Launch ffmpeg rawvideo -> H.264 + mastered audio muxer (log stderr to file to avoid Windows pipe deadlock!)
        ff_cmd = [
            ffmpeg_bin,
            "-y",
            "-loglevel", "error",
            "-f", "rawvideo",
            "-vcodec", "rawvideo",
            "-pix_fmt", "rgb24",
            "-s", f"{W}x{H}",
            "-r", str(FPS),
            "-i", "pipe:0",
            "-i", str(master_wav),
            "-af", "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-c:v", "libx264",
            "-preset", "veryfast",
            "-crf", "21",
            "-pix_fmt", "yuv420p",
            "-c:a", "aac",
            "-b:a", "160k",
            "-shortest",
            "-movflags", "+faststart",
            str(video_out),
        ]
        ff_log_path = tmp_dir / "ffmpeg.err.log"
        ff_log_fp = ff_log_path.open("wb")
        ff = subprocess.Popen(ff_cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=ff_log_fp)
        assert ff.stdin is not None

        total_frames = sum(s["n_frames"] for s in seg_meta)
        global_frame = 0
        cover_saved = False

        def _draw_header(draw: ImageDraw.ImageDraw, badge_right: str, t_g: float) -> None:
            # Top progress bar
            prog = min(1.0, global_frame / max(1, total_frames))
            draw.rectangle((0, 0, W, 6), fill=card_bg)
            draw.rectangle((0, 0, int(W * prog), 6), fill=accent)
            # Left badge + live pulse dot
            draw.rounded_rectangle((32, 28, 300, 70), radius=21, fill=card_bg, outline=accent, width=2)
            pulse_r = 6 + int(2 * (math.sin(t_g * 5.0) * 0.5 + 0.5))
            draw.ellipse((52 - pulse_r, 49 - pulse_r, 52 + pulse_r, 49 + pulse_r), fill=warm)
            draw.text((70, 38), tpl["badge_text"], font=f_small, fill=fg1)
            # Right scene counter / date pill
            rw = int(draw.textlength(badge_right, font=f_small)) + 34
            draw.rounded_rectangle((W - 32 - rw, 28, W - 32, 70), radius=21, fill=card_bg, outline=card_border, width=1)
            draw.text((W - 32 - rw + 17, 38), badge_right, font=f_small, fill=fg2)

        def _pick_sub(seg: dict[str, Any], local_idx: int) -> str:
            subs = seg["subs"]
            pos = min(len(subs) - 1, int(local_idx / max(1, seg["n_frames"]) * len(subs)))
            return subs[pos]

        # Build scene stream
        seg_lookup = {s["id"]: s for s in seg_meta}

        def _emit_frame(img: Image.Image) -> None:
            nonlocal global_frame
            ff.stdin.write(img.tobytes())
            global_frame += 1

        # --- 1. Intro Scene ---
        intro_seg = seg_lookup["intro"]
        for fi in range(intro_seg["n_frames"]):
            t_local = fi / FPS
            t_global = global_frame / FPS
            e = _ease_out_cubic(t_local / 0.55)
            frame = base_bg.copy()
            _paste_orb(frame, orb_sprite_a, int(W * 0.2 + math.sin(t_global * 0.8) * 30), int(H * 0.22))
            _paste_orb(frame, orb_sprite_b, int(W * 0.82 + math.cos(t_global * 0.7) * 28), int(H * 0.68))
            draw = ImageDraw.Draw(frame)
            _draw_header(draw, script_data["date_label"], t_global)

            slide_y = int((1.0 - e) * 48)
            # Accent tag
            tag_y = (112 if is_landscape else 175) + slide_y
            draw.rounded_rectangle((42, tag_y, 260, tag_y + 38), radius=19, fill=accent)
            draw.text((62, tag_y + 8), "真实报道 + 活人锐评", font=f_small, fill=(10, 14, 24))

            # Kinetic Hero Title
            hero_lines = _wrap_text(draw, script_data["episode_title"], f_hero, W - 84, max_lines=3)
            ty = tag_y + 56
            for line in hero_lines:
                draw.text((42, ty), line, font=f_hero, fill=fg1)
                ty += 66

            # Subtitle bar
            draw.rectangle((42, ty + 8, 42 + int(240 * e), ty + 14), fill=warm)
            draw.text((42, ty + 26), script_data["opening_subtitle"], font=f_h2, fill=fg2)

            # Cascading topic preview cards
            list_y = ty + (74 if is_landscape else 92)
            for idx, it in enumerate(items):
                pe = _ease_out_cubic((t_local - 0.25 - idx * 0.14) / 0.4)
                if pe <= 0.01:
                    continue
                ox = int((1.0 - pe) * 70)
                cy = list_y + idx * (64 if is_landscape else 94)
                ch = 52 if is_landscape else 76
                draw.rounded_rectangle((42 + ox, cy, W - 42 + ox, cy + ch), radius=14, fill=card_bg, outline=card_border, width=2)
                draw.rounded_rectangle((56 + ox, cy + 12, 194 + ox, cy + ch - 12), radius=10, fill=accent)
                draw.text((70 + ox, cy + (14 if is_landscape else 24)), f"0{idx+1} {it['tag'][:4]}", font=f_small, fill=(10, 14, 24))
                hl = _wrap_text(draw, it["headline"], f_body, W - 268, max_lines=1)[0]
                draw.text((210 + ox, cy + (12 if is_landscape else 22)), hl, font=f_body, fill=fg1)

            # Audio visualizer
            vis_y = H - (176 if is_landscape else 235)
            _draw_visualizer(draw, 42, vis_y, W - 84, 42, intro_seg["env"][fi], t_global, tpl)
            _draw_subtitle_and_ticker(draw, W, H, _pick_sub(intro_seg, fi), ticker_text, t_global, tpl, f_sub, f_small)

            if not cover_saved and fi >= min(intro_seg["n_frames"] - 1, int(FPS * 0.9)):
                frame.save(str(cover_out))
                cover_saved = True
            _emit_frame(frame)

        # --- 2. Each News Item: Fact Beat -> Opinion Beat ---
        for idx, it in enumerate(items, 1):
            fact_seg = seg_lookup[f"item{idx}_fact"]
            op_seg = seg_lookup[f"item{idx}_opinion"]
            for phase_name, seg in (("fact", fact_seg), ("opinion", op_seg)):
                for fi in range(seg["n_frames"]):
                    t_local = fi / FPS
                    t_global = global_frame / FPS
                    e_card = _ease_out_cubic(t_local / 0.45)
                    frame = base_bg.copy()
                    _paste_orb(frame, orb_sprite_a if phase_name == "fact" else orb_sprite_b, int(W * 0.85), int(H * 0.25 + math.sin(t_global) * 24))
                    _paste_orb(frame, orb_sprite_b if phase_name == "fact" else orb_sprite_a, int(W * 0.15), int(H * 0.72 + math.cos(t_global) * 24))
                    draw = ImageDraw.Draw(frame)
                    _draw_header(draw, f"热点 0{idx} / 0{len(items)} · {it['source']}", t_global)

                    # Top tag + Heat bar
                    top_y = 92 if is_landscape else 104
                    draw.rounded_rectangle((36, top_y, 170, top_y + 36), radius=18, fill=accent if phase_name == "fact" else warm)
                    draw.text((52, top_y + 7), f"#{idx} {it['tag']}", font=f_small, fill=(10, 14, 24))

                    # Heat meter
                    meter_x = 190
                    meter_w = 180
                    heat_ratio = (it["heat_score"] / 100.0) * (1.0 if phase_name == "opinion" else e_card)
                    draw.text((meter_x, top_y + 7), f"热议指数 {it['heat_score']}%", font=f_small, fill=fg2)
                    draw.rounded_rectangle((meter_x + 122, top_y + 11, meter_x + 122 + meter_w, top_y + 25), radius=7, fill=card_bg, outline=card_border, width=1)
                    draw.rounded_rectangle((meter_x + 124, top_y + 13, meter_x + 124 + int((meter_w - 4) * heat_ratio), top_y + 23), radius=5, fill=warm)

                    # Headline
                    hl_y = top_y + 48
                    hl_lines = _wrap_text(draw, it["headline"], f_title, W - 72, max_lines=2)
                    for li, line in enumerate(hl_lines):
                        draw.text((36, hl_y + li * 44), line, font=f_title, fill=fg1)
                    after_hl = hl_y + len(hl_lines) * 44 + 16

                    if is_landscape:
                        # Side-by-side cards in 16:9
                        half_w = (W - 92) // 2
                        card_h = 250
                        # Left: Real Fact Card
                        draw.rounded_rectangle(
                            (36, after_hl, 36 + half_w, after_hl + card_h),
                            radius=18, fill=card_bg, outline=accent if phase_name == "fact" else card_border, width=3 if phase_name == "fact" else 1
                        )
                        draw.rounded_rectangle((54, after_hl + 16, 176, after_hl + 48), radius=12, fill=accent)
                        draw.text((68, after_hl + 21), "真实报道", font=f_small, fill=(10, 14, 24))
                        fy = after_hl + 64
                        for b in it["fact_bullets"]:
                            for bl in _wrap_text(draw, "• " + b, f_body, half_w - 36, max_lines=2):
                                draw.text((54, fy), bl, font=f_body, fill=fg1)
                                fy += 32
                            fy += 8
                        # Right: Personal Opinion Card
                        op_x = 56 + half_w
                        op_off = int((1.0 - e_card) * 32) if phase_name == "opinion" else 0
                        draw.rounded_rectangle(
                            (op_x + op_off, after_hl, op_x + half_w + op_off, after_hl + card_h),
                            radius=18, fill=op_bg if phase_name == "opinion" else card_bg,
                            outline=op_border if phase_name == "opinion" else card_border,
                            width=3 if phase_name == "opinion" else 1,
                        )
                        draw.rounded_rectangle((op_x + 18 + op_off, after_hl + 16, op_x + 148 + op_off, after_hl + 48), radius=12, fill=warm)
                        draw.text((op_x + 32 + op_off, after_hl + 21), "活人锐评", font=f_small, fill=(10, 14, 24))
                        qy = after_hl + 68
                        quote_txt = f"“{it['opinion_quote']}”" if phase_name == "opinion" else "接下来聊聊我的真实看法…"
                        for ql in _wrap_text(draw, quote_txt, f_quote, half_w - 36, max_lines=4):
                            draw.text((op_x + 18 + op_off, qy), ql, font=f_quote, fill=fg1 if phase_name == "opinion" else fg2)
                            qy += 36
                    else:
                        # Stacked Editorial Cards in 9:16
                        fact_off = int((1.0 - e_card) * 36) if phase_name == "fact" else 0
                        fact_h = 285
                        draw.rounded_rectangle(
                            (36, after_hl + fact_off, W - 36, after_hl + fact_h + fact_off),
                            radius=20, fill=card_bg,
                            outline=accent if phase_name == "fact" else card_border,
                            width=3 if phase_name == "fact" else 1,
                        )
                        draw.rounded_rectangle((56, after_hl + 18 + fact_off, 198, after_hl + 52 + fact_off), radius=14, fill=accent)
                        draw.text((74, after_hl + 24 + fact_off), "真实报道", font=f_small, fill=(10, 14, 24))
                        draw.text((214, after_hl + 24 + fact_off), f"来源：{it['source']}", font=f_small, fill=fg2)
                        fy = after_hl + 74 + fact_off
                        for b in it["fact_bullets"]:
                            draw.ellipse((58, fy + 11, 68, fy + 21), fill=accent)
                            for bl in _wrap_text(draw, b, f_body, W - 134, max_lines=2):
                                draw.text((80, fy), bl, font=f_body, fill=fg1)
                                fy += 36
                            fy += 14

                        # Opinion Card pops in brightly on opinion beat
                        op_y = after_hl + fact_h + 24
                        op_h = 290
                        op_off = int((1.0 - e_card) * 44) if phase_name == "opinion" else 0
                        draw.rounded_rectangle(
                            (36, op_y + op_off, W - 36, op_y + op_h + op_off),
                            radius=20,
                            fill=op_bg if phase_name == "opinion" else card_bg,
                            outline=op_border if phase_name == "opinion" else card_border,
                            width=3 if phase_name == "opinion" else 1,
                        )
                        draw.rounded_rectangle((56, op_y + 18 + op_off, 212, op_y + 52 + op_off), radius=14, fill=warm)
                        draw.text((74, op_y + 24 + op_off), "个人观点锐评", font=f_small, fill=(10, 14, 24))
                        qy = op_y + 78 + op_off
                        if phase_name == "opinion":
                            for ql in _wrap_text(draw, f"「{it['opinion_quote']}」", f_quote, W - 108, max_lines=4):
                                draw.text((56, qy), ql, font=f_quote, fill=fg1)
                                qy += 40
                        else:
                            draw.text((56, qy + 18), "正在播报事实，马上进入主观辣评环节…", font=f_body, fill=fg2)

                    vis_y = H - (176 if is_landscape else 235)
                    _draw_visualizer(draw, 42, vis_y, W - 84, 38, seg["env"][fi], t_global, tpl)
                    _draw_subtitle_and_ticker(draw, W, H, _pick_sub(seg, fi), ticker_text, t_global, tpl, f_sub, f_small)
                    _emit_frame(frame)

        # --- 3. Outro Scene ---
        outro_seg = seg_lookup["outro"]
        for fi in range(outro_seg["n_frames"]):
            t_local = fi / FPS
            t_global = global_frame / FPS
            e = _ease_out_cubic(t_local / 0.5)
            frame = base_bg.copy()
            _paste_orb(frame, orb_sprite_b, int(W * 0.5), int(H * 0.36))
            draw = ImageDraw.Draw(frame)
            _draw_header(draw, "今日复盘 · 互动话题", t_global)

            cy = (130 if is_landscape else 210) + int((1.0 - e) * 40)
            draw.text((42, cy), "今天这几件事，你怎么看？", font=f_hero, fill=fg1)
            # CTA Card
            cta_y = cy + 84
            cta_h = 175 if is_landscape else 240
            draw.rounded_rectangle((42, cta_y, W - 42, cta_y + cta_h), radius=22, fill=op_bg, outline=warm, width=3)
            qy = cta_y + 32
            for ql in _wrap_text(draw, script_data["outro_cta"], f_quote, W - 124, max_lines=4):
                draw.text((64, qy), ql, font=f_quote, fill=fg1)
                qy += 42
            # Recap pills
            ry = cta_y + cta_h + 28
            draw.text((42, ry), f"动效模板：{tpl['display_name']}  |  模型：{script_data.get('model','gpt-6.1-sol')}", font=f_small, fill=fg2)
            vis_y = H - (176 if is_landscape else 235)
            _draw_visualizer(draw, 42, vis_y, W - 84, 38, outro_seg["env"][fi], t_global, tpl)
            _draw_subtitle_and_ticker(draw, W, H, _pick_sub(outro_seg, fi), ticker_text, t_global, tpl, f_sub, f_small)
            _emit_frame(frame)

        ff.stdin.close()
        ret = ff.wait(timeout=60)
        ff_log_fp.close()
        stderr_bytes = ff_log_path.read_bytes() if ff_log_path.is_file() else b""
        if ret != 0 or not video_out.is_file():
            raise RuntimeError(f"FFmpeg 剪辑导出失败 (code {ret}): {stderr_bytes.decode('utf-8', 'ignore')[-300:]}")

    # Write full readable Markdown script
    md_lines = [
        f"# {script_data['episode_title']}",
        "",
        f"- 日期：{script_data['date_label']}",
        f"- 动效模板：{tpl['display_name']} (`{tpl['id']}`)",
        f"- 写稿模型：{script_data.get('model')}",
        f"- 配音引擎：Windows 原生语音（{voice_name}）",
        f"- 输出视频：`{video_out}`",
        "",
        "## 开场 Hook",
        script_data["opening_hook"],
        "",
    ]
    for it in items:
        md_lines.extend(
            [
                f"## {it['index']}. [{it['tag']}] {it['headline']}（来源：{it['source']}，热议 {it['heat_score']}%）",
                "",
                "**真实报道：**",
                it["narration_fact"],
                "",
                "**个人观点锐评：**",
                f"> {it['opinion_quote']}",
                "",
                it["narration_opinion"],
                "",
            ]
        )
    md_lines.extend(["## 结尾互动", script_data["outro_cta"], ""])
    script_out.write_text("\n".join(md_lines), encoding="utf-8")

    total_sec = round(total_frames / float(FPS), 1)
    return {
        "episode_title": script_data["episode_title"],
        "template_id": tpl["id"],
        "template_name": tpl["display_name"],
        "aspect": aspect,
        "duration_sec": total_sec,
        "news_count": len(items),
        "web_sources_count": int(script_data.get("web_sources_count") or 0),
        "voice_engine": voice_name,
        "video_path": str(video_out),
        "cover_path": str(cover_out),
        "script_path": str(script_out),
    }


if __name__ == "__main__":
    mcp.run(transport="stdio")
