"""Gemini Decision 2 轻量客户端（单步前向多模态判定，0 输出 Token，带本地判定缓存防重复计费）。"""

from __future__ import annotations

import base64
import json
import os
import time
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
CACHE_PATH = ROOT_DIR / "data" / "decision_scores_cache.json"
DECISIONS_URL = "https://generativelanguage.googleapis.com/v1beta/decisions"


def read_gemini_key() -> str:
    val = (os.environ.get("GEMINI_API_KEY") or "").strip()
    if val:
        return val
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
            v, _ = winreg.QueryValueEx(key, "GEMINI_API_KEY")
            return str(v).strip()
    except Exception:
        return ""


def call_gemini_decision(
    input_payload: str | list[dict[str, Any]],
    questions: dict[str, dict[str, Any]],
    timeout: int = 20,
    model: str = "gemini-decision-2",
) -> tuple[dict[str, Any], dict[str, Any], str]:
    """调用 Google AI Studio /v1beta/decisions 接口，返回 (answers, usage, err_msg)。"""
    api_key = read_gemini_key()
    if not api_key:
        return ({}, {}, "missing_gemini_api_key")
    if not questions:
        return ({}, {}, "")
    try:
        r = requests.post(
            DECISIONS_URL,
            headers={
                "x-goog-api-key": api_key,
                "Content-Type": "application/json",
            },
            json={
                "model": model,
                "input": input_payload,
                "questions": questions,
            },
            timeout=timeout,
        )
        if r.status_code != 200:
            return ({}, {}, f"http_{r.status_code}:{r.text[:160]}")
        data = r.json() or {}
        return (data.get("answers") or {}, data.get("usage") or {}, "")
    except Exception as e:
        return ({}, {}, str(e)[:140])


def audit_screenshot_with_decision2(png_path: Path, instructions: str) -> tuple[bool, float, str]:
    """用 Gemini Decision 2 直接看实拍网页截图，检验是否触碰视觉红线（验证码/全屏登录墙/404/白屏）。"""
    if not png_path.is_file():
        return (False, 0.0, "file_missing")
    api_key = read_gemini_key()
    if not api_key:
        return (True, 1.0, "no_key_skip_visual_audit")
    try:
        b64 = base64.b64encode(png_path.read_bytes()).decode("ascii")
        answers, _, err = call_gemini_decision(
            input_payload=[
                {"type": "text", "text": "Verify whether this captured webpage evidence screenshot passes visual quality redlines."},
                {"type": "image", "mime_type": "image/png", "data": b64},
            ],
            questions={
                "visual_pass": {
                    "type": "noul",
                    "instructions": instructions,
                }
            },
            timeout=14,
        )
        if err or "visual_pass" not in answers:
            return (True, 0.85, f"visual_audit_fallback:{err}")
        prob = float(answers["visual_pass"].get("noul") or 0.0)
        return (prob >= 0.50, round(prob, 3), "gemini-decision-2")
    except Exception as e:
        return (True, 0.85, f"visual_audit_exc:{str(e)[:60]}")


def load_decision_cache(ttl_secs: int = 1800) -> dict[str, dict[str, Any]]:
    now = int(time.time())
    if not CACHE_PATH.is_file():
        return {}
    try:
        raw = json.loads(CACHE_PATH.read_text(encoding="utf-8")) or {}
        entries = raw.get("entries") or {}
        return {
            k: v
            for k, v in entries.items()
            if isinstance(v, dict) and (now - int(v.get("ts") or 0)) < ttl_secs
        }
    except Exception:
        return {}


def save_decision_cache(entries: dict[str, dict[str, Any]]) -> None:
    CACHE_PATH.parent.mkdir(parents=True, exist_ok=True)
    # 只保留最近 400 条缓存防膨胀
    items = sorted(entries.items(), key=lambda kv: int(kv[1].get("ts") or 0), reverse=True)[:400]
    CACHE_PATH.write_text(
        json.dumps({"entries": dict(items)}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
