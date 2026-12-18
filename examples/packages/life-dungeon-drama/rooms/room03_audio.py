"""Room 03 · 声音情绪房 (produce_voice_and_bgm)."""

from __future__ import annotations

import asyncio
import base64
import math
import re
import shutil
import subprocess
import wave
from datetime import datetime
from pathlib import Path
from typing import Any

import numpy as np

from .common import (
    GEMINI_BASE_URL,
    HERE,
    SR,
    _find_binary,
    _load_api_config,
    _resolve_gemini_key,
)

def _midi_hz(m: float) -> float:
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


def _mix_mono_into(buf: np.ndarray, t0: float, sig: np.ndarray, gain: float = 1.0, pan: float = 0.0) -> None:
    i0 = int(round(t0 * SR))
    if i0 >= buf.shape[0] or len(sig) == 0:
        return
    start_s = 0
    if i0 < 0:
        start_s = -i0
        i0 = 0
    avail = min(len(sig) - start_s, buf.shape[0] - i0)
    if avail <= 0:
        return
    seg = sig[start_s : start_s + avail] * gain
    ang = (np.clip(pan, -1.0, 1.0) + 1.0) * (np.pi / 4.0)
    buf[i0 : i0 + avail, 0] += seg * np.cos(ang)
    buf[i0 : i0 + avail, 1] += seg * np.sin(ang)


def _piano_note(midi: float, dur: float = 1.4, vel: float = 0.6) -> np.ndarray:
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    f = _midi_hz(midi)
    env = np.exp(-t * 2.4) * (1.0 - np.exp(-t * 280.0))
    sig = env * (0.72 * np.sin(2 * np.pi * f * t) + 0.22 * np.sin(2 * np.pi * 2 * f * t) * np.exp(-t * 4.5) + 0.08 * np.sin(2 * np.pi * 3 * f * t) * np.exp(-t * 8.0))
    return sig * vel * 0.28


def _marimba_note(midi: float, dur: float = 0.32, vel: float = 0.6) -> np.ndarray:
    n = int(SR * dur)
    t = np.arange(n, dtype=np.float64) / SR
    f = _midi_hz(midi)
    env = np.exp(-t * 10.5) * (1.0 - np.exp(-t * 420.0))
    return env * (np.sin(2 * np.pi * f * t) + 0.25 * np.exp(-t * 26.0) * np.sin(2 * np.pi * 4 * f * t)) * vel * 0.24


def _sfx_glitch_drop() -> np.ndarray:
    rng = np.random.default_rng(101)
    n = int(SR * 0.65)
    t = np.arange(n, dtype=np.float64) / SR
    sub = np.sin(2 * np.pi * np.cumsum(92.0 * np.exp(-t * 3.8) + 34.0) / SR) * np.exp(-t * 4.2) * 0.55
    glitch = rng.standard_normal(n) * ((np.sin(2 * np.pi * 38 * t) > 0.3).astype(np.float64)) * np.exp(-t * 14.0) * 0.30
    return sub + glitch


def _sfx_wechat_ding() -> np.ndarray:
    n = int(SR * 0.38)
    t = np.arange(n, dtype=np.float64) / SR
    s1 = np.sin(2 * np.pi * 1318.5 * t) * np.exp(-t * 16.0) * (1.0 - np.exp(-t * 800.0))
    t2 = np.maximum(0.0, t - 0.085)
    s2 = np.where(t >= 0.085, np.sin(2 * np.pi * 1760.0 * t2) * np.exp(-t2 * 11.0), 0.0)
    return (s1 + s2) * 0.36


def _sfx_pay_beep() -> np.ndarray:
    n = int(SR * 0.16)
    t = np.arange(n, dtype=np.float64) / SR
    return np.sin(2 * np.pi * 2100.0 * t) * np.exp(-t * 24.0) * 0.30


def _sfx_clock_tick() -> np.ndarray:
    n = int(SR * 0.05)
    t = np.arange(n, dtype=np.float64) / SR
    return (np.sin(2 * np.pi * 1850.0 * t) + 0.5 * np.sin(2 * np.pi * 3100.0 * t)) * np.exp(-t * 95.0) * 0.32


def _sfx_mouse_click() -> np.ndarray:
    n = int(SR * 0.03)
    t = np.arange(n, dtype=np.float64) / SR
    return np.sin(2 * np.pi * 2600.0 * t) * np.exp(-t * 160.0) * 0.42


