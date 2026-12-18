"""Room 03 · 配音时钟与程序化立体声效房（Gemini TTS / Edge-TTS 并发缓存 + 纪录片脉冲底噪 + 精准毫秒 SRT）。"""

from __future__ import annotations

import asyncio
import base64
import concurrent.futures
import hashlib
import os
import re
import shutil
import subprocess
import time
import wave
from pathlib import Path
from typing import Any

import numpy as np
import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"
TTS_CACHE_DIR = OUT_DIR / "tts_cache"
SR = 48000


def ensure_ffmpeg_bin() -> str:
    found = shutil.which("ffmpeg")
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or Path.home())
    for c in (home / "tools/ffmpeg/bin/ffmpeg.exe", Path("C:/ffmpeg/bin/ffmpeg.exe")):
        if c.is_file():
            return str(c)
    raise RuntimeError("未找到可用的 ffmpeg，请检查系统 PATH。")


def _read_env_or_hkcu(var_name: str) -> str:
    val = (os.environ.get(var_name) or "").strip()
    if val:
        return val
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as rk:
            v, _ = winreg.QueryValueEx(rk, var_name)
            return str(v).strip()
    except Exception:
        return ""


def _synth_gemini_tts_one(text: str, dst_wav: Path, key: str, voice_name: str = "Charon") -> bool:
    if not key:
        return False
    body = {
        "contents": [{"role": "user", "parts": [{"text": text.strip()}]}],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {"voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice_name}}},
        },
    }
    for model_id in ("gemini-3.8-flash-tts", "gemini-3.8-flash-lite-tts"):
        url = f"https://generativelanguage.googleapis.com/v1beta/models/{model_id}:generateContent"
        try:
            r = requests.post(url, headers={"X-goog-api-key": key, "Content-Type": "application/json"}, json=body, timeout=30)
            if r.status_code == 429:
                continue
            if r.status_code == 200:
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
                            else:
                                dst_wav.write_bytes(raw)
                            return dst_wav.is_file() and dst_wav.stat().st_size > 400
        except Exception:
            continue
    return False


def _synth_edge_batch(tasks: list[tuple[str, Path]], voice_id: str, rate: str = "+7%") -> None:
    if not tasks:
        return
    import edge_tts

    async def _one(sem: asyncio.Semaphore, txt: str, dst: Path) -> None:
        async with sem:
            for _ in range(3):
                try:
                    comm = edge_tts.Communicate(text=txt, voice=voice_id, rate=rate)
                    await comm.save(str(dst))
                    if dst.is_file() and dst.stat().st_size > 200:
                        return
                except Exception:
                    await asyncio.sleep(0.5)

    async def _run() -> None:
        sem = asyncio.Semaphore(4)
        await asyncio.gather(*(_one(sem, t, p) for t, p in tasks))

    asyncio.run(_run())


def _decode_trimmed_48k_mono(ffmpeg: str, src_audio: Path, tmp_wav: Path) -> np.ndarray:
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-i", str(src_audio), "-ar", str(SR), "-ac", "1", "-c:a", "pcm_s16le", str(tmp_wav)],
        check=True,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    with wave.open(str(tmp_wav), "rb") as wf:
        raw = wf.readframes(wf.getnframes())
    arr = np.frombuffer(raw, dtype=np.int16).astype(np.float64) / 32768.0
    active = np.where(np.abs(arr) > 0.012)[0]
    if active.size > 0:
        pad = int(SR * 0.05)
        arr = arr[max(0, int(active[0]) - pad) : min(arr.size, int(active[-1]) + pad)]
    return arr


def _mix_mono(buf: np.ndarray, t0: float, sig: np.ndarray, gain: float = 1.0, pan: float = 0.0) -> None:
    i0 = int(round(t0 * SR))
    if i0 >= buf.shape[0] or sig.size == 0:
        return
    s0 = 0
    if i0 < 0:
        s0 = -i0
        i0 = 0
    avail = min(sig.size - s0, buf.shape[0] - i0)
    if avail <= 0:
        return
    seg = sig[s0 : s0 + avail] * gain
    ang = (np.clip(pan, -1.0, 1.0) + 1.0) * (np.pi / 4.0)
    buf[i0 : i0 + avail, 0] += seg * np.cos(ang)
    buf[i0 : i0 + avail, 1] += seg * np.sin(ang)


