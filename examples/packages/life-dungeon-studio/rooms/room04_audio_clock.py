"""Room 04 · 冷峻游戏主持旁白配音时钟 & 六幕情绪混音房（严格执行第 5 幕硬切彻底静音 + 第 6 幕孤音与微信叮）。"""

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
TTS_CACHE = OUT_DIR / "tts_cache"
SR = 48000


def ensure_ffmpeg_bin() -> str:
    found = shutil.which("ffmpeg")
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or Path.home())
    for c in (home / "tools/ffmpeg/bin/ffmpeg.exe", Path("C:/ffmpeg/bin/ffmpeg.exe")):
        if c.is_file():
            return str(c)
    raise RuntimeError("未找到可用的 ffmpeg。")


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


def _synth_gemini_tts_pure(text: str, dst_wav: Path, key: str, voice_name: str = "Charon") -> bool:
    """严守 pure text only 原则，绝不拼接风格指令前缀避免被读出！"""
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
            r = requests.post(url, headers={"X-goog-api-key": key, "Content-Type": "application/json"}, json=body, timeout=35)
            if r.status_code == 429:
                continue
            if r.status_code == 200:
                for cand in r.json().get("candidates") or []:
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
                            if dst_wav.is_file() and dst_wav.stat().st_size > 400:
                                # Duration sanity guard (reject abnormal runaway audio)
                                try:
                                    with wave.open(str(dst_wav), "rb") as wchk:
                                        dur = wchk.getnframes() / float(wchk.getframerate())
                                    if dur > max(9.5, len(text) * 0.30 + 2.5):
                                        dst_wav.unlink(missing_ok=True)
                                        return False
                                except Exception:
                                    pass
                                return True
        except Exception:
            continue
    return False


def _synth_edge_batch(tasks: list[tuple[str, Path]], voice_id: str = "zh-CN-YunjianNeural", rate: str = "+8%") -> None:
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


def _decode_trimmed_48k(ffmpeg: str, src: Path, tmp_wav: Path) -> np.ndarray:
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-i", str(src), "-ar", str(SR), "-ac", "1", "-c:a", "pcm_s16le", str(tmp_wav)],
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


def _midi_hz(m: float) -> float:
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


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


def _piano(midi: float, dur: float = 1.5, vel: float = 0.6) -> np.ndarray:
    t = np.arange(int(SR * dur), dtype=np.float64) / SR
    f = _midi_hz(midi)
    env = np.exp(-t * 2.3) * (1.0 - np.exp(-t * 260.0))
    return env * (0.72 * np.sin(2 * np.pi * f * t) + 0.22 * np.sin(4 * np.pi * f * t) * np.exp(-t * 4.5)) * vel * 0.28


def _marimba(midi: float, dur: float = 0.30, vel: float = 0.55) -> np.ndarray:
    t = np.arange(int(SR * dur), dtype=np.float64) / SR
    f = _midi_hz(midi)
    env = np.exp(-t * 10.5) * (1.0 - np.exp(-t * 400.0))
    return env * (np.sin(2 * np.pi * f * t) + 0.24 * np.exp(-t * 24.0) * np.sin(8 * np.pi * f * t)) * vel * 0.22


