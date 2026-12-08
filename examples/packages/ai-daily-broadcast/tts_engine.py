"""Cross-platform neural TTS + broadcast audio mastering engine for ai-daily-broadcast.

Features:
- Primary: Microsoft Neural Chinese voices via edge-tts (works identically on Windows & Debian 13 Linux)
- Exact SentenceBoundary timing extraction -> clause-aligned zero-drift subtitles
- Broadcast sound design: subtle newsroom chapter chimes + sidechain-ducked low-level studio pad
- 48 kHz stereo PCM master WAV ready for FFmpeg -16 LUFS broadcast loudness normalization
"""

from __future__ import annotations

import asyncio
import json
import math
import os
import re
import subprocess
import sys
import wave
from pathlib import Path
from typing import Any

import numpy as np

SAMPLE_RATE = 48000

VOICE_PROFILES: dict[str, dict[str, str]] = {
    "yunyang-news": {
        "voice": "zh-CN-YunyangNeural",
        "rate": "+28%",
        "pitch": "+0Hz",
        "label": "云扬 · 高密度新闻快报男声 (edge-tts)",
    },
    "yunjian-host": {
        "voice": "zh-CN-YunjianNeural",
        "rate": "+28%",
        "pitch": "+0Hz",
        "label": "云健 · 快节奏科技演播男声 (edge-tts)",
    },
    "yunxi-talk": {
        "voice": "zh-CN-YunxiNeural",
        "rate": "+26%",
        "pitch": "+0Hz",
        "label": "云希 · 干练主理人男声 (edge-tts)",
    },
    "xiaoxiao-anchor": {
        "voice": "zh-CN-XiaoxiaoNeural",
        "rate": "+26%",
        "pitch": "+0Hz",
        "label": "晓晓 · 干练新闻女主播 (edge-tts)",
    },
}


def _opt_env(name: str) -> str:
    val = os.environ.get(name, "").strip()
    if val.lower() in ("", "none", "off", "false", "null", "-"):
        return ""
    return val


