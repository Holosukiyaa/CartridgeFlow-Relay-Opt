"""Room 04 · 并发神经配音与毫秒级时间轴测算（4 路并发 Edge-TTS + 内容哈希 WAV 缓存 + 自然呼吸气口拼合）。"""

from __future__ import annotations

import asyncio
import concurrent.futures
import hashlib
import os
import shutil
import subprocess
import wave
from datetime import datetime
from pathlib import Path
from typing import Any

ROOT_DIR = Path(__file__).resolve().parent.parent

VOICES: dict[str, tuple[str, str]] = {
    "yunyang": ("zh-CN-YunyangNeural", "云扬 · 沉稳新闻男声"),
    "xiaoxiao": ("zh-CN-XiaoxiaoNeural", "晓晓 · 清亮晨报女声"),
    "yunxi": ("zh-CN-YunxiNeural", "云希 · 深度叙事男声"),
}

STYLE_VOICE_PACING: dict[str, tuple[str, float]] = {
    "crisp_anchor": ("+11%", 0.19),
    "deep_analyst": ("+5%", 0.26),
    "insider_brief": ("+14%", 0.15),
}

LEAD_IN_SEC = 0.14
TAIL_PAD_SEC = 0.55


def ensure_ffmpeg_bin() -> str:
    env_bin = (os.environ.get("CF_FFMPEG_BIN") or "").strip()
    if env_bin and Path(env_bin).is_file():
        return env_bin
    found = shutil.which(env_bin or "ffmpeg")
    if found:
        return found
    home = Path(os.environ.get("USERPROFILE") or Path.home())
    for cand in (
        home / "tools/ffmpeg/bin/ffmpeg.exe",
        Path("C:/ffmpeg/bin/ffmpeg.exe"),
        Path("/usr/bin/ffmpeg"),
    ):
        if cand.is_file():
            return str(cand)
    raise RuntimeError("未找到可用的 ffmpeg 可执行文件，请检查 PATH 或设置 CF_FFMPEG_BIN。")


def fmt_tc(sec: float) -> str:
    s = max(0, int(round(sec)))
    return f"{s // 60:02d}:{s % 60:02d}"


def _silence_bytes(sec: float, rate: int = 48000, channels: int = 2) -> bytes:
    return b"\x00" * (max(0, int(round(sec * rate))) * channels * 2)