def _sfx(kind: str) -> np.ndarray:
    if kind == "glitch_drop":
        rng = np.random.default_rng(77)
        t = np.arange(int(SR * 0.65), dtype=np.float64) / SR
        sub = np.sin(2 * np.pi * np.cumsum(94.0 * np.exp(-t * 3.8) + 34.0) / SR) * np.exp(-t * 4.2) * 0.55
        gl = rng.standard_normal(t.size) * ((np.sin(2 * np.pi * 40 * t) > 0.35).astype(np.float64)) * np.exp(-t * 14.0) * 0.26
        return sub + gl
    if kind == "wechat_ding":
        t = np.arange(int(SR * 0.38), dtype=np.float64) / SR
        s1 = np.sin(2 * np.pi * 1318.5 * t) * np.exp(-t * 16.0) * (1.0 - np.exp(-t * 800.0))
        t2 = np.maximum(0.0, t - 0.085)
        s2 = np.where(t >= 0.085, np.sin(2 * np.pi * 1760.0 * t2) * np.exp(-t2 * 11.0), 0.0)
        return (s1 + s2) * 0.36
    if kind == "pay_beep":
        t = np.arange(int(SR * 0.16), dtype=np.float64) / SR
        return np.sin(2 * np.pi * 2100.0 * t) * np.exp(-t * 24.0) * 0.28
    if kind == "water_pour_drop":
        rng = np.random.default_rng(19)
        t = np.arange(int(SR * 0.80), dtype=np.float64) / SR
        n = rng.standard_normal(t.size) * np.exp(-t * 3.5) * 0.14
        sub = np.sin(2 * np.pi * 56.0 * t) * np.exp(-t * 4.0) * 0.35
        return n + sub
    if kind == "clock_tick_fast":
        t = np.arange(int(SR * 0.05), dtype=np.float64) / SR
        return (np.sin(2 * np.pi * 1900.0 * t) + 0.5 * np.sin(2 * np.pi * 3200.0 * t)) * np.exp(-t * 95.0) * 0.32
    if kind == "hard_silence_click":
        t = np.arange(int(SR * 0.035), dtype=np.float64) / SR
        return np.sin(2 * np.pi * 2500.0 * t) * np.exp(-t * 150.0) * 0.42
    # default gentle camera/lunchbox click
    t = np.arange(int(SR * 0.08), dtype=np.float64) / SR
    return np.sin(2 * np.pi * 1450.0 * t) * np.exp(-t * 60.0) * 0.25


def _build_six_act_stereo_master(timeline: list[dict[str, Any]], speech_clips: list[np.ndarray], total_dur: float) -> np.ndarray:
    """严格按 style-bible.md §5 混音：第2-3幕轻快误导马林巴 -> 刀子真空 -> 第4幕紧张心跳 -> 第5幕硬切彻底静音 -> 第6幕孤音+微信叮！"""
    buf = np.zeros((int(round((total_dur + 0.3) * SR)), 2), dtype=np.float64)

    for seg in timeline:
        t0, t1 = float(seg["start_sec"]), float(seg["end_sec"])
        mood = str(seg.get("bgm_mood") or "deceptive")
        sfx_kind = str(seg.get("sfx") or "")

        # Synced SFX
        if sfx_kind == "likes_cascade":
            for k in range(4):
                _mix_mono(buf, t0 + 0.5 + k * 0.16, _sfx("wechat_ding"), gain=0.38, pan=-0.3 + k * 0.2)
        elif sfx_kind == "ending_piano_ding":
            _mix_mono(buf, t0 + 0.15, _piano(38, dur=3.4, vel=0.72), gain=0.70)
            _mix_mono(buf, t0 + 0.22, _piano(45, dur=2.9, vel=0.52), gain=0.52)
            _mix_mono(buf, max(t0 + 1.4, t1 - 1.55), _sfx("wechat_ding"), gain=0.88, pan=0.22)
        elif sfx_kind:
            _mix_mono(buf, t0 + 0.05, _sfx(sfx_kind), gain=0.75)

        # Six-Act BGM Curve (Act 5 hard_silence & knife_vacuum have ZERO BGM!)
        if mood in ("hard_silence", "knife_vacuum", "aftermath"):
            continue
        if mood == "hook":
            n = int(SR * (t1 - t0))
            tt = np.arange(n, dtype=np.float64) / SR
            drone = np.sin(2 * np.pi * 55.0 * tt) * 0.08 * np.clip(tt / 0.3, 0, 1) * np.clip((t1 - t0 - tt) / 0.3, 0, 1)
            _mix_mono(buf, t0, drone, gain=1.0)
        elif mood == "warm":
            notes = [60, 64, 67, 72]
            step = 0.85
            k = 0
            ct = t0 + 0.1
            while ct < t1 - 0.3:
                _mix_mono(buf, ct, _piano(notes[k % len(notes)], dur=1.4, vel=0.45), gain=0.48, pan=-0.15 if k % 2 == 0 else 0.15)
                ct += step
                k += 1
        elif mood == "deceptive":
            notes = [62, 65, 69, 65, 60, 64, 67, 64]
            step = 0.42
            k = 0
            ct = t0 + 0.08
            while ct < t1 - 0.2:
                _mix_mono(buf, ct, _marimba(notes[k % len(notes)], dur=0.28, vel=0.42), gain=0.46, pan=-0.22 if k % 2 == 0 else 0.22)
                ct += step
                k += 1
        elif mood == "tension":
            ct = t0 + 0.1
            while ct < t1 - 0.15:
                _mix_mono(buf, ct, _sfx("clock_tick_fast"), gain=0.34, pan=0.18)
                ct += 0.50
            n = int(SR * (t1 - t0))
            tt = np.arange(n, dtype=np.float64) / SR
            low = np.sin(2 * np.pi * 62.0 * tt) * 0.065 * np.linspace(0.4, 1.0, n)
            _mix_mono(buf, t0, low, gain=1.0)

    # Layer narrator voice with gentle sidechain ducking
    for seg, sp in zip(timeline, speech_clips):
        t_v = float(seg["voice_start_sec"])
        i0 = max(0, int(round(t_v * SR)))
        i1 = min(buf.shape[0], i0 + sp.size)
        buf[i0:i1] *= 0.55
        _mix_mono(buf, t_v, sp, gain=0.96, pan=0.0)

    peak = float(np.max(np.abs(buf))) if buf.size else 1.0
    if peak > 0.94:
        buf *= 0.94 / peak
    return buf


