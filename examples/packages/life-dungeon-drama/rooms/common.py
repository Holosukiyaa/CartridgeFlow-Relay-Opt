"""Shared foundation for life-dungeon-drama cartridge rooms (no business logic clumping)."""

from __future__ import annotations

import base64
import hashlib
import io
import json
import math
import os
import re
import shutil
import subprocess
import time
import wave
from datetime import datetime
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent.parent
SR = 48000
LOCAL_ENV_FILE = Path.home() / ".gemini" / "config" / "gemini-studio.env"
GEMINI_BASE_URL = "https://generativelanguage.googleapis.com/v1beta"
API_CONFIG_FILE = HERE / "api_config.json"
SKILL_DIR = HERE / "skill"

def _load_api_config() -> dict[str, Any]:
    defaults: dict[str, Any] = {
        "base_url": GEMINI_BASE_URL,
        "models": {
            "script_llm": {"model": "gemini-flash-latest"},
            "image": {"model": "gemini-nano-banana-3", "fallback_models": ["gemini-3.1-flash-image"]},
            "video": {"model": "gemini-omni-1.2-flash"},
            "tts": {"model": "gemini-3.8-flash-tts", "fallback_model": "gemini-3.8-flash-lite-tts", "voice_name": "Charon"},
            "bgm": {"model": "lyria-3.5"},
        },
    }
    if API_CONFIG_FILE.is_file():
        try:
            doc = json.loads(API_CONFIG_FILE.read_text(encoding="utf-8"))
            if isinstance(doc, dict):
                defaults.update(doc)
        except Exception:
            pass
    return defaults


def _load_bundled_skill_summary() -> dict[str, Any]:
    skill_md = SKILL_DIR / "SKILL.md"
    style_md = SKILL_DIR / "references" / "style-bible.md"
    topic_md = SKILL_DIR / "references" / "topic-bank.md"
    ep01_md = SKILL_DIR / "examples" / "ep01-civil-exam-poser.md"
    return {
        "bundled": skill_md.is_file(),
        "skill_dir": str(SKILL_DIR),
        "files": {
            "SKILL.md": skill_md.is_file(),
            "references/style-bible.md": style_md.is_file(),
            "references/topic-bank.md": topic_md.is_file(),
            "examples/ep01-civil-exam-poser.md": ep01_md.is_file(),
        },
        "skill_excerpt": skill_md.read_text(encoding="utf-8", errors="ignore")[:3600] if skill_md.is_file() else "",
        "style_excerpt": style_md.read_text(encoding="utf-8", errors="ignore")[:2400] if style_md.is_file() else "",
    }

# Strict anti-preachy blacklist from .agents/skills/life-dungeon-drama/references/style-bible.md
BANNED_PREACHY_PHRASES = [
    "你终于明白了",
    "你这才意识到",
    "后悔药",
    "出来混迟早要还",
    "命运的齿轮",
    "殊不知",
    "埋下了伏笔",
    "这就是虚荣",
    "这就是贪婪",
    "这就是懒惰",
    "屏幕前的你",
    "千万不要",
    "引以为戒",
    "泪水模糊了你的双眼",
    "心如刀绞",
]


def _read_win_user_env(name: str) -> str:
    if os.name != "nt":
        return ""
    try:
        import winreg

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Environment") as key:
            val, _ = winreg.QueryValueEx(key, name)
            return str(val or "").strip()
    except Exception:
        return ""


def _read_env_file(path: Path) -> str:
    if not path.is_file():
        return ""
    try:
        for line in path.read_text(encoding="utf-8", errors="ignore").splitlines():
            s = line.strip()
            if s and not s.startswith("#") and "=" in s:
                k, v = s.split("=", 1)
                if k.strip() in ("GEMINI_API_KEY", "GOOGLE_API_KEY") and v.strip():
                    return v.strip().strip('"').strip("'")
    except Exception:
        pass
    return ""