def _mp3_to_pcm_wav(ffmpeg: str, src_mp3: Path, dst_wav: Path) -> float:
    subprocess.run(
        [ffmpeg, "-nostdin", "-y", "-i", str(src_mp3), "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le", str(dst_wav)],
        check=True,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    with wave.open(str(dst_wav), "rb") as w:
        return w.getnframes() / float(w.getframerate())


def _wav_duration_sec(wav_path: Path) -> float:
    with wave.open(str(wav_path), "rb") as w:
        return w.getnframes() / float(w.getframerate())


def _synth_batch_edge_tts(tasks: list[tuple[str, Path]], voice_id: str, rate: str) -> None:
    if not tasks:
        return
    import edge_tts

    proxy_env = (os.environ.get("CF_HTTP_PROXY") or "").strip()
    attempts: list[str | None] = [None] + ([proxy_env] if proxy_env else [])

    async def _one(sem: asyncio.Semaphore, text: str, out_mp3: Path) -> None:
        async with sem:
            last_err: Exception | None = None
            for retry in range(3):
                for proxy in attempts:
                    try:
                        comm = edge_tts.Communicate(text=text, voice=voice_id, rate=rate, proxy=proxy or None)
                        await comm.save(str(out_mp3))
                        if out_mp3.is_file() and out_mp3.stat().st_size > 200:
                            return
                    except Exception as exc:
                        last_err = exc
                if retry < 2:
                    await asyncio.sleep(0.6 * (2 ** retry))
            raise RuntimeError(f"神经配音合成失败（已重试 3 次）: {last_err}")

    async def _all() -> None:
        sem = asyncio.Semaphore(4)
        await asyncio.gather(*(_one(sem, txt, mp3) for txt, mp3 in tasks))

    asyncio.run(_all())


def synthesize_news_voice(
    deck: dict[str, Any],
    voice: str = "yunyang",
    editorial_style: str = "crisp_anchor",
) -> dict[str, Any]:
    """4 路并发合成分镜配音，拼合自然呼吸气口并输出毫秒级章节与字幕切换时间轴。"""
    ffmpeg = ensure_ffmpeg_bin()
    media_dir = Path((os.environ.get("CF_MEDIA_DIR") or "").strip() or str(ROOT_DIR / "out"))
    media_dir.mkdir(parents=True, exist_ok=True)
    cache_dir = media_dir / ".tts_cache"
    cache_dir.mkdir(parents=True, exist_ok=True)

    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    work_dir = media_dir / f".c2v_work_{stamp}"
    audio_dir = work_dir / "audio"
    audio_dir.mkdir(parents=True, exist_ok=True)

    voice_key = voice if voice in VOICES else "yunyang"
    voice_id, voice_base_lbl = VOICES[voice_key]
    tts_rate, pause_between = STYLE_VOICE_PACING.get(editorial_style, ("+11%", 0.19))
    voice_label = f"{voice_base_lbl} ({tts_rate})"

    shots: list[dict[str, Any]] = list(deck.get("shots") or [])
    speeches = [(s.get("speech") or s.get("headline") or "请看下一条动态。").strip() for s in shots]

    cache_paths: list[Path] = []
    tts_tasks: list[tuple[str, Path]] = []
    miss_indices: list[int] = []
    cache_hits = 0

    for idx, txt in enumerate(speeches):
        key_hash = hashlib.sha256(f"{voice_id}|{tts_rate}|{txt}".encode("utf-8")).hexdigest()[:16]
        c_wav = cache_dir / f"{voice_key}_{key_hash}.wav"
        cache_paths.append(c_wav)
        if c_wav.is_file() and c_wav.stat().st_size > 1000:
            cache_hits += 1
        else:
            miss_indices.append(idx)
            tts_tasks.append((txt, audio_dir / f"clip_{idx:03d}.mp3"))

    if tts_tasks:
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
            pool.submit(_synth_batch_edge_tts, tts_tasks, voice_id, tts_rate).result()

    master_wav = work_dir / "master.wav"
    segments: list[dict[str, Any]] = []
    chapters: list[dict[str, Any]] = []
    seen_chapters: set[str] = set()
    cursor = 0.0

    with wave.open(str(master_wav), "wb") as out_w:
        out_w.setnchannels(2)
        out_w.setsampwidth(2)
        out_w.setframerate(48000)
        out_w.writeframes(_silence_bytes(LEAD_IN_SEC))
        cursor += LEAD_IN_SEC

        for idx, (shot, speech) in enumerate(zip(shots, speeches)):
            c_wav = cache_paths[idx]
            if idx in miss_indices:
                mp3 = audio_dir / f"clip_{idx:03d}.mp3"
                wav = audio_dir / f"clip_{idx:03d}.wav"
                speech_dur = _mp3_to_pcm_wav(ffmpeg, mp3, wav)
                try:
                    shutil.copy2(wav, c_wav)
                except Exception:
                    pass
                src_wav = wav
            else:
                src_wav = c_wav
                speech_dur = _wav_duration_sec(src_wav)

            pad = TAIL_PAD_SEC if idx == len(shots) - 1 else pause_between
            seg_a = 0.0 if idx == 0 else cursor
            with wave.open(str(src_wav), "rb") as in_w:
                out_w.writeframes(in_w.readframes(in_w.getnframes()))
            out_w.writeframes(_silence_bytes(pad))
            cursor += speech_dur + pad

            segments.append({
                "index": idx,
                "shot_id": shot.get("id") or f"s{idx:02d}",
                "a": round(seg_a, 3),
                "b": round(cursor, 3),
                "speech_end": round(cursor - pad, 3),
                "wav_path": str(c_wav if c_wav.is_file() else src_wav),
                "speech": speech,
            })

            ch = str(shot.get("chapter") or "").strip()
            if ch and ch not in seen_chapters:
                seen_chapters.add(ch)
                if chapters:
                    chapters[-1]["end_sec"] = round(seg_a, 2)
                chapters.append({
                    "label": ch,
                    "start_sec": round(seg_a, 2),
                    "end_sec": round(cursor, 2),
                    "timecode": fmt_tc(seg_a),
                })

        if chapters:
            chapters[-1]["end_sec"] = round(cursor, 2)

    total_dur = round(cursor, 2)
    chapters_preview = [f"{c['timecode']} {c['label']}（{round(c['end_sec'] - c['start_sec'], 1)}s）" for c in chapters]

    return {
        "voice_summary": (
            f"配音与毫秒轴就绪：{voice_label} · 共 {len(segments)} 段音轨 · 总时长 {total_dur} 秒"
            f"（缓存命中 {cache_hits} 段 / 新合成 {len(miss_indices)} 段 · 条间呼吸气口 {int(pause_between * 1000)}ms）"
        ),
        "duration_sec": total_dur,
        "voice_label": voice_label,
        "chapters_preview": chapters_preview,
        "master_wav": str(master_wav),
        "stamp": stamp,
        "work_dir": str(work_dir),
        "voice_key": voice_key,
        "tts_rate": tts_rate,
        "gap_ms": int(round(pause_between * 1000)),
        "tts_cache_hits": cache_hits,
        "tts_cache_misses": len(miss_indices),
        "segments": segments,
        "chapters": chapters,
    }