def _fmt_srt_ts(sec: float) -> str:
    ms = max(0, int(round(sec * 1000)))
    return f"{ms // 3600000:02d}:{(ms % 3600000) // 60000:02d}:{(ms % 60000) // 1000:02d},{ms % 1000:03d}"


def _split_subtitle_beats(text: str, max_chars: int = 22) -> list[str]:
    clean = (text or "").strip()
    if not clean:
        return []
    sents = [s.strip() for s in re.split(r"(?<=[。！？；])", clean) if s.strip()]
    beats: list[str] = []
    for sent in sents:
        if len(sent) <= max_chars:
            beats.append(sent)
            continue
        clauses = [c.strip() for c in re.split(r"(?<=[，、：])", sent) if c.strip()]
        buf = ""
        for cl in clauses:
            if buf and len(buf) + len(cl) > max_chars:
                beats.append(buf)
                buf = cl
            else:
                buf += cl
        if buf:
            beats.append(buf)
    merged: list[str] = []
    for b in beats:
        if merged and len(b) < 6 and len(merged[-1]) + len(b) <= max_chars + 7:
            merged[-1] += b
        else:
            merged.append(b)
    return merged


def synthesize_drama_audio(
    script_pack: dict[str, Any],
    audio_mode: str = "auto_gemini_or_edge",
) -> dict[str, Any]:
    """步骤 04：配音定钟（Gemini 3.8 Flash TTS Charon 纯正文），混入六幕情绪曲线与第5幕硬切静音。"""
    if script_pack.get("empty"):
        return script_pack

    ffmpeg = ensure_ffmpeg_bin()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    TTS_CACHE.mkdir(parents=True, exist_ok=True)

    shots = list(script_pack["script"]["shots"])
    mode = (audio_mode or "auto_gemini_or_edge").strip().lower()
    g_key = _read_env_or_hkcu("GEMINI_API_KEY")
    use_gemini = bool(g_key) and mode in ("auto_gemini_or_edge", "gemini_tts")

    clip_map: dict[int, Path] = {}
    eng_counts: dict[str, int] = {}

    if use_gemini:
        def _do_gem(idx_sh: tuple[int, dict[str, Any]]) -> tuple[int, Path | None]:
            i, sh = idx_sh
            txt = str(sh.get("narration") or "").strip()
            h = hashlib.sha256(f"ld_charon_pure:{txt}".encode()).hexdigest()[:16]
            wp = TTS_CACHE / f"gem_{h}.wav"
            if wp.is_file() and wp.stat().st_size > 400:
                return (i, wp)
            ok = _synth_gemini_tts_pure(txt, wp, g_key, voice_name="Charon")
            return (i, wp if ok else None)

        with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:
            for idx, wp in ex.map(_do_gem, list(enumerate(shots))):
                if wp is not None:
                    clip_map[idx] = wp
                    eng_counts["gemini-3.8-flash-tts"] = eng_counts.get("gemini-3.8-flash-tts", 0) + 1

    edge_tasks: list[tuple[str, Path]] = []
    edge_idx_map: dict[int, Path] = {}
    for i, sh in enumerate(shots):
        if i in clip_map:
            continue
        txt = str(sh.get("narration") or "").strip()
        h = hashlib.sha256(f"ld_yunjian:{txt}".encode()).hexdigest()[:16]
        mp = TTS_CACHE / f"edge_{h}.mp3"
        edge_idx_map[i] = mp
        if not (mp.is_file() and mp.stat().st_size > 200):
            edge_tasks.append((txt, mp))

    if edge_tasks:
        _synth_edge_batch(edge_tasks, voice_id="zh-CN-YunjianNeural", rate="+8%")
    for i, mp in edge_idx_map.items():
        if mp.is_file() and mp.stat().st_size > 200:
            clip_map[i] = mp
            eng_counts["edge-yunjian"] = eng_counts.get("edge-yunjian", 0) + 1

    # Decode clips & build exact timeline (Act 5 gets 0.45s dramatic hard-silence beat before narration!)
    cursor = 0.25
    timeline: list[dict[str, Any]] = []
    speech_clips: list[np.ndarray] = []
    srt_cues: list[dict[str, Any]] = []

    for i, sh in enumerate(shots):
        t0 = round(cursor, 3)
        lead_silence = 0.45 if (sh.get("bgm_mood") == "hard_silence" and i > 0 and shots[i - 1].get("bgm_mood") != "hard_silence") else 0.14
        voice_start = round(cursor + lead_silence, 3)
        src = clip_map.get(i)
        if src and src.is_file():
            tmp_w = TTS_CACHE / f"_dec_{i}.48k.wav"
            arr = _decode_trimmed_48k(ffmpeg, src, tmp_w)
            tmp_w.unlink(missing_ok=True)
            v_dur = arr.size / float(SR)
        else:
            txt = str(sh.get("narration") or "")
            v_dur = max(2.8, len(txt) / 5.0)
            arr = np.zeros(int(round(v_dur * SR)), dtype=np.float64)

        pause_after = float(sh.get("pause_after") or 0.26)
        if int(sh.get("act") or 0) == 6:
            pause_after = max(pause_after, 1.35)  # Quiet aftermath for the final WeChat ding!

        t1 = round(voice_start + v_dur + pause_after, 3)
        cursor = t1
        speech_clips.append(arr)

        # Allocate subtitle beats proportionally across voice_start .. voice_start + v_dur
        beats = _split_subtitle_beats(str(sh.get("narration") or ""), max_chars=24)
        total_chars = max(1, sum(len(b) for b in beats))
        b_cur = voice_start
        shot_beats: list[dict[str, Any]] = []
        for b_txt in beats:
            b_dur = v_dur * (len(b_txt) / float(total_chars))
            cue = {
                "index": len(srt_cues) + 1,
                "start_sec": round(b_cur, 3),
                "end_sec": round(b_cur + b_dur, 3),
                "text": b_txt,
            }
            srt_cues.append(cue)
            shot_beats.append(cue)
            b_cur += b_dur

        timeline.append(
            {
                "id": sh["id"],
                "index": sh["index"],
                "act": sh["act"],
                "act_name": sh["act_name"],
                "bgm_mood": sh.get("bgm_mood") or "deceptive",
                "sfx": sh.get("sfx") or "",
                "start_sec": t0,
                "voice_start_sec": voice_start,
                "end_sec": t1,
                "duration_sec": round(t1 - t0, 3),
                "beats": shot_beats,
            }
        )

    total_dur = round(cursor + 0.35, 3)
    master = _build_six_act_stereo_master(timeline, speech_clips, total_dur)
    pcm16 = np.clip(master * 32767.0, -32768, 32767).astype(np.int16)

    ts = int(time.time())
    wav_path = OUT_DIR / f"dungeon_audio_{ts}.wav"
    with wave.open(str(wav_path), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm16.tobytes())

    srt_path = OUT_DIR / f"dungeon_subtitles_{ts}.srt"
    srt_text = "\n".join(f"{c['index']}\n{_fmt_srt_ts(c['start_sec'])} --> {_fmt_srt_ts(c['end_sec'])}\n{c['text']}\n" for c in srt_cues)
    srt_path.write_text(srt_text, encoding="utf-8")

    v_sum = ", ".join(f"{k}({v}镜)" for k, v in eng_counts.items())
    return {
        "empty": False,
        "audio_wav_path": str(wav_path),
        "srt_path": str(srt_path),
        "duration_sec": total_dur,
        "timeline": timeline,
        "srt_cues": srt_cues,
        "voice_summary": v_sum,
        "audio_headline": f"六幕情绪音轨合成完成：总时长 {total_dur:.1f}s / {len(srt_cues)} 条无孤字字幕 / 声源 {v_sum}",
    }
