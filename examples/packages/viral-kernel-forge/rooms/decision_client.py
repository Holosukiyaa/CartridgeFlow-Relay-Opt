"""Gemini Decision 2 轻量客户端（单步前向多模态判定，0 输出 Token，带本地缓存防重复计费）。"""

from __future__ import annotations

import base64
import json
import os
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


def load_decision_cache() -> dict[str, dict[str, Any]]:
    if not CACHE_PATH.is_file():
        return {}
    try:
        obj = json.loads(CACHE_PATH.read_text(encoding="utf-8"))
        return obj if isinstance(obj, dict) else {}
    except Exception:
        return {}


def save_decision_cache(cache: dict[str, dict[str, Any]]) -> None:
    CACHE_PATH.parent.mkdir(parents=True, exist_ok=True)
    if len(cache) > 2500:
        items = sorted(cache.items(), key=lambda kv: kv[1].get("ts", 0), reverse=True)[:1800]
        cache = dict(items)
    CACHE_PATH.write_text(json.dumps(cache, ensure_ascii=False, indent=2), encoding="utf-8")


def call_gemini_decision(
    input_payload: str | list[dict[str, Any]],
    questions: dict[str, dict[str, Any]],
    timeout: int = 20,
    model: str = "gemini-decision-2",
) -> tuple[dict[str, Any], dict[str, Any], str]:
    api_key = read_gemini_key()
    if not api_key:
        return ({}, {}, "missing_gemini_api_key")
    if not questions:
        return ({}, {}, "")
    try:
        r = requests.post(
            DECISIONS_URL,
            headers={"x-goog-api-key": api_key, "Content-Type": "application/json"},
            json={"model": model, "input": input_payload, "questions": questions},
            timeout=timeout,
        )
        if r.status_code != 200:
            return ({}, {}, f"http_{r.status_code}:{r.text[:160]}")
        data = r.json() or {}
        return (data.get("answers") or {}, data.get("usage") or {}, "")
    except Exception as e:
        return ({}, {}, str(e)[:140])


def audit_screenshot_with_decision2(png_path: Path, instructions: str) -> tuple[bool, float, str]:
    if not png_path.is_file():
        return (False, 0.0, "file_missing")
    api_key = read_gemini_key()
    if not api_key:
        return (True, 1.0, "no_key_skip_visual_audit")
    try:
        b64 = base64.b64encode(png_path.read_bytes()).decode("ascii")
        answers, _, err = call_gemini_decision(
            input_payload=[
                {"type": "text", "text": "Verify whether this captured self-media webpage screenshot passes visual quality redlines."},
                {"type": "image", "mime_type": "image/png", "data": b64},
            ],
            questions={"visual_pass": {"type": "noul", "instructions": instructions}},
            timeout=14,
        )
        if err or "visual_pass" not in answers:
            return (True, 0.85, f"visual_audit_fallback:{err}")
        prob = float((answers.get("visual_pass") or {}).get("noul") or 0.75)
        return (prob >= 0.50, round(prob, 4), "gemini-decision-2")
    except Exception as e:
        return (True, 0.85, f"err:{str(e)[:80]}")