def _synth_edge_tts_batch(tasks: list[tuple[str, Path]], voice_id: str = "zh-CN-YunjianNeural", rate: str = "+8%") -> dict[Path, bool]:
    import edge_tts

    results: dict[Path, bool] = {}

    async def _one(sem: asyncio.Semaphore, txt: str, dst: Path) -> None:
        async with sem:
            try:
                comm = edge_tts.Communicate(text=txt, voice=voice_id, rate=rate)
                await comm.save(str(dst))
                results[dst] = dst.is_file() and dst.stat().st_size > 200
            except Exception:
                results[dst] = False

    async def _all() -> None:
        sem = asyncio.Semaphore(4)
        await asyncio.gather(*(_one(sem, t, p) for t, p in tasks))

    asyncio.run(_all())
    return results


def _synth_voice_clip(ffmpeg: str, text: str, dst_mp3: Path, dst_wav: Path, audio_mode: str, key: str) -> tuple[np.ndarray, float, str]:
    """Decode synthesized speech into 48kHz mono float64 array."""
    engine = "edge_tts"
    src_audio = dst_mp3
    if key and audio_mode in ("gemini_tts_lyria", "auto_gemini_or_edge"):
        import httpx

        cfg = _load_api_config()
        base = str(cfg.get("base_url") or GEMINI_BASE_URL).rstrip("/")
        tts_cfg = (cfg.get("models") or {}).get("tts") or {}
        voice_name = str(tts_cfg.get("voice_name") or "Charon")
        primary_tts = str(tts_cfg.get("model") or "gemini-3.8-flash-tts")
        fallback_tts = str(tts_cfg.get("fallback_model") or "gemini-3.8-flash-lite-tts")
        body = {
            "contents": [{"role": "user", "parts": [{"text": text.strip()}]}],
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice_name}}},
            },
        }
        for tts_model in (primary_tts, fallback_tts):
            url = f"{base}/models/{tts_model}:generateContent"
            try:
                with httpx.Client(timeout=45.0) as client:
                    r = client.post(url, headers={"X-goog-api-key": key}, json=body)
                if r.status_code == 429:
                    continue
                if r.status_code < 400:
                    resp = r.json()
                    for cand in resp.get("candidates") or []:
                        for pt in ((cand.get("content") or {}).get("parts")) or []:
                            inl = pt.get("inlineData") or pt.get("inline_data")
                            if isinstance(inl, dict) and inl.get("data"):
                                raw = base64.b64decode(inl["data"])
                                mime = str(inl.get("mimeType") or "").lower()
                                if "pcm" in mime or "l16" in mime:
                                    m = re.search(r"rate=(\d+)", mime)
                                    sr = int(m.group(1)) if m else 24000
                                    with wave.open(str(dst_wav), "wb") as wf:
                                        wf.setnchannels(1)
                                        wf.setsampwidth(2)
                                        wf.setframerate(sr)
                                        wf.writeframes(raw)
                                    src_audio = dst_wav
                                else:
                                    dst_wav.write_bytes(raw)
                                    src_audio = dst_wav
                                engine = tts_model
                                break
                        if engine == tts_model:
                            break
                    if engine == tts_model:
                        break
            except Exception:
                continue

    if engine == "edge_tts" and not (src_audio.is_file() and src_audio.stat().st_size > 200):
        _synth_edge_tts_batch([(text, dst_mp3)], voice_id="zh-CN-YunjianNeural", rate="+8%")
        src_audio = dst_mp3

    if src_audio.is_file() and src_audio.stat().st_size > 200:
        pcm_wav = dst_wav.with_suffix(".48k.wav")
        subprocess.run(
            [ffmpeg, "-nostdin", "-y", "-i", str(src_audio), "-ar", str(SR), "-ac", "1", "-c:a", "pcm_s16le", str(pcm_wav)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        with wave.open(str(pcm_wav), "rb") as wf:
            frames = wf.readframes(wf.getnframes())
        samples = np.frombuffer(frames, dtype=np.int16).astype(np.float64) / 32768.0
        # Trim dead leading/trailing silence (>0.06s) for crisp documentary pacing
        abs_s = np.abs(samples)
        active = np.where(abs_s > 0.012)[0]
        if active.size > 0:
            pad_n = int(SR * 0.05)
            i0 = max(0, int(active[0]) - pad_n)
            i1 = min(samples.size, int(active[-1]) + pad_n)
            samples = samples[i0:i1]
        return samples, len(samples) / float(SR), engine

    # Offline fallback timing (approx 4.8 Chinese chars/sec)
    est = max(2.8, min(9.0, len(re.sub(r"\s+", "", text)) / 4.8))
    return np.zeros(int(SR * est), dtype=np.float64), est, "silent_timing"


def _build_act_curved_mix(timeline: list[dict[str, Any]], speech_clips: list[np.ndarray], total_dur: float) -> np.ndarray:
    """Build 48kHz stereo master obeying style-bible.md §5 BGM & hard-silence curve."""
    n_tot = int(round((total_dur + 0.35) * SR))
    buf = np.zeros((n_tot, 2), dtype=np.float64)

    # 1. Layer Act-Curved BGM + Synced Foley SFX
    for seg in timeline:
        t0, t1 = float(seg["start_sec"]), float(seg["end_sec"])
        mood = seg.get("bgm_mood") or "deceptive"
        sfx = seg.get("sfx") or ""

        # Synced SFX hits
        if sfx == "glitch_drop":
            _mix_mono_into(buf, t0 + 0.02, _sfx_glitch_drop(), gain=0.85)
        elif sfx == "wechat_ding":
            _mix_mono_into(buf, t0 + 0.12, _sfx_wechat_ding(), gain=0.65, pan=0.25)
        elif sfx == "pay_beep":
            _mix_mono_into(buf, t0 + 0.15, _sfx_pay_beep(), gain=0.70)
        elif sfx == "likes_cascade":
            for k in range(4):
                _mix_mono_into(buf, t0 + 0.8 + k * 0.16, _sfx_wechat_ding(), gain=0.40, pan=-0.3 + k * 0.2)
        elif sfx == "hard_silence_click":
            # Act 5 hard cut to silence: crisp mouse click + sparse cold wall-clock ticks ONLY!
            _mix_mono_into(buf, t0 + 0.25, _sfx_mouse_click(), gain=0.95)
            ct = t0 + 1.1
            while ct < t1 - 0.3:
                _mix_mono_into(buf, ct, _sfx_clock_tick(), gain=0.38, pan=-0.2)
                ct += 1.0
        elif sfx == "ending_piano_ding":
            # Act 6 quiet aftermath: single sparse low piano chord + crisp WeChat ding at tail!
            _mix_mono_into(buf, t0 + 0.20, _piano_note(38, dur=3.2, vel=0.75), gain=0.72)
            _mix_mono_into(buf, t0 + 0.26, _piano_note(45, dur=2.8, vel=0.55), gain=0.55)
            _mix_mono_into(buf, max(t0 + 1.2, t1 - 2.4), _sfx_wechat_ding(), gain=0.88, pan=0.18)

        # Act-Curved BGM bed (Act 5 `silence` and `knife_vacuum` deliberately strip BGM!)
        if mood in ("silence", "knife_vacuum", "aftermath"):
            continue
        elif mood == "warm":
            chord_notes = [53, 57, 60, 64]
            ct = t0 + 0.15
            ci = 0
            while ct < t1 - 0.2:
                _mix_mono_into(buf, ct, _piano_note(chord_notes[ci % len(chord_notes)], dur=1.6, vel=0.45), gain=0.28)
                ct += 1.15
                ci += 1
        elif mood == "deceptive":
            pattern = [60, 63, 67, 65, 63, 62, 60, 67]
            ct = t0
            pi = 0
            while ct < t1 - 0.1:
                _mix_mono_into(buf, ct, _marimba_note(pattern[pi % len(pattern)], dur=0.28, vel=0.55), gain=0.26, pan=(-0.25 if pi % 2 == 0 else 0.25))
                if pi % 4 == 0:
                    _mix_mono_into(buf, ct, _piano_note(48 if (pi // 4) % 2 == 0 else 46, dur=0.9, vel=0.4), gain=0.22)
                ct += 0.36
                pi += 1
        elif mood == "tension":
            # Accelerating clock tick + low minor pulse
            ct = t0
            ti = 0
            while ct < t1 - 0.1:
                _mix_mono_into(buf, ct, _sfx_clock_tick(), gain=0.30, pan=(-0.15 if ti % 2 == 0 else 0.15))
                if ti % 4 == 0:
                    _mix_mono_into(buf, ct, _piano_note(38, dur=1.2, vel=0.55), gain=0.30)
                ct += 0.42
                ti += 1

    # 2. Layer crystal-clear centered voiceover on top
    for seg, sp in zip(timeline, speech_clips):
        _mix_mono_into(buf, float(seg["voice_start_sec"]), sp, gain=0.98, pan=0.0)

    # Gentle soft limiter to prevent clipping
    peak = float(np.max(np.abs(buf))) if buf.size else 1.0
    if peak > 0.92:
        buf = np.tanh(buf / max(peak, 1e-6) * 1.15) * 0.90
    return buf



def produce_voice_and_bgm(
    script_pack: dict[str, Any],
    audio_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """Step 3: Synthesize calm baritone voiceover + 48kHz stereo Act-Curved BGM & synced Foley SFX."""
    ffmpeg = _find_binary("ffmpeg")
    shots = list(script_pack.get("shots") or [])
    if not shots:
        raise RuntimeError("上游剧本包缺少分镜列表。")

    key, _ = _resolve_gemini_key()
    out_dir = HERE / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    work = out_dir / f".audio_work_{stamp}"
    work.mkdir(parents=True, exist_ok=True)

    # Batch Edge-TTS in parallel when forced to edge_tts_synth or no Gemini key
    tts_files: list[tuple[str, Path]] = []
    for sh in shots:
        tts_files.append((sh["subtitle"], work / f"{sh['id']}.mp3"))
    if audio_mode == "edge_tts_synth" or not key:
        _synth_edge_tts_batch(tts_files, voice_id="zh-CN-YunjianNeural", rate="+8%")

    timeline: list[dict[str, Any]] = []
    speech_clips: list[np.ndarray] = []
    cur_t = 0.0
    engines_used: set[str] = set()

    for sh, (_, mp3_p) in zip(shots, tts_files):
        lead_in = 0.22 if sh["index"] == 1 else 0.14
        samples, sp_dur, eng = _synth_voice_clip(ffmpeg, sh["subtitle"], mp3_p, work / f"{sh['id']}.wav", audio_mode, key)
        engines_used.add(eng)
        pause = float(sh.get("pause_after") or 0.24)
        seg_dur = round(lead_in + sp_dur + pause, 3)
        timeline.append({
            "id": sh["id"],
            "index": sh["index"],
            "act": sh["act"],
            "act_name": sh["act_name"],
            "label": f"镜{sh['index']:02d} · 第{sh['act']}幕 {sh['act_name']}",
            "text": sh["subtitle"],
            "start_sec": round(cur_t, 3),
            "voice_start_sec": round(cur_t + lead_in, 3),
            "voice_dur_sec": round(sp_dur, 3),
            "lead_in_sec": round(lead_in, 3),
            "end_sec": round(cur_t + seg_dur, 3),
            "duration_sec": seg_dur,
            "bgm_mood": sh.get("bgm_mood") or "deceptive",
            "sfx": sh.get("sfx") or "",
        })
        speech_clips.append(samples)
        cur_t += seg_dur

    mix_stereo = _build_act_curved_mix(timeline, speech_clips, cur_t)
    mix_wav = out_dir / f"life_dungeon_mix_{stamp}.wav"
    pcm16 = np.clip(mix_stereo * 32767.0, -32768, 32767).astype(np.int16)
    with wave.open(str(mix_wav), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm16.tobytes())

    mix_mp3 = out_dir / f"life_dungeon_mix_{stamp}.mp3"
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-i", str(mix_wav), "-c:a", "libmp3lame", "-b:a", "192k", str(mix_mp3)],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    shutil.rmtree(work, ignore_errors=True)

    return {
        "ok": True,
        "title": script_pack.get("title"),
        "duration_sec": round(cur_t, 2),
        "voice_label": (
            "Gemini 3.8 Flash TTS (Charon 男中音)"
            if "gemini-3.8-flash-tts" in engines_used
            else (
                "Gemini 3.8 Flash Lite TTS (Charon 男中音)"
                if "gemini-3.8-flash-lite-tts" in engines_used
                else "云健 · 冷静男中音 (+8%)"
            )
        ),
        "bgm_curve": "第1幕故障冲击 → 第2-3幕诡计钢琴 → 第4幕秒针压迫 → 第5幕硬切静音 → 第6幕孤音+微信叮",
        "audio_path": str(mix_mp3.resolve()),
        "wav_path": str(mix_wav.resolve()),
        "segments": timeline,
    }