def _resolve_gemini_key() -> tuple[str, str]:
    for k in ("GEMINI_API_KEY", "GOOGLE_API_KEY"):
        val = (os.environ.get(k) or "").strip()
        if val:
            return val, f"env:{k}"
    # Portable bundle local config file (takes precedence for zero-install sharing!)
    for cand in (
        Path(os.environ.get("CF_GEMINI_ENV_FILE") or "") if os.environ.get("CF_GEMINI_ENV_FILE") else None,
        (HERE / ".." / ".." / ".." / "config" / "gemini-studio.env").resolve(),
        (HERE / ".." / ".." / "config" / "gemini-studio.env").resolve(),
    ):
        if cand is not None:
            val = _read_env_file(cand)
            if val:
                return val, f"portable:{cand.name}"
    for k in ("GEMINI_API_KEY", "GOOGLE_API_KEY"):
        val = _read_win_user_env(k)
        if val:
            return val, f"win_user_env:{k}"
    val = _read_env_file(LOCAL_ENV_FILE)
    if val:
        return val, f"file:{LOCAL_ENV_FILE.name}"
    return "", "missing"


def _media_vault_root() -> Path:
    raw = (os.environ.get("CF_MEDIA_VAULT_ROOT") or "").strip()
    if raw:
        return Path(raw)
    return (HERE / ".." / ".." / "vaults").resolve()


def _find_binary(name: str) -> str:
    ext = ".exe" if os.name == "nt" else ""
    # Prefer bundled portable FFmpeg inside distribution package if present
    for cand in (
        (HERE / ".." / ".." / ".." / "runtime" / "ffmpeg" / f"{name}{ext}").resolve(),
        (HERE / ".." / ".." / "runtime" / "ffmpeg" / f"{name}{ext}").resolve(),
    ):
        if cand.is_file():
            return str(cand)
    found = shutil.which(name)
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or os.environ.get("HOME") or Path.home())
    for cand in (
        home / "tools" / "ffmpeg" / "bin" / f"{name}{ext}",
        Path(r"C:\ffmpeg\bin") / f"{name}{ext}",
        Path(r"C:\Program Files\ffmpeg\bin") / f"{name}{ext}",
    ):
        if cand.is_file():
            return str(cand)
    raise RuntimeError(f"未找到 `{name}`，请确认已内置或本机已安装 FFmpeg。")


def _load_cjk_font(size: int, bold: bool = True) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    cands = (
        [
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\NotoSansSC-VF.ttf",
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\msyh.ttc",
        ]
        if bold
        else [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\NotoSansSC-VF.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
        ]
    )
    for p in cands:
        if Path(p).is_file():
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                continue
    return ImageFont.load_default()


def _save_to_shared_media_vault(vault_id: str, asset_id: str, name: str, category: str, src_path: Path, prompt: str) -> None:
    try:
        vdir = _media_vault_root() / vault_id
        adir = vdir / "assets"
        adir.mkdir(parents=True, exist_ok=True)
        dst = adir / f"{asset_id}{src_path.suffix}"
        shutil.copy2(src_path, dst)
        mpath = vdir / "manifest.json"
        if mpath.is_file():
            doc = json.loads(mpath.read_text(encoding="utf-8"))
        else:
            doc = {"schema": "relay.media-vault/1", "vault_id": vault_id, "items": []}
        now = int(time.time())
        entry = {
            "id": asset_id,
            "name": name,
            "category": category,
            "tags": ["life-dungeon-drama"],
            "prompt": prompt[:1000],
            "media_kind": "image",
            "ext": src_path.suffix.lstrip("."),
            "orig_name": src_path.name,
            "rel_file": f"assets/{dst.name}",
            "abs_path": str(dst.resolve()),
            "size_bytes": dst.stat().st_size,
            "locked_for_reuse": True,
            "source_card_id": "life-dungeon-drama",
            "source_step_id": "generate_panels",
            "created_at_epoch": now,
            "updated_at_epoch": now,
        }
        items = [x for x in (doc.get("items") or []) if x.get("id") != asset_id]
        items.append(entry)
        doc["items"] = items
        doc["updated_at_epoch"] = now
        mpath.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    except Exception:
        pass


def _wrap_text_lines(draw: ImageDraw.ImageDraw, text: str, font: Any, max_w: int, max_lines: int = 3) -> list[str]:
    lines: list[str] = []
    cur = ""
    for ch in text:
        cand = cur + ch
        bw = draw.textbbox((0, 0), cand, font=font)[2]
        if bw > max_w and cur:
            lines.append(cur)
            cur = ch
            if len(lines) >= max_lines:
                break
        else:
            cur = cand
    if cur and len(lines) < max_lines:
        lines.append(cur)
    return lines