def _sfx_transition(kind: str) -> np.ndarray:
    if kind == "glitch_open":
        n = int(SR * 0.55)
        t = np.arange(n, dtype=np.float64) / SR
        sweep = np.sin(2 * np.pi * np.cumsum(110.0 * np.exp(-t * 3.5) + 48.0) / SR) * np.exp(-t * 4.0) * 0.45
        ping = np.sin(2 * np.pi * 880.0 * t) * np.exp(-t * 18.0) * 0.16
        return sweep + ping
    if kind == "matrix_lock":
        n = int(SR * 0.28)
        t = np.arange(n, dtype=np.float64) / SR
        return (np.sin(2 * np.pi * 1046.5 * t) * np.exp(-t * 16.0) + 0.5 * np.sin(2 * np.pi * 1568.0 * np.maximum(0, t - 0.06)) * (t >= 0.06) * np.exp(-np.maximum(0, t - 0.06) * 14.0)) * 0.28
    if kind == "sim_start":
        n = int(SR * 0.42)
        t = np.arange(n, dtype=np.float64) / SR
        f = 320.0 + 640.0 * (t / 0.42)
        return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 7.5) * 0.25
    if kind == "curve_rise":
        n = int(SR * 0.45)
        t = np.arange(n, dtype=np.float64) / SR
        return (np.sin(2 * np.pi * 587.33 * t) + 0.5 * np.sin(2 * np.pi * 880.0 * t)) * np.exp(-t * 6.5) * (1 - np.exp(-t * 90.0)) * 0.22
    # lock_chime (warm resolving fifth)
    n = int(SR * 1.1)
    t = np.arange(n, dtype=np.float64) / SR
    c1 = np.sin(2 * np.pi * 523.25 * t) * np.exp(-t * 2.8)
    c2 = np.sin(2 * np.pi * 783.99 * np.maximum(0, t - 0.08)) * (t >= 0.08) * np.exp(-np.maximum(0, t - 0.08) * 2.6)
    c3 = np.sin(2 * np.pi * 1046.5 * np.maximum(0, t - 0.16)) * (t >= 0.16) * np.exp(-np.maximum(0, t - 0.16) * 2.4)
    return (c1 + 0.75 * c2 + 0.6 * c3) * 0.22


def _build_ambient_bed(total_dur: float) -> np.ndarray:
    """Subtle documentary scientific pulse pad in D minor -> D major lift (never competes with voice)."""
    n = int(round(total_dur * SR))
    t = np.arange(n, dtype=np.float64) / SR
    # Warm low drone (D2 = 73.42 Hz, A2 = 110.0 Hz, F3/F#3 = 174.61/185.0 Hz)
    lift = np.clip((t / max(1.0, total_dur) - 0.65) / 0.25, 0.0, 1.0)
    f_third = 174.61 * (1.0 - lift) + 185.0 * lift
    pad_l = (
        0.50 * np.sin(2 * np.pi * 73.42 * t)
        + 0.30 * np.sin(2 * np.pi * 110.0 * t + 0.3)
        + 0.18 * np.sin(2 * np.pi * np.cumsum(f_third) / SR)
    )
    pad_r = (
        0.50 * np.sin(2 * np.pi * 73.42 * t + 0.15)
        + 0.30 * np.sin(2 * np.pi * 110.35 * t)
        + 0.18 * np.sin(2 * np.pi * np.cumsum(f_third * 1.002) / SR)
    )
    # Soft 112 BPM subtle pulse envelope (scientific documentary rhythm)
    beat = 0.78 + 0.22 * np.sin(2 * np.pi * (112.0 / 60.0 / 2.0) * t) ** 2
    fade_in = np.clip(t / 1.2, 0.0, 1.0)
    fade_out = np.clip((total_dur - t) / 1.4, 0.0, 1.0)
    env = beat * fade_in * fade_out * 0.055
    stereo = np.stack([pad_l * env, pad_r * env], axis=1)
    return stereo