def _split_clauses(text: str, max_chars: int = 24) -> list[str]:
    clean = re.sub(r"\s+", " ", (text or "").strip())
    if not clean:
        return []
    parts = [p.strip() for p in re.split(r"(?<=[，。！？；：、])|(?<=—{2})", clean) if p.strip()]
    out: list[str] = []
    for p in parts:
        p = p.strip(" ，。！？；：、\"'“”")
        if not p:
            continue
        # Merge very short trailing fragments with previous if total fits
        if out and len(p) <= 5 and len(out[-1]) + 1 + len(p) <= max_chars:
            out[-1] = f"{out[-1]}，{p}"
            continue
        while len(p) > max_chars:
            # Try to split cleanly on a space if English words are present
            cut = max_chars
            sp = p.rfind(" ", max_chars // 2, max_chars)
            if sp > 0:
                cut = sp
            out.append(p[:cut].strip())
            p = p[cut:].strip()
        if p:
            out.append(p)
    return out or [clean[:max_chars]]


def _build_subtitle_cues(
    text: str,
    boundaries: list[dict[str, Any]],
    total_speech_sec: float,
    max_chars: int = 24,
) -> list[dict[str, Any]]:
    """Convert edge-tts SentenceBoundary timings into tight clause-level subtitle cues."""
    cues: list[dict[str, Any]] = []
    if boundaries:
        for idx, b in enumerate(boundaries):
            s_start = float(b["offset_sec"])
            s_dur = max(0.25, float(b["dur_sec"]))
            s_end = s_start + s_dur
            if idx + 1 < len(boundaries):
                next_start = float(boundaries[idx + 1]["offset_sec"])
                if next_start > s_start + 0.15:
                    s_end = min(max(s_end, next_start), total_speech_sec)
            else:
                s_end = max(s_end, total_speech_sec)
            clauses = _split_clauses(str(b.get("text") or ""), max_chars=max_chars)
            if not clauses:
                continue
            weights = [max(2, len(c)) for c in clauses]
            w_sum = float(sum(weights))
            cur = s_start
            span = max(0.25, s_end - s_start)
            for ci, (cl, wt) in enumerate(zip(clauses, weights)):
                cdur = span * (wt / w_sum)
                nxt = s_end if ci == len(clauses) - 1 else cur + cdur
                cues.append({"start": round(cur, 3), "end": round(nxt, 3), "text": cl})
                cur = nxt
    if not cues:
        clauses = _split_clauses(text, max_chars=max_chars)
        weights = [max(2, len(c)) for c in clauses]
        w_sum = float(sum(weights) or 1)
        cur = 0.0
        for ci, (cl, wt) in enumerate(zip(clauses, weights)):
            nxt = total_speech_sec if ci == len(clauses) - 1 else cur + total_speech_sec * (wt / w_sum)
            cues.append({"start": round(cur, 3), "end": round(nxt, 3), "text": cl})
            cur = nxt
    return cues


async def _synth_one_edge(
    seg_id: str,
    text: str,
    voice: str,
    rate: str,
    pitch: str,
    mp3_path: Path,
    proxy: str,
    sem: asyncio.Semaphore,
) -> list[dict[str, Any]]:
    import edge_tts

    async with sem:
        last_err: Exception | None = None
        # Try direct connection first (edge-tts WSS often works directly even when HTTP proxy blocks WSS),
        # then fall back to configured proxy on retry.
        proxy_order = [""] + ([proxy] if proxy else []) + [""]
        for attempt, px in enumerate(proxy_order):
            try:
                kwargs: dict[str, Any] = {"voice": voice, "rate": rate, "pitch": pitch}
                if px:
                    kwargs["proxy"] = px
                comm = edge_tts.Communicate(text, **kwargs)
                boundaries: list[dict[str, Any]] = []
                audio_chunks = bytearray()
                async for chunk in comm.stream():
                    ctype = chunk.get("type")
                    if ctype == "audio":
                        audio_chunks.extend(chunk["data"])
                    elif ctype in ("SentenceBoundary", "WordBoundary"):
                        boundaries.append(
                            {
                                "type": ctype,
                                "offset_sec": float(chunk.get("offset", 0)) / 10_000_000.0,
                                "dur_sec": float(chunk.get("duration", 0)) / 10_000_000.0,
                                "text": str(chunk.get("text") or ""),
                            }
                        )
                if len(audio_chunks) < 512:
                    raise RuntimeError(f"edge-tts returned empty audio for {seg_id}")
                mp3_path.write_bytes(bytes(audio_chunks))
                # Prefer SentenceBoundary if present, else merge WordBoundary
                sent_b = [b for b in boundaries if b["type"] == "SentenceBoundary"]
                return sent_b or boundaries
            except Exception as exc:
                last_err = exc
                await asyncio.sleep(0.8 * (attempt + 1))
        raise RuntimeError(f"edge-tts synthesis failed for {seg_id}: {last_err}")


def _decode_to_mono_48k(src_path: Path, wav_path: Path, ffmpeg_bin: str) -> None:
    cmd = [
        ffmpeg_bin,
        "-y",
        "-loglevel",
        "error",
        "-i",
        str(src_path),
        "-ac",
        "1",
        "-ar",
        str(SAMPLE_RATE),
        "-sample_fmt",
        "s16",
        str(wav_path),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, timeout=45, check=False)
    if res.returncode != 0 or not wav_path.is_file():
        raise RuntimeError(f"ffmpeg audio decode failed: {res.stderr.strip()}")


def _trim_silence(samples: np.ndarray, threshold: float = 0.008, pad_sec: float = 0.08) -> np.ndarray:
    """Trim excessive leading/trailing dead air from TTS output while preserving natural breath."""
    if len(samples) == 0:
        return samples
    abs_s = np.abs(samples)
    idx = np.where(abs_s > threshold)[0]
    if len(idx) == 0:
        return samples
    pad = int(SAMPLE_RATE * pad_sec)
    start = max(0, int(idx[0]) - pad)
    end = min(len(samples), int(idx[-1]) + pad)
    return samples[start:end]


def _read_mono_float(wav_path: Path) -> np.ndarray:
    with wave.open(str(wav_path), "rb") as wf:
        raw = wf.readframes(wf.getnframes())
    arr = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
    return arr


def _synth_windows_sapi_fallback(segments: list[dict[str, Any]], work_dir: Path, ffmpeg_bin: str) -> tuple[dict[str, np.ndarray], dict[str, list[dict[str, Any]]], str]:
    """Fallback for offline Windows machines when edge-tts is unreachable."""
    manifest_in = work_dir / "sapi_jobs.json"
    jobs = []
    raw_wavs: dict[str, Path] = {}
    for seg in segments:
        wp = work_dir / f"{seg['id']}_sapi.wav"
        raw_wavs[seg["id"]] = wp
        jobs.append({"text": seg["text"], "out": str(wp)})
    manifest_in.write_text(json.dumps(jobs, ensure_ascii=False), encoding="utf-8")

    ps_script = work_dir / "sapi_tts.ps1"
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
$synth.Rate = 1
$synth.Volume = 100
$jobs = Get-Content -Raw -Encoding UTF8 '{str(manifest_in).replace("'", "''")}' | ConvertFrom-Json
foreach ($j in $jobs) {{
  $synth.SetOutputToWaveFile($j.out)
  $synth.Speak($j.text)
}}
$synth.SetOutputToNull()
$synth.Dispose()
""",
        encoding="utf-8-sig",
    )
    sys_root = os.environ.get("SystemRoot", r"C:\Windows")
    ps_exe = str(Path(sys_root) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe")
    proc = subprocess.run([ps_exe, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ps_script)], capture_output=True, text=True, timeout=90, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"Windows SAPI fallback failed: {proc.stderr.strip()}")
    audio_map: dict[str, np.ndarray] = {}
    bound_map: dict[str, list[dict[str, Any]]] = {}
    for seg in segments:
        norm_wav = work_dir / f"{seg['id']}_48k.wav"
        _decode_to_mono_48k(raw_wavs[seg["id"]], norm_wav, ffmpeg_bin)
        audio_map[seg["id"]] = _trim_silence(_read_mono_float(norm_wav))
        bound_map[seg["id"]] = []
    return audio_map, bound_map, "Windows SAPI 中文兜底语音"


def _make_chapter_chime(is_intro: bool = False) -> np.ndarray:
    """Synthesize a crisp, understated broadcast glass/marimba transition chime (stereo 48kHz)."""
    dur = 0.65 if is_intro else 0.48
    n = int(SAMPLE_RATE * dur)
    t = np.arange(n, dtype=np.float32) / float(SAMPLE_RATE)
    notes = [(523.25, 0.0, 0.40), (659.25, 0.08, 0.34), (783.99, 0.16, 0.30)] if is_intro else [(587.33, 0.0, 0.32), (880.00, 0.075, 0.24)]
    left = np.zeros(n, dtype=np.float32)
    right = np.zeros(n, dtype=np.float32)
    for idx, (freq, onset, amp) in enumerate(notes):
        mask = t >= onset
        lt = t[mask] - onset
        attack = np.minimum(1.0, lt / 0.012)
        decay = np.exp(-lt * 6.2)
        env = attack * decay * amp
        tone = np.sin(2.0 * math.pi * freq * lt) + 0.22 * np.sin(2.0 * math.pi * freq * 2.0 * lt) * np.exp(-lt * 10.0)
        pan_l = 0.65 if idx % 2 == 0 else 0.45
        pan_r = 1.0 - pan_l + 0.1
        left[mask] += tone * env * pan_l
        right[mask] += tone * env * pan_r
    return np.stack([left, right], axis=1) * 0.26


def _make_studio_bed(total_samples: int) -> np.ndarray:
    """Generate a subtle, royalty-free editorial newsroom ambient synth bed (stereo 48kHz)."""
    t = np.arange(total_samples, dtype=np.float32) / float(SAMPLE_RATE)
    # 4-bar chord progression (each chord 4.0 seconds = 16s loop): Am9 -> Fmaj7 -> Cmaj9 -> G6
    chords = [
        (110.00, 164.81, 220.00, 261.63, 329.63),
        (87.31, 130.81, 174.61, 220.00, 261.63),
        (130.81, 196.00, 246.94, 293.66, 329.63),
        (98.00, 146.83, 196.00, 246.94, 329.63),
    ]
    bar_sec = 4.0
    left = np.zeros(total_samples, dtype=np.float32)
    right = np.zeros(total_samples, dtype=np.float32)
    step_samples = int(SAMPLE_RATE * bar_sec)
    fade_n = int(SAMPLE_RATE * 0.45)
    for bar_idx in range((total_samples // step_samples) + 2):
        s0 = bar_idx * step_samples
        if s0 >= total_samples:
            break
        s1 = min(total_samples, s0 + step_samples + fade_n)
        lt = t[s0:s1]
        n_seg = len(lt)
        win = np.ones(n_seg, dtype=np.float32)
        if n_seg > fade_n:
            win[:fade_n] = np.linspace(0.0, 1.0, fade_n, dtype=np.float32)
            win[-fade_n:] = np.linspace(1.0, 0.0, fade_n, dtype=np.float32)
        chord = chords[bar_idx % len(chords)]
        pad_l = np.zeros(n_seg, dtype=np.float32)
        pad_r = np.zeros(n_seg, dtype=np.float32)
        for ci, freq in enumerate(chord):
            wt = 0.28 if ci == 0 else (0.16 if ci < 3 else 0.09)
            detune = 1.0 + (0.0014 if ci % 2 == 0 else -0.0014)
            pad_l += wt * np.sin(2.0 * math.pi * freq * lt)
            pad_r += wt * np.sin(2.0 * math.pi * freq * detune * lt + 0.4)
        left[s0:s1] += pad_l * win
        right[s0:s1] += pad_r * win

    # Very subtle editorial rhythmic pulse (110 BPM muted low sine tick)
    beat_sec = 60.0 / 110.0
    beat_phase = np.mod(t, beat_sec)
    pulse = np.exp(-beat_phase * 22.0) * np.sin(2.0 * math.pi * 130.81 * beat_phase) * 0.07
    # Gentle 0.25Hz breathing envelope
    breath = 0.85 + 0.15 * np.sin(2.0 * math.pi * 0.22 * t)
    stereo = np.stack([(left + pulse) * breath, (right + pulse) * breath], axis=1)
    peak = max(1e-4, float(np.max(np.abs(stereo))))
    return stereo / peak


def _compute_frame_envelope(samples: np.ndarray, n_frames: int, fps: int) -> list[float]:
    if n_frames <= 0:
        return []
    spf = max(1, int(round(SAMPLE_RATE / float(fps))))
    env: list[float] = []
    for fi in range(n_frames):
        s0 = fi * spf
        s1 = min(len(samples), s0 + spf)
        if s0 >= len(samples) or s1 <= s0:
            env.append(0.03)
        else:
            chunk = samples[s0:s1]
            rms = float(np.sqrt(np.mean(chunk * chunk)))
            env.append(round(min(1.0, rms * 3.1), 4))
    return env


def synthesize_broadcast_audio(
    script_data: dict[str, Any],
    voice_profile: str,
    bgm_mode: str,
    work_dir: Path,
    ffmpeg_bin: str = "ffmpeg",
    fps: int = 30,
    subtitle_max_chars: int = 24,
) -> dict[str, Any]:
    """Synthesize all voice segments, mix broadcast sound design, and export master WAV + timeline JSON."""
    work_dir.mkdir(parents=True, exist_ok=True)
    profile = VOICE_PROFILES.get(voice_profile, VOICE_PROFILES["yunyang-news"])
    proxy = _opt_env("CF_HTTP_PROXY") or _opt_env("HTTPS_PROXY") or _opt_env("HTTP_PROXY")

    # Build ordered spoken segments + macro chapter grouping (keeps progress bar crisp even at 12+ items)
    items = script_data.get("items") or []
    raw_segments: list[dict[str, Any]] = [
        {
            "id": "intro",
            "chapter_idx": 0,
            "chapter_label": str(script_data.get("opening_index_label") or "开场")[:8],
            "phase": "intro",
            "item_index": 0,
            "text": str(script_data.get("opening_hook") or "").strip(),
            "lead_in_sec": 0.22,
            "pause_after_sec": 0.14,
            "chime": "intro",
        }
    ]
    # Group items into 4 thematic chapters when > 6 items or explicit chapter_group is provided
    use_groups = len(items) > 6 or any(str(it.get("chapter_group") or "").strip() for it in items)
    default_groups = ["01 焦点博弈", "02 本地算力", "03 Agent基建", "04 工程一线"]
    group_order: list[str] = []
    prev_ch_idx = 0
    for idx, it in enumerate(items, 1):
        if use_groups:
            g_lbl = str(it.get("chapter_group") or "").strip()
            if not g_lbl:
                gi = min(len(default_groups) - 1, ((idx - 1) * len(default_groups)) // max(1, len(items)))
                g_lbl = default_groups[gi]
            g_lbl = g_lbl[:10]
            if g_lbl not in group_order:
                group_order.append(g_lbl)
            ch_idx = group_order.index(g_lbl) + 1
            ch_lbl = g_lbl
        else:
            ch_idx = idx
            ch_lbl = str(it.get("index_label") or f"{idx:02d} {str(it.get('tag') or '热点')[:4]}")[:10]

        is_new_group = ch_idx != prev_ch_idx
        prev_ch_idx = ch_idx
        fact_txt = str(it.get("narration_fact") or "").strip()
        take_txt = str(it.get("narration_take") or "").strip()

        raw_segments.append(
            {
                "id": f"item{idx}_fact",
                "chapter_idx": ch_idx,
                "chapter_label": ch_lbl,
                "phase": "fact",
                "item_index": idx,
                "text": fact_txt,
                "lead_in_sec": 0.28 if is_new_group else 0.16,
                "pause_after_sec": 0.08 if take_txt else 0.14,
                "chime": "chapter" if is_new_group else "",
            }
        )
        if take_txt:
            raw_segments.append(
                {
                    "id": f"item{idx}_take",
                    "chapter_idx": ch_idx,
                    "chapter_label": ch_lbl,
                    "phase": "take",
                    "item_index": idx,
                    "text": take_txt,
                    "lead_in_sec": 0.08,
                    "pause_after_sec": 0.14,
                    "chime": "",
                }
            )
    outro_ch_idx = (len(group_order) + 1) if use_groups else (len(items) + 1)
    raw_segments.append(
        {
            "id": "outro",
            "chapter_idx": outro_ch_idx,
            "chapter_label": str(script_data.get("outro_index_label") or "结语")[:8],
            "phase": "outro",
            "item_index": 0,
            "text": str(script_data.get("outro_cta") or "").strip(),
            "lead_in_sec": 0.22,
            "pause_after_sec": 0.45,
            "chime": "chapter",
        }
    )

    # Synthesize via edge-tts (primary), with clean fallback on Windows/offline
    audio_map: dict[str, np.ndarray] = {}
    bound_map: dict[str, list[dict[str, Any]]] = {}
    voice_engine_label = profile["label"]

    try:
        async def _run_all() -> dict[str, list[dict[str, Any]]]:
            sem = asyncio.Semaphore(8)
            tasks = []
            for seg in raw_segments:
                mp3 = work_dir / f"{seg['id']}.mp3"
                tasks.append(
                    _synth_one_edge(
                        seg["id"],
                        seg["text"] or "新闻播报",
                        profile["voice"],
                        profile["rate"],
                        profile["pitch"],
                        mp3,
                        proxy,
                        sem,
                    )
                )
            res = await asyncio.gather(*tasks)
            return {seg["id"]: b for seg, b in zip(raw_segments, res)}

        # Always execute asyncio.run in a dedicated worker thread so FastMCP's own active event loop
        # never triggers "asyncio.run() cannot be called from a running event loop".
        import concurrent.futures
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as _pool:
            bound_map = _pool.submit(lambda: asyncio.run(_run_all())).result(timeout=120)
        for seg in raw_segments:
            mp3 = work_dir / f"{seg['id']}.mp3"
            wav48 = work_dir / f"{seg['id']}_48k.wav"
            _decode_to_mono_48k(mp3, wav48, ffmpeg_bin)
            raw_samples = _read_mono_float(wav48)
            # Measure how much leading silence we trimmed so SentenceBoundary offsets stay exact
            abs_s = np.abs(raw_samples)
            nz = np.where(abs_s > 0.008)[0]
            trim_start = max(0, int(nz[0]) - int(SAMPLE_RATE * 0.06)) if len(nz) else 0
            trim_end = min(len(raw_samples), int(nz[-1]) + int(SAMPLE_RATE * 0.08)) if len(nz) else len(raw_samples)
            audio_map[seg["id"]] = raw_samples[trim_start:trim_end]
            shift_sec = trim_start / float(SAMPLE_RATE)
            if shift_sec > 0.0:
                for b in bound_map[seg["id"]]:
                    b["offset_sec"] = max(0.0, float(b["offset_sec"]) - shift_sec)
    except Exception as edge_err:
        if sys.platform == "win32":
            audio_map, bound_map, voice_engine_label = _synth_windows_sapi_fallback(raw_segments, work_dir, ffmpeg_bin)
        else:
            raise RuntimeError(f"神经配音 edge-tts 失败: {edge_err}") from edge_err

    # Assemble frame-accurate timeline & voice track
    seg_timeline: list[dict[str, Any]] = []
    voice_chunks: list[np.ndarray] = []
    chime_events: list[tuple[int, str]] = []
    cur_frame = 0
    cur_sample = 0

    for seg in raw_segments:
        speech = audio_map[seg["id"]]
        speech_sec = max(0.8, len(speech) / float(SAMPLE_RATE))
        lead_sec = float(seg["lead_in_sec"])
        pause_sec = float(seg["pause_after_sec"])

        total_seg_sec = lead_sec + speech_sec + pause_sec
        n_frames = max(int(fps * 1.0), int(round(total_seg_sec * fps)))
        exact_samples = int(round((n_frames / float(fps)) * SAMPLE_RATE))

        lead_samples = int(round(lead_sec * SAMPLE_RATE))
        seg_buf = np.zeros(exact_samples, dtype=np.float32)
        copy_end = min(exact_samples, lead_samples + len(speech))
        if copy_end > lead_samples:
            seg_buf[lead_samples:copy_end] = speech[: copy_end - lead_samples]

        if seg["chime"] and bgm_mode != "voice-only":
            chime_events.append((cur_sample + int(SAMPLE_RATE * 0.04), seg["chime"]))

        raw_cues = _build_subtitle_cues(seg["text"], bound_map.get(seg["id"], []), speech_sec, max_chars=subtitle_max_chars)
        shifted_cues = [
            {
                "start": round(c["start"] + lead_sec, 3),
                "end": round(c["end"] + lead_sec, 3),
                "text": c["text"],
            }
            for c in raw_cues
        ]

        env = _compute_frame_envelope(seg_buf, n_frames, fps)
        seg_timeline.append(
            {
                "id": seg["id"],
                "chapter_idx": seg["chapter_idx"],
                "chapter_label": seg["chapter_label"],
                "phase": seg["phase"],
                "item_index": seg["item_index"],
                "start_frame": cur_frame,
                "end_frame": cur_frame + n_frames,
                "n_frames": n_frames,
                "lead_in_sec": lead_sec,
                "duration_sec": round(n_frames / float(fps), 3),
                "subtitles": shifted_cues,
                "env": env,
            }
        )
        voice_chunks.append(seg_buf)
        cur_frame += n_frames
        cur_sample += exact_samples

    master_voice = np.concatenate(voice_chunks) if voice_chunks else np.zeros(SAMPLE_RATE, dtype=np.float32)
    total_samples = len(master_voice)

    # Stereo broadcast mix: centered clean voice + sidechain-ducked studio pad + chapter chimes
    mix = np.stack([master_voice, master_voice], axis=1)

    if bgm_mode == "studio-ambient":
        bed = _make_studio_bed(total_samples)
        # Compute smooth sidechain voice detector (windowed RMS -> ducking gain)
        block = 1200  # 25ms blocks
        n_blocks = (total_samples + block - 1) // block
        gains = np.full(n_blocks, 0.105, dtype=np.float32)  # ~ -19.5 dB during pauses
        for bi in range(n_blocks):
            b0 = bi * block
            b1 = min(total_samples, b0 + block)
            rms = float(np.sqrt(np.mean(master_voice[b0:b1] ** 2)))
            if rms > 0.014:
                gains[bi] = 0.042  # ~ -27.5 dB tucked smoothly beneath anchor voice
        # Smooth attack/release curve
        smooth_g = np.copy(gains)
        for bi in range(1, n_blocks):
            alpha = 0.35 if gains[bi] < smooth_g[bi - 1] else 0.09
            smooth_g[bi] = smooth_g[bi - 1] * (1.0 - alpha) + gains[bi] * alpha
        sample_gain = np.repeat(smooth_g, block)[:total_samples]
        # Fade in/out gently at edges
        fi_n = min(total_samples, int(SAMPLE_RATE * 0.6))
        fo_n = min(total_samples, int(SAMPLE_RATE * 1.0))
        sample_gain[:fi_n] *= np.linspace(0.0, 1.0, fi_n, dtype=np.float32)
        sample_gain[-fo_n:] *= np.linspace(1.0, 0.0, fo_n, dtype=np.float32)
        mix += bed * sample_gain[:, None]

    if bgm_mode in ("studio-ambient", "chime-only"):
        intro_chime = _make_chapter_chime(is_intro=True)
        chap_chime = _make_chapter_chime(is_intro=False)
        for offset_s, kind in chime_events:
            chime = intro_chime if kind == "intro" else chap_chime
            end_s = min(total_samples, offset_s + len(chime))
            if end_s > offset_s:
                mix[offset_s:end_s] += chime[: end_s - offset_s]

    # Soft peak limiter (prevents any clipping before FFmpeg loudnorm)
    peak = float(np.max(np.abs(mix))) if len(mix) else 1.0
    if peak > 0.94:
        mix = mix * (0.94 / peak)
    pcm16 = np.clip(mix * 32767.0, -32768, 32767).astype(np.int16)

    master_wav = work_dir / "master_mix.wav"
    with wave.open(str(master_wav), "wb") as wf_out:
        wf_out.setnchannels(2)
        wf_out.setsampwidth(2)
        wf_out.setframerate(SAMPLE_RATE)
        wf_out.writeframes(pcm16.tobytes())

    # Aggregate proportional Chapter Index Markers for the persistent progress bar & B站/YouTube description
    chapters_by_idx: dict[int, dict[str, Any]] = {}
    for seg in seg_timeline:
        ci = int(seg["chapter_idx"])
        if ci not in chapters_by_idx:
            chapters_by_idx[ci] = {
                "chapter_idx": ci,
                "label": seg["chapter_label"],
                "item_index": seg["item_index"],
                "start_frame": seg["start_frame"],
                "end_frame": seg["end_frame"],
            }
        else:
            chapters_by_idx[ci]["end_frame"] = max(chapters_by_idx[ci]["end_frame"], seg["end_frame"])

    chapters: list[dict[str, Any]] = []
    for ci in sorted(chapters_by_idx.keys()):
        ch = chapters_by_idx[ci]
        ch["start_sec"] = round(ch["start_frame"] / float(fps), 2)
        ch["end_sec"] = round(ch["end_frame"] / float(fps), 2)
        ch["duration_sec"] = round((ch["end_frame"] - ch["start_frame"]) / float(fps), 2)
        chapters.append(ch)

    plan = {
        "fps": fps,
        "sample_rate": SAMPLE_RATE,
        "voice_engine": voice_engine_label,
        "bgm_mode": bgm_mode,
        "total_frames": cur_frame,
        "duration_sec": round(cur_frame / float(fps), 2),
        "master_wav": str(master_wav),
        "chapters": chapters,
        "segments": seg_timeline,
    }
    plan_path = work_dir / "audio_plan.json"
    plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2), encoding="utf-8")

    return {
        "work_dir": str(work_dir),
        "plan_path": str(plan_path),
        "master_wav": str(master_wav),
        "voice_engine": voice_engine_label,
        "fps": fps,
        "total_frames": cur_frame,
        "duration_sec": plan["duration_sec"],
        "chapters": chapters,
    }