def _fmt_srt_ts(sec: float) -> str:
    ms = max(0, int(round(sec * 1000)))
    h = ms // 3600000
    m = (ms % 3600000) // 60000
    s = (ms % 60000) // 1000
    rem = ms % 1000
    return f"{h:02d}:{m:02d}:{s:02d},{rem:03d}"


def synthesize_c2v_audio(
    storyboard: dict[str, Any],
    voice_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """步骤 03：先配音定唯一时间轴，叠加科学纪录片脉冲底噪与转场音效，输出 WAV 与 SRT。"""
    if storyboard.get("empty"):
        return storyboard

    ffmpeg = ensure_ffmpeg_bin()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    TTS_CACHE_DIR.mkdir(parents=True, exist_ok=True)

    board = dict(storyboard["storyboard"])
    acts = list(board["acts"])
    vm = (voice_mode or "auto_gemini_or_edge").strip().lower()
    gemini_key = _read_env_or_hkcu("GEMINI_API_KEY")

    edge_voice_id = "zh-CN-YunyangNeural" if vm == "edge_yunyang" else "zh-CN-YunxiNeural"
    use_gemini = bool(gemini_key and vm in ("auto_gemini_or_edge", "gemini_tts"))

    # Collect all unique lines across acts
    all_lines: list[tuple[int, int, str]] = []
    for ai, act in enumerate(acts):
        for li, ln in enumerate(act.get("lines") or []):
            clean_ln = str(ln).strip()
            if clean_ln:
                all_lines.append((ai, li, clean_ln))

    clip_paths: dict[tuple[int, int], Path] = {}
    engine_counts: dict[str, int] = {}

    if use_gemini:
        def _do_gemini(item: tuple[int, int, str]) -> tuple[tuple[int, int], Path | None]:
            ai, li, txt = item
            h = hashlib.sha256(f"gem_charon_v2:{txt}".encode("utf-8")).hexdigest()[:16]
            wp = TTS_CACHE_DIR / f"gem_{h}.wav"
            if wp.is_file() and wp.stat().st_size > 400:
                return ((ai, li), wp)
            ok = _synth_gemini_tts_one(txt, wp, gemini_key, voice_name="Charon")
            if ok:
                # 护栏：若 Gemini TTS 单句异常吐出超长音频（> 0.35s/字 + 2.5s），弃用并切精准云希
                try:
                    with wave.open(str(wp), "rb") as wchk:
                        dur_s = wchk.getnframes() / float(wchk.getframerate())
                    if dur_s > max(6.5, len(txt) * 0.32 + 1.8):
                        wp.unlink(missing_ok=True)
                        return ((ai, li), None)
                except Exception:
                    pass
            return ((ai, li), wp if ok else None)

        with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
            for key_ij, wp in ex.map(_do_gemini, all_lines):
                if wp is not None:
                    clip_paths[key_ij] = wp
                    engine_counts["gemini-3.8-flash-tts"] = engine_counts.get("gemini-3.8-flash-tts", 0) + 1

    # Edge-TTS for any remaining lines (or when edge_* explicitly selected)
    edge_tasks: list[tuple[str, Path]] = []
    edge_map: dict[tuple[int, int], Path] = {}
    for ai, li, txt in all_lines:
        if (ai, li) in clip_paths:
            continue
        h = hashlib.sha256(f"{edge_voice_id}:+7%:{txt}".encode("utf-8")).hexdigest()[:16]
        mp = TTS_CACHE_DIR / f"edge_{h}.mp3"
        edge_map[(ai, li)] = mp
        if not (mp.is_file() and mp.stat().st_size > 200):
            edge_tasks.append((txt, mp))

    if edge_tasks:
        _synth_edge_batch(edge_tasks, voice_id=edge_voice_id, rate="+7%")

    for key_ij, mp in edge_map.items():
        if mp.is_file() and mp.stat().st_size > 200:
            clip_paths[key_ij] = mp
            engine_counts[edge_voice_id] = engine_counts.get(edge_voice_id, 0) + 1

    # Decode clips & build exact deterministic timeline (voice = clock!)
    cursor = 0.45  # Crisp 0.45s visual opening hook before first word
    timed_acts: list[dict[str, Any]] = []
    subtitle_cues: list[dict[str, Any]] = []
    speech_events: list[tuple[float, np.ndarray]] = []
    sfx_events: list[tuple[float, str]] = []

    for ai, act in enumerate(acts):
        act_start = round(cursor, 3)
        sfx_events.append((act_start + 0.04, str(act.get("sfx") or "matrix_lock")))
        if ai > 0:
            cursor += 0.30  # Clean visual arrival breath per act
        for li, ln in enumerate(act.get("lines") or []):
            clean_ln = str(ln).strip()
            if not clean_ln:
                continue
            src = clip_paths.get((ai, li))
            if src and src.is_file():
                tmp_wav = TTS_CACHE_DIR / f"_tmp_{ai}_{li}.48k.wav"
                arr = _decode_trimmed_48k_mono(ffmpeg, src, tmp_wav)
                tmp_wav.unlink(missing_ok=True)
                dur = arr.size / float(SR)
            else:
                dur = max(2.2, len(clean_ln) / 4.8)
                arr = np.zeros(int(round(dur * SR)), dtype=np.float64)

            c_start = round(cursor, 3)
            c_end = round(cursor + dur, 3)
            speech_events.append((c_start, arr))
            subtitle_cues.append({"index": len(subtitle_cues) + 1, "act_id": act["id"], "start_sec": c_start, "end_sec": c_end, "text": clean_ln})
            cursor += dur + 0.24  # Crisp documentary pause between sentences

        cursor += 0.48  # Act-ending visual settle beat
        act_copy = dict(act)
        act_copy["start_sec"] = act_start
        act_copy["end_sec"] = round(cursor, 3)
        timed_acts.append(act_copy)

    total_dur = round(cursor + 0.65, 3)
    if timed_acts:
        timed_acts[-1]["end_sec"] = total_dur

    # Mix 48kHz stereo master WAV
    master = _build_ambient_bed(total_dur)
    for t_s, kind in sfx_events:
        _mix_mono(master, t_s, _sfx_transition(kind), gain=0.72)
    for t_s, arr in speech_events:
        # Subtle sidechain ducking on ambient bed while narrator speaks
        i0 = max(0, int(round(t_s * SR)))
        i1 = min(master.shape[0], i0 + arr.size)
        master[i0:i1] *= 0.62
        _mix_mono(master, t_s, arr, gain=0.95, pan=0.0)

    peak = float(np.max(np.abs(master))) if master.size else 1.0
    if peak > 0.94:
        master = master * (0.94 / peak)
    pcm16 = np.clip(master * 32767.0, -32768, 32767).astype(np.int16)

    ts = int(time.time())
    wav_path = OUT_DIR / f"c2v_audio_{ts}.wav"
    with wave.open(str(wav_path), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm16.tobytes())

    srt_path = OUT_DIR / f"c2v_subtitles_{ts}.srt"
    srt_blocks = []
    for c in subtitle_cues:
        srt_blocks.append(f"{c['index']}\n{_fmt_srt_ts(c['start_sec'])} --> {_fmt_srt_ts(c['end_sec'])}\n{c['text']}\n")
    srt_path.write_text("\n".join(srt_blocks), encoding="utf-8")

    board["acts"] = timed_acts
    board["subtitle_cues"] = subtitle_cues
    board["duration_sec"] = total_dur

    voice_summary = ", ".join(f"{k}({v}句)" for k, v in engine_counts.items()) or "silent_clock"
    out = dict(storyboard)
    out["storyboard"] = board
    out["audio_wav_path"] = str(wav_path)
    out["srt_path"] = str(srt_path)
    out["duration_sec"] = total_dur
    out["voice_summary"] = voice_summary
    out["audio_headline"] = f"配音时钟锁定完成：总时长 {total_dur:.1f}s / {len(subtitle_cues)} 条同步字幕 / 声源 {voice_summary}"
    return out
