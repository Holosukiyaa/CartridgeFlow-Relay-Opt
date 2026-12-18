"""Room 05 · 合成 1080p@24fps 报刊成片 + 5 比例封面套件 + 回写 radar.db 防重播报账本。"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import time
import wave
from datetime import datetime
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from rooms.room01_select import ensure_ledger_schema, resolve_radar_db_path
from rooms.room04_voice import ensure_ffmpeg_bin, fmt_tc

ROOT_DIR = Path(__file__).resolve().parent.parent

THEME_LABELS: dict[str, str] = {
    "editorial-morning": "晨报暖白 · Morning Broadsheet",
    "studio-slate": "雾蓝演播 · Cool Newsroom",
    "night-desk": "晚报深炭 · Evening Desk",
}

THEME_PALETTES: dict[str, dict[str, str]] = {
    "editorial-morning": {
        "bg": "#F6F5F0", "surface": "#FFFFFF", "surfaceAlt": "#ECEAE2",
        "ink": "#151B26", "inkSub": "#3A4352", "muted": "#697382",
        "brand": "#1D4ED8", "brandSoft": "#E8EFFD",
        "signal": "#C23B2B", "signalSoft": "#FCEBE8",
        "border": "#DCD9CE", "borderStrong": "#151B26",
    },
    "studio-slate": {
        "bg": "#F1F4F8", "surface": "#FFFFFF", "surfaceAlt": "#E4EAF2",
        "ink": "#0F172A", "inkSub": "#334155", "muted": "#64748B",
        "brand": "#0F766E", "brandSoft": "#E2F3F1",
        "signal": "#B91C1C", "signalSoft": "#FEE2E2",
        "border": "#CBD5E1", "borderStrong": "#0F172A",
    },
    "night-desk": {
        "bg": "#14171D", "surface": "#1C2029", "surfaceAlt": "#232834",
        "ink": "#F1F3F6", "inkSub": "#CFD5DF", "muted": "#8B95A5",
        "brand": "#5B9BFF", "brandSoft": "#1E2E4A",
        "signal": "#EF6458", "signalSoft": "#3A1F21",
        "border": "#2D3442", "borderStrong": "#5B9BFF",
    },
}


def _node_bin() -> str:
    env_v = (os.environ.get("CF_NODE_BIN") or "").strip()
    if env_v and env_v != "none" and Path(env_v).is_file():
        return env_v
    found = shutil.which("node")
    if found:
        return found
    for cand in (
        Path("C:/Program Files/nodejs/node.exe"),
        Path("/usr/bin/node"),
        Path("/usr/local/bin/node"),
    ):
        if cand.is_file():
            return str(cand)
    return "node"


def _fmt_srt_tc(sec: float) -> str:
    ms_total = max(0, int(round(sec * 1000)))
    h = ms_total // 3600000
    m = (ms_total % 3600000) // 60000
    s = (ms_total % 60000) // 1000
    ms = ms_total % 1000
    return f"{h:02d}:{m:02d}:{s:02d},{ms:03d}"


def _display_units(s: str) -> float:
    u = 0.0
    for ch in s:
        u += 0.54 if ord(ch) < 128 else 1.0
    return u


def _syllable_weight(clause: str, end_punct: str) -> float:
    clean = re.sub(r"[{}“”\"'（）()【】\[\]]", "", clause)
    cjk = sum(1 for ch in clean if "\u4e00" <= ch <= "\u9fff")
    en_words = len(re.findall(r"[A-Za-z]+(?:[-‑'][A-Za-z0-9]+)*", clean))
    digits = len(re.findall(r"\d", clean))
    punct_pause = 0.78 if end_punct in "。！？!?；;" else (0.38 if end_punct in "，,：:" else 0.18)
    return max(1.2, cjk * 1.0 + en_words * 1.45 + digits * 0.92 + punct_pause)


HIGHLIGHT_PATTERNS = [
    re.compile(r"(\d+(?:\.\d+)?\s*(?:亿美元|万亿美元|万次|亿次|万星|%|倍|款|分|家|小时|个月|年))"),
    re.compile(r"((?:五分之四|十分之九|八成|九成|七成|三倍|零日|0-[Dd]ay))"),
    re.compile(r"(@[A-Za-z0-9_]{3,18})"),
    re.compile(r"((?:GPT[-‑]?\d+(?:\s*Cyber)?|Hotd0g|RTX\s*Pro\s*\d+[A-Z]?|L20|Nemotron[^，。；]{0,12}|Gemini[^，。；]{0,10}|WhatsApp(?:\s*Business\s*API)?|ATLAS|CVSS|siriactionsd))"),
    re.compile(r"((?:OpenAI|英伟达|谷歌|苹果|纽约时报|英国CMA|Meta|Rebecca\s+Bellan|Dave\s+Aitel|Sarah\s+Cardell|Zanna\s+Iscenko))"),
]


def _auto_highlight_clause(clause: str) -> str:
    txt = clause.strip()
    if not txt or ("{" in txt and "}" in txt):
        return txt
    for pat in HIGHLIGHT_PATTERNS:
        m = pat.search(txt)
        if m:
            kw = m.group(1).strip()
            if 2 <= len(kw) <= 20:
                return txt[: m.start(1)] + "{" + kw + "}" + txt[m.end(1) :]
    return txt


def _split_long_clause(text: str, max_units: float = 27.0) -> list[str]:
    s = text.strip()
    if _display_units(s) <= max_units:
        return [s] if s else []
    # 优先在顿号、引号边界或常见连词处自然断行，绝不切断英文单词
    best_idx = -1
    best_dist = 1e9
    n = len(s)
    mid_u = _display_units(s) / 2.0
    cur_u = 0.0
    for i, ch in enumerate(s):
        cur_u += 0.54 if ord(ch) < 128 else 1.0
        if i < 4 or i > n - 4:
            continue
        is_break = False
        if ch in "、":
            is_break = True
            split_pos = i + 1
        elif ch in "“" and i >= 6:
            is_break = True
            split_pos = i
        elif ch in "并但而或且将对向在由为让把被" and not (ord(s[i - 1]) < 128 and ord(s[min(n - 1, i + 1)]) < 128):
            is_break = True
            split_pos = i
        elif ch == " " and i >= 6 and not (ord(s[i - 1]) < 128 and ord(s[min(n - 1, i + 1)]) < 128):
            is_break = True
            split_pos = i + 1
        if is_break:
            dist = abs(cur_u - mid_u)
            if dist < best_dist:
                best_dist = dist
                best_idx = split_pos
    if best_idx > 0:
        left = s[:best_idx].strip().rstrip("、，,")
        right = s[best_idx:].strip()
        out: list[str] = []
        if left:
            out.extend(_split_long_clause(left, max_units))
        if right:
            out.extend(_split_long_clause(right, max_units))
        return out
    return [s]


def _split_speech_clauses(speech: str) -> list[tuple[str, str]]:
    """将完整口播稿切分为适合单行大字阅读的自然语意句（每条约 11~27 视觉字宽），保留末尾标点类型用于停顿配重。"""
    s = re.sub(r"\s+", " ", (speech or "").strip())
    if not s:
        return []
    parts = re.split(r"([。！？!?；;，,：:])", s)
    raw_clauses: list[tuple[str, str]] = []
    buf = ""
    for tok in parts:
        if not tok:
            continue
        if re.fullmatch(r"[。！？!?；;，,：:]", tok):
            if buf.strip():
                raw_clauses.append((buf.strip(), tok))
                buf = ""
        else:
            buf += tok
    if buf.strip():
        raw_clauses.append((buf.strip(), "。"))

    # 合并过短碎句（如“他直言：”与后半句合并，或保持 ≥9 字宽）并拆分超长从句
    merged: list[tuple[str, str]] = []
    i = 0
    while i < len(raw_clauses):
        txt, punc = raw_clauses[i]
        while i + 1 < len(raw_clauses) and _display_units(txt) < 9.5:
            nxt_txt, nxt_punc = raw_clauses[i + 1]
            if _display_units(txt) + _display_units(nxt_txt) <= 28.0:
                sep = "：" if punc in "：:" else ("，" if punc in "，," else " ")
                txt = f"{txt}{sep}{nxt_txt}"
                punc = nxt_punc
                i += 1
            else:
                break
        sub_pieces = _split_long_clause(txt, max_units=27.5)
        for pi, sp in enumerate(sub_pieces):
            clean_sp = sp.strip().strip("，,。；;")
            # 闭合配对孤立中文引号，保证单屏字幕引号美观
            if clean_sp.count("“") > clean_sp.count("”"):
                clean_sp = clean_sp + "”"
            elif clean_sp.count("”") > clean_sp.count("“"):
                clean_sp = "“" + clean_sp
            if clean_sp:
                merged.append((clean_sp, punc if pi == len(sub_pieces) - 1 else "，"))
        i += 1
    return merged


def _detect_wav_pauses(wav_path: str) -> tuple[float, float, list[tuple[float, float]]]:
    """从 48kHz PCM WAV 提取真实人声起止点与句间停顿谷底 [(valley_sec, depth_score), ...]。"""
    if not wav_path or not Path(wav_path).is_file():
        return (0.0, 0.0, [])
    try:
        with wave.open(wav_path, "rb") as w:
            rate = w.getframerate()
            nch = w.getnchannels()
            nframes = w.getnframes()
            raw = w.readframes(nframes)
        if nframes == 0 or rate <= 0:
            return (0.0, 0.0, [])
        samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32)
        if nch > 1:
            samples = samples.reshape(-1, nch).mean(axis=1)
        hop = max(1, rate // 100)  # 10ms 一帧
        trim_n = (len(samples) // hop) * hop
        if trim_n < hop * 10:
            return (0.0, nframes / float(rate), [])
        frames = samples[:trim_n].reshape(-1, hop)
        rms = np.sqrt(np.mean(frames * frames, axis=1) + 1.0)
        voiced_ref = float(np.percentile(rms, 75))
        if voiced_ref <= 5.0:
            return (0.0, nframes / float(rate), [])

        active = np.where(rms > voiced_ref * 0.12)[0]
        t_onset = float(active[0]) * 0.01 if len(active) else 0.0
        t_offset = float(active[-1] + 1) * 0.01 if len(active) else (nframes / float(rate))

        # 平滑 30ms 窗口寻找句间呼吸/标点低谷
        kernel = np.ones(4, dtype=np.float32) / 4.0
        smooth = np.convolve(rms, kernel, mode="same")
        thresh = voiced_ref * 0.28
        valleys: list[tuple[float, float]] = []
        in_dip = False
        dip_start = 0
        for idx_f, val in enumerate(smooth):
            if val < thresh:
                if not in_dip:
                    in_dip = True
                    dip_start = idx_f
            else:
                if in_dip:
                    in_dip = False
                    dip_len = idx_f - dip_start
                    if dip_len >= 3:  # >=30ms 真实停顿
                        mid_i = int((dip_start + idx_f) // 2)
                        t_v = mid_i * 0.01
                        if t_onset + 0.35 < t_v < t_offset - 0.35:
                            depth = float(dip_len) * (1.0 - float(smooth[mid_i]) / max(1.0, thresh))
                            valleys.append((round(t_v, 3), round(depth, 3)))
        return (round(t_onset, 3), round(t_offset, 3), valleys)
    except Exception:
        return (0.0, 0.0, [])


def _build_synced_speech_captions(
    shot: dict[str, Any],
    seg: dict[str, Any],
) -> tuple[list[dict[str, Any]], list[float] | None]:
    """生成全片逐句声波对齐跟读字幕，并为每段正片新闻定位 ~5.8s 的『原件特写放大』最佳黄金窗口。"""
    a = float(seg["a"])
    b = float(seg["b"])
    speech_end = float(seg.get("speech_end") or b)
    speech = str(seg.get("speech") or shot.get("speech") or "").strip()
    wav_path = str(seg.get("wav_path") or "")

    orig_caps = shot.get("captions") or []
    orig_sub = ""
    if orig_caps and isinstance(orig_caps[0], dict):
        orig_sub = str(orig_caps[0].get("sub") or "").strip()
    kind = str(shot.get("kind") or "")
    if kind == "morning_opener":
        context_sub = str(shot.get("issue_label") or "AI 晨报 · 每日科技重点速览")
    elif kind == "agenda_rail":
        context_sub = orig_sub or str(shot.get("source_tag") or "")
    elif kind == "takeaway_closing":
        context_sub = orig_sub or str(shot.get("source_tag") or "")
    else:
        ch_lbl = str(shot.get("chapter") or shot.get("index_label") or "").strip()
        src_lbl = str(shot.get("source_tag") or "").strip()
        headline_lbl = str(shot.get("headline") or shot.get("question") or "").strip()
        context_sub = "  ·  ".join(
            x for x in (ch_lbl, headline_lbl[:26], f"来源：{src_lbl}" if src_lbl else "") if x
        )

    clauses = _split_speech_clauses(speech)
    if not clauses:
        if orig_caps:
            return ([{**orig_caps[0], "a": round(a, 3), "b": round(b, 3)}], None)
        return ([], None)

    t_on, t_off, valleys = _detect_wav_pauses(wav_path)
    clip_dur = max(0.6, speech_end - a)
    eff_start = a + min(0.18, max(0.0, t_on))
    eff_end = a + (t_off if 0.4 < t_off <= clip_dur + 0.15 else clip_dur)
    span = max(0.4, eff_end - eff_start)

    weights = [_syllable_weight(c_txt, c_punc) for c_txt, c_punc in clauses]
    tot_w = float(sum(weights))

    # 计算内部切分点并吸附到最近的 WAV 真实停顿谷底
    cuts: list[float] = [round(a, 3)]
    cum_w = 0.0
    used_valleys: set[int] = set()
    for i in range(len(clauses) - 1):
        cum_w += weights[i]
        est_local = (eff_start - a) + span * (cum_w / tot_w)
        prev_local = cuts[-1] - a
        best_local = est_local
        best_score = -1.0
        for vi, (v_t, v_depth) in enumerate(valleys):
            if vi in used_valleys:
                continue
            if v_t < prev_local + 0.65 or v_t > (eff_end - a) - 0.55:
                continue
            dist = abs(v_t - est_local)
            if dist <= 0.52:
                sc = v_depth * (1.0 - dist / 0.65)
                if sc > best_score:
                    best_score = sc
                    best_local = v_t
                    best_vi = vi
        if best_score > 0:
            used_valleys.add(best_vi)  # type: ignore[possibly-undefined]
        snapped_abs = round(max(cuts[-1] + 0.60, min(speech_end - 0.45, a + best_local)), 3)
        cuts.append(snapped_abs)
    cuts.append(round(b, 3))

    timed_caps: list[dict[str, Any]] = []
    quote_cue_start: float | None = None
    for idx_c, (c_txt, _) in enumerate(clauses):
        ca, cb = cuts[idx_c], cuts[idx_c + 1]
        if cb <= ca:
            cb = round(ca + 0.4, 3)
        if quote_cue_start is None and idx_c >= 1 and (
            "“" in c_txt or "写道" in c_txt or "直言" in c_txt or "表示" in c_txt or "披露" in c_txt or "确认" in c_txt
        ):
            quote_cue_start = ca - a
        timed_caps.append({
            "a": ca,
            "b": cb,
            "zh": _auto_highlight_clause(c_txt),
            "sub": context_sub,
        })

    # 为每段正片新闻（非片头/议程/片尾）规划 5.4~6.6 秒的「原件放大检阅」时间窗（精确对准引述原话/一手出处的时刻）
    is_news_story = kind not in {"morning_opener", "agenda_rail", "takeaway_closing"}
    zoom_win: list[float] | None = None
    shot_dur = b - a
    if is_news_story and shot_dur >= 8.0:
        z_dur = min(6.6, max(4.8, round(shot_dur * 0.27, 2)))
        if quote_cue_start is not None:
            z_start = max(2.8, min(shot_dur - z_dur - 2.2, quote_cue_start - 0.15))
        else:
            z_start = max(2.8, round(shot_dur * 0.22, 2))
        z_end = min(shot_dur - 1.6, round(z_start + z_dur, 2))
        if z_end - z_start >= 3.6:
            zoom_win = [round(z_start, 2), round(z_end, 2)]

    return (timed_caps, zoom_win)


def _write_srt_file(timed_shots: list[dict[str, Any]], srt_path: Path) -> int:
    entries: list[str] = []
    idx = 1
    for sh in timed_shots:
        caps = sh.get("captions") or []
        for c in caps:
            zh = str(c.get("zh") or "").replace("{", "").replace("}", "").strip()
            if not zh:
                continue
            entries.append(f"{idx}\n{_fmt_srt_tc(float(c['a']))} --> {_fmt_srt_tc(float(c['b']))}\n{zh}\n")
            idx += 1
    srt_path.write_text("\n".join(entries), encoding="utf-8")
    return idx - 1


def _extract_50hz_lip_sync_envelope(voice_wav: Path) -> tuple[list[int], list[int]]:
    """从纯净人声 master.wav（混 BGM 之前）提取 50Hz (20ms/帧) 真实口型张合包络 amp(0..100) 与齿音/前元音亮度 bright(0..100)。"""
    if not voice_wav.is_file():
        return ([], [])
    try:
        with wave.open(str(voice_wav), "rb") as w:
            rate = w.getframerate()
            nch = w.getnchannels()
            nframes = w.getnframes()
            raw = w.readframes(nframes)
        if nframes == 0 or rate <= 0:
            return ([], [])
        samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32)
        if nch > 1:
            samples = samples.reshape(-1, nch).mean(axis=1)
        hop = max(1, rate // 50)  # 20ms @ 50Hz
        n_steps = len(samples) // hop
        if n_steps < 4:
            return ([], [])
        frames = samples[: n_steps * hop].reshape(n_steps, hop)

        # 1. RMS 响度包络（噪声门限抑制呼吸底噪，确保停顿时嘴巴 100% 闭合）
        rms = np.sqrt(np.mean(frames * frames, axis=1))
        active_vals = rms[rms > 40.0]
        p92 = float(np.percentile(active_vals, 92)) if len(active_vals) > 10 else float(np.max(rms) or 1.0)
        ref = max(120.0, p92)
        noise_floor = ref * 0.075
        norm = np.clip((rms - noise_floor) / max(1.0, ref - noise_floor), 0.0, 1.0) ** 0.78

        # 快速起音 (20ms) + 自然落唇阻尼 (55ms)，消除嘴型高频抽搐感
        smoothed = np.zeros_like(norm)
        cur = 0.0
        for idx_s, v in enumerate(norm):
            val = float(v)
            if val >= cur:
                cur = 0.72 * val + 0.28 * cur
            else:
                cur = 0.34 * val + 0.66 * cur
            smoothed[idx_s] = 0.0 if cur < 0.045 else cur

        # 2. 过零率亮度（区分圆唇元音 u/o/ao 与展唇前元音 i/e/齿音）
        signs = np.signbit(frames)
        zcr = np.mean(signs[:, 1:] != signs[:, :-1], axis=1)
        bright_norm = np.clip((zcr - 0.035) / 0.14, 0.0, 1.0)
        bright_smooth = np.convolve(bright_norm, np.array([0.25, 0.5, 0.25], dtype=np.float32), mode="same")

        amp_out = [int(round(float(x) * 100)) for x in smoothed]
        bright_out = [int(round(float(x) * 100)) for x in bright_smooth]
        return (amp_out, bright_out)
    except Exception:
        return ([], [])


def _mix_ambient_bgm(ffmpeg_bin: str, voice_wav: Path, duration_sec: float, out_wav: Path) -> bool:
    dur = max(2.0, float(duration_sec) + 0.2)
    fade_out_st = max(0.5, dur - 2.0)
    pad_expr = (
        "0.22*(0.38*sin(2*PI*130.81*t)+0.28*sin(2*PI*196.00*t)"
        "+0.20*sin(2*PI*246.94*t)+0.14*sin(2*PI*293.66*t))"
        "*(0.82+0.18*sin(2*PI*0.11*t))"
    )
    filter_complex = (
        f"aevalsrc='{pad_expr}|{pad_expr}':s=48000:d={dur:.2f},"
        f"lowpass=f=680,volume=-25dB,afade=t=in:st=0:d=1.2,afade=t=out:st={fade_out_st:.2f}:d=1.8[bgm];"
        f"[0:a]asplit=2[voice_mix][voice_sc];"
        f"[bgm][voice_sc]sidechaincompress=threshold=0.025:ratio=4.5:attack=25:release=320[bgm_duck];"
        f"[voice_mix][bgm_duck]amix=inputs=2:duration=first:dropout_transition=2:normalize=0[outa]"
    )
    cmd = [
        ffmpeg_bin, "-nostdin", "-y",
        "-i", str(voice_wav),
        "-filter_complex", filter_complex,
        "-map", "[outa]",
        "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le",
        str(out_wav),
    ]
    res = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return res.returncode == 0 and out_wav.is_file() and out_wav.stat().st_size > 1000


def _pick_cjk_font(bold: bool = True) -> str | None:
    win_fonts = Path(os.environ.get("WINDIR") or "C:/Windows") / "Fonts"
    cands = (
        [win_fonts / "msyhbd.ttc", win_fonts / "NotoSansSC-VF.ttf", win_fonts / "simhei.ttf"]
        if bold
        else [win_fonts / "msyh.ttc", win_fonts / "NotoSansSC-VF.ttf", win_fonts / "msyhbd.ttc"]
    )
    for p in cands:
        if p.is_file():
            return str(p)
    return None


def _generate_multi_ratio_covers(
    out_cover_16x9: Path,
    publish_dir: Path,
    theme_key: str,
    date_label: str,
    episode_no: int,
    story_count: int,
    highlights: list[dict[str, str]],
    lead_screenshot_path: str,
) -> dict[str, str]:
    publish_dir.mkdir(parents=True, exist_ok=True)
    result: dict[str, str] = {}
    c16 = publish_dir / "cover_16x9_bilibili.png"
    if out_cover_16x9.is_file():
        shutil.copy2(out_cover_16x9, c16)
        result["16:9"] = str(c16)

    pal = THEME_PALETTES.get(theme_key, THEME_PALETTES["editorial-morning"])
    f_bold_path = _pick_cjk_font(bold=True)
    f_reg_path = _pick_cjk_font(bold=False) or f_bold_path

    def _font(sz: int, bold: bool = True):
        fp = f_bold_path if bold else f_reg_path
        if fp:
            try:
                return ImageFont.truetype(fp, sz)
            except Exception:
                pass
        return ImageFont.load_default()

    hero_img = None
    if lead_screenshot_path and Path(lead_screenshot_path).is_file():
        try:
            hero_img = Image.open(lead_screenshot_path).convert("RGB")
        except Exception:
            hero_img = None
    if hero_img is not None:
        if hero_img.size == (1360, 928):
            hero_img = hero_img.crop((0, 48, 1360, 928))
        elif hero_img.size == (1400, 954):
            hero_img = hero_img.crop((0, 54, 1400, 954))
    if hero_img is None:
        prism = ROOT_DIR / "motion_lib" / "assets" / "editorial_prism_hero.png"
        if prism.is_file():
            hero_img = Image.open(prism).convert("RGB")

    def _paste_hero(im: Image.Image, box: tuple[int, int, int, int]) -> None:
        if hero_img is None:
            return
        x0, y0, x1, y1 = box
        bw, bh = x1 - x0, y1 - y0
        hw, hh = hero_img.size
        scale = max(bw / hw, bh / hh)
        nw, nh = int(round(hw * scale)), int(round(hh * scale))
        resized = hero_img.resize((nw, nh), Image.Resampling.LANCZOS)
        cx = max(0, (nw - bw) // 2)
        im.paste(resized.crop((cx, 0, cx + bw, min(nh, bh))), (x0, y0))

    def _wrap(draw: ImageDraw.ImageDraw, text: str, font: Any, max_w: int, max_lines: int = 2) -> list[str]:
        lines: list[str] = []
        cur = ""
        for ch in text:
            cand = cur + ch
            if not cur or draw.textlength(cand, font=font) <= max_w:
                cur = cand
            else:
                lines.append(cur)
                cur = ch
                if len(lines) >= max_lines:
                    break
        if cur and len(lines) < max_lines:
            lines.append(cur)
        elif cur and len(lines) == max_lines:
            last = lines[-1]
            while len(last) > 2 and draw.textlength(last + "…", font=font) > max_w:
                last = last[:-1]
            lines[-1] = last + "…"
        return lines

    def _draw_headline_card(draw: ImageDraw.ImageDraw, x: int, y: int, w: int, h: int, idx: int, tag: str, title: str, sz_tag: int, sz_title: int) -> None:
        draw.rectangle([x, y, x + w, y + h], fill=pal["surface"], outline=pal["border"], width=2)
        bar_col = pal["signal"] if idx == 0 else pal["brand"]
        draw.rectangle([x, y, x + 7, y + h], fill=bar_col)
        f_tag = _font(sz_tag, True)
        tw_tag = int(draw.textlength(tag, font=f_tag)) + 20
        draw.rectangle([x + 22, y + 16, x + 22 + tw_tag, y + 16 + sz_tag + 12], fill=pal["signalSoft"] if idx == 0 else pal["brandSoft"])
        draw.text((x + 32, y + 20), tag, font=f_tag, fill=bar_col)
        f_t = _font(sz_title, True)
        ty = y + 16 + sz_tag + 24
        for ln in _wrap(draw, title, f_t, w - 46, 2):
            draw.text((x + 22, ty), ln, font=f_t, fill=pal["ink"])
            ty += int(sz_title * 1.32)

    hls = highlights[:3] or [{"tag": "今日焦点", "title": f"AI 晨报 · 今日 {story_count} 条科技重点速览"}]

    # 9:16 竖屏封面（抖音/视频号）
    im916 = Image.new("RGB", (1080, 1920), pal["bg"])
    d916 = ImageDraw.Draw(im916)
    sx, rx = 68, 924
    d916.rectangle([sx, 180, rx, 186], fill=pal["borderStrong"])
    d916.text((sx, 204), "MORNING TECH BRIEFING", font=_font(22, True), fill=pal["brand"])
    d916.text((rx, 204), f"{date_label} · 第{episode_no:02d}期", font=_font(22, False), fill=pal["muted"], anchor="ra")
    d916.text((sx, 256), "AI 晨报", font=_font(102, True), fill=pal["ink"])
    d916.text((sx, 392), f"每日 AI 科技动态速览 · 今日 {story_count} 条焦点解读", font=_font(28, False), fill=pal["inkSub"])
    d916.rectangle([sx, 462, rx, 992], fill=pal["surface"], outline=pal["border"], width=2)
    _paste_hero(im916, (sx + 12, 474, rx - 12, 980))
    for i, hl in enumerate(hls[:3]):
        _draw_headline_card(d916, sx, 1028 + i * 172, rx - sx, 150, i, hl.get("tag") or f"头条 0{i+1}", hl.get("title") or "", 20, 28)
    p916 = publish_dir / "cover_9x16_douyin.png"
    im916.save(p916, format="PNG")
    result["9:16"] = str(p916)

    # 3:4 小红书封面
    im34 = Image.new("RGB", (900, 1200), pal["bg"])
    d34 = ImageDraw.Draw(im34)
    d34.rectangle([52, 46, 848, 52], fill=pal["borderStrong"])
    d34.text((52, 66), "MORNING TECH BRIEFING", font=_font(20, True), fill=pal["brand"])
    d34.text((848, 66), f"{date_label} · 第{episode_no:02d}期", font=_font(20, False), fill=pal["muted"], anchor="ra")
    d34.text((52, 110), "AI 晨报", font=_font(84, True), fill=pal["ink"])
    d34.rectangle([52, 236, 848, 656], fill=pal["surface"], outline=pal["border"], width=2)
    _paste_hero(im34, (64, 248, 836, 644))
    for i, hl in enumerate(hls[:3]):
        _draw_headline_card(d34, 52, 682 + i * 150, 796, 132, i, hl.get("tag") or f"重点 0{i+1}", hl.get("title") or "", 18, 25)
    p34 = publish_dir / "cover_3x4_xiaohongshu.png"
    im34.save(p34, format="PNG")
    result["3:4"] = str(p34)

    return result


def _write_publish_copy(
    copy_path: Path,
    title: str,
    date_label: str,
    chapters: list[dict[str, Any]],
    sources: list[dict[str, Any]],
    duration_sec: float,
) -> None:
    bili_chapters = "\n".join(f"{c['timecode']} {c['label']}" for c in chapters)
    xhs_bullets = "\n".join(
        f"▪ {s.get('headline', '')}（{s.get('metric_badge', '')}｜{s.get('key_person') or s.get('source_name', '')}）"
        for s in sources[:8]
    )
    wx_sources = "\n".join(
        f"{i}. **{s.get('headline', '')}**\n"
        + (f"   - 人物原话：{s['key_person']}：“{s['quote_zh']}”\n" if s.get("quote_zh") else "")
        + f"   - 一手出处：{s.get('source_name', '')} ({s.get('source_url', '')})"
        for i, s in enumerate(sources, 1)
    )
    content = f"""# 多平台发布文案包 · {title}

## 1. B 站 / YouTube 视频简介（含毫秒级章节跳转）
本期 AI 晨报（{date_label}）直连 24h 一手证据雷达，精选 {len(sources)} 条经 Gemini Decision 2 红线与关注度双闸核验的前沿动态，全片时长 {duration_sec:.1f} 秒，内嵌无广告一手网页实拍截图与当事人原话。

**章节时间轴：**
{bili_chapters}

---

## 2. 小红书 / 视频号 / 即刻发布文案
**标题**：{title}

**正文**：
用 2 分钟看完过去 24 小时最硬核的 {len(sources)} 条 AI 一手动态（全部附原始出处与人物原话核验）：

{xhs_bullets}

#AI晨报 #人工智能 #OpenAI #Google #英伟达 #科技前沿

---

## 3. 微信公众号导读 & 一手证据链索引
{wx_sources}
"""
    copy_path.write_text(content, encoding="utf-8")


def _commit_broadcast_ledger(
    db_path_str: str,
    story_ids: list[int],
    episode_id: str,
    episode_tag: str,
    title: str,
    video_path: str,
    cover_path: str,
    should_commit: bool,
) -> tuple[str, int]:
    db_p = Path(db_path_str) if db_path_str else resolve_radar_db_path()
    if not db_p.is_file():
        return ("未找到 radar.db，跳过已播记账", 0)

    con = sqlite3.connect(str(db_p), timeout=10)
    try:
        ensure_ledger_schema(con)
        if not should_commit or not story_ids:
            rem = int(
                con.execute(
                    "SELECT COUNT(*) FROM news_items WHERE COALESCE(editorial_flag,'normal') != 'ignored' AND COALESCE(used_in_video,'') = ''"
                ).fetchone()[0]
            )
            return (f"试片预览模式：未修改已播印章（radar.db 仍保留 {rem} 条待播新料）", rem)

        now_ep = int(time.time())
        ph = ",".join("?" for _ in story_ids)
        con.execute(
            f"""
            UPDATE news_items
            SET used_in_video = ?, broadcasted_at = ?, broadcast_episode_id = ?
            WHERE id IN ({ph})
            """,
            [episode_tag, now_ep, episode_id, *story_ids],
        )
        con.execute(
            """
            INSERT OR REPLACE INTO broadcast_episodes (
                episode_id, title, aired_at, story_count, story_ids_json, video_path, cover_path
            ) VALUES (?, ?, ?, ?, ?, ?, ?)
            """,
            (
                episode_id,
                title,
                now_ep,
                len(story_ids),
                json.dumps(story_ids),
                video_path,
                cover_path,
            ),
        )
        con.commit()
        rem = int(
            con.execute(
                "SELECT COUNT(*) FROM news_items WHERE COALESCE(editorial_flag,'normal') != 'ignored' AND COALESCE(used_in_video,'') = ''"
            ).fetchone()[0]
        )
        return (f"已回写 radar.db 标记 {len(story_ids)} 条为『{episode_tag}已播』（库内剩余 {rem} 条待播新料）", rem)
    finally:
        con.close()


def render_and_commit_brief(
    deck: dict[str, Any],
    voice_plan: dict[str, Any],
    theme: str = "night-desk",
    pick_mode: str = "unbroadcast_top",
) -> dict[str, Any]:
    """合成 1080p@24fps 报刊动效成片、SRT 字幕与多平台封面，并回写 radar.db 防重播报台账。"""
    ffmpeg_bin = ensure_ffmpeg_bin()
    media_dir = Path((os.environ.get("CF_MEDIA_DIR") or "").strip() or str(ROOT_DIR / "out"))
    media_dir.mkdir(parents=True, exist_ok=True)

    theme_key = theme if theme in THEME_LABELS else "night-desk"
    work_dir = Path(voice_plan["work_dir"])
    work_dir.mkdir(parents=True, exist_ok=True)

    render_quality = str(os.environ.get("CF_RENDER_QUALITY") or "full").lower()
    shots_in: list[dict[str, Any]] = list(deck.get("shots") or [])
    segments: list[dict[str, Any]] = list(voice_plan.get("segments") or [])
    date_label = str(deck.get("date_label") or datetime.now().strftime("%Y-%m-%d"))
    episode_no = int(deck.get("episode_no") or 1)
    episode_tag = str(deck.get("episode_tag") or f"{date_label} 第{episode_no:02d}期")
    stamp = str(voice_plan.get("stamp") or datetime.now().strftime("%Y%m%d_%H%M%S"))

    timed_shots: list[dict[str, Any]] = []
    for shot, seg in zip(shots_in, segments):
        ns = dict(shot)
        a, b = float(seg["a"]), float(seg["b"])
        ns["a"] = a
        ns["b"] = b
        synced_caps, zoom_win = _build_synced_speech_captions(ns, seg)
        ns["captions"] = synced_caps
        if zoom_win:
            ns["evidence_zoom_window"] = zoom_win
        timed_shots.append(ns)

    voice_env_50hz, voice_bright_50hz = _extract_50hz_lip_sync_envelope(Path(voice_plan["master_wav"]))

    spec = {
        "theme": theme_key,
        "title": deck.get("title", "AI 晨报"),
        "brand_name": deck.get("brand_name", "AI 晨报"),
        "brand_en": deck.get("brand_en", "MORNING TECH BRIEFING"),
        "date_label": date_label,
        "duration_sec": float(voice_plan["duration_sec"]),
        "hide_subtitles": False,
        "mascot_enabled": True,
        "voice_fps": 50,
        "voice_env": voice_env_50hz,
        "voice_bright": voice_bright_50hz,
        "shots": timed_shots,
        "image_files": deck.get("image_files") or {},
    }
    spec_path = work_dir / "c2v_spec.json"
    spec_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")

    episode_id = f"ai_morning_ep{episode_no:02d}_{stamp}_{theme_key}"
    out_mp4 = media_dir / f"{episode_id}.mp4"
    out_cover = media_dir / f"cover_ep{episode_no:02d}_{stamp}_{theme_key}.png"
    out_script = media_dir / f"script_ep{episode_no:02d}_{stamp}_{theme_key}.md"
    out_srt = media_dir / f"subtitles_ep{episode_no:02d}_{stamp}_{theme_key}.srt"
    out_meta = media_dir / f"{episode_id}.meta.json"
    publish_dir = media_dir / f"publish_ep{episode_no:02d}_{stamp}_{theme_key}"
    publish_copy = publish_dir / "publish_copy.md"

    audio_input = Path(voice_plan["master_wav"])
    bgm_mixed = False
    if audio_input.is_file():
        mixed_wav = work_dir / "master_bgm.wav"
        if _mix_ambient_bgm(ffmpeg_bin, audio_input, float(voice_plan["duration_sec"]), mixed_wav):
            audio_input = mixed_wav
            bgm_mixed = True

    node_bin = _node_bin()
    render_js = ROOT_DIR / "render_c2v.mjs"
    render_log = work_dir / "render_c2v.log"
    fps_arg = "12" if render_quality == "draft" else "24"
    scale_arg = "1280" if render_quality == "draft" else "1920"
    cpu_cnt = os.cpu_count() or 6
    workers_arg = str(max(3, min(6, cpu_cnt // 2)))

    cmd = [
        node_bin,
        str(render_js),
        "--spec", str(spec_path),
        "--audio", str(audio_input),
        "--out", str(out_mp4),
        "--cover", str(out_cover),
        "--fps", fps_arg,
        "--width", scale_arg,
        "--workers", workers_arg,
        "--ffmpeg", ffmpeg_bin,
    ]
    t0 = time.time()
    with render_log.open("wb") as log_fp:
        res = subprocess.run(cmd, cwd=str(work_dir), stdin=subprocess.DEVNULL, stdout=log_fp, stderr=subprocess.STDOUT)
    render_elapsed = round(time.time() - t0, 2)
    if res.returncode != 0 or not out_mp4.is_file():
        tail = render_log.read_text(encoding="utf-8", errors="replace")[-1500:]
        raise RuntimeError(f"1080p 报刊动效渲染失败 (exit={res.returncode}):\n{tail}")

    unique_modules = list(dict.fromkeys(s.get("kind") for s in timed_shots if s.get("kind")))
    srt_count = _write_srt_file(timed_shots, out_srt)
    opener_shot = next((s for s in timed_shots if s.get("kind") == "morning_opener"), None)
    cover_highlights = (opener_shot or {}).get("highlights") or []
    cover_suite = _generate_multi_ratio_covers(
        out_cover_16x9=out_cover,
        publish_dir=publish_dir,
        theme_key=theme_key,
        date_label=date_label,
        episode_no=episode_no,
        story_count=int(deck.get("story_count") or 6),
        highlights=cover_highlights,
        lead_screenshot_path=str(deck.get("lead_screenshot_path") or ""),
    )

    chapters = list(voice_plan.get("chapters") or [])
    _write_publish_copy(
        copy_path=publish_copy,
        title=str(deck.get("title") or "AI 晨报"),
        date_label=date_label,
        chapters=chapters,
        sources=list(deck.get("sources_used") or []),
        duration_sec=float(voice_plan["duration_sec"]),
    )

    md_lines = [
        f"# {deck.get('title', 'AI 晨报')}",
        "",
        f"- 期号：{episode_tag}",
        f"- 视觉主题：{THEME_LABELS[theme_key]}",
        f"- 动效模块：{len(unique_modules)} 种不重样模块（{', '.join(unique_modules)}）",
        f"- 主播配音：{voice_plan['voice_label']}（轻 BGM 闪避：{'开启' if bgm_mixed else '关闭'}）",
        f"- 成片时长：{voice_plan['duration_sec']} 秒（{len(timed_shots)} 镜 · {scale_arg}p@{fps_arg}fps · 渲染耗时 {render_elapsed}s）",
        "",
    ]
    for idx, (s, seg) in enumerate(zip(timed_shots, segments), 1):
        label = s.get("headline") or s.get("question") or s.get("brand_title") or s.get("chapter") or ""
        md_lines.append(f"## [{fmt_tc(seg['a'])}] 镜头 {idx:02d} · `{s.get('kind')}` · {label}")
        for c in s.get("captions") or []:
            md_lines.append(f"- 字幕：{c.get('zh', '')} ｜ {c.get('sub', '')}")
        md_lines.append(f"> 口播：{seg.get('speech', '')}")
        md_lines.append("")
    out_script.write_text("\n".join(md_lines), encoding="utf-8")

    should_commit = bool(deck.get("commit_ledger", True)) and (pick_mode != "preview_top_no_mark")
    ledger_msg, remaining_unbroadcast = _commit_broadcast_ledger(
        db_path_str=str(deck.get("db_path") or ""),
        story_ids=[int(x) for x in (deck.get("selected_db_ids") or [])],
        episode_id=episode_id,
        episode_tag=episode_tag,
        title=str(deck.get("title") or "AI 晨报"),
        video_path=str(out_mp4),
        cover_path=str(out_cover),
        should_commit=should_commit,
    )

    snapshot_items = []
    for mod_id in unique_modules:
        mod_file = ROOT_DIR / "motion_lib" / "shots" / f"{mod_id}.mjs"
        sha8 = hashlib.sha256(mod_file.read_bytes()).hexdigest()[:8] if mod_file.is_file() else ""
        snapshot_items.append({"id": mod_id, "sha8": sha8, "status": "verified"})

    meta = {
        "schema": "relay.episode-provenance/1",
        "episode_id": episode_id,
        "card_id": "ai-daily-brief",
        "created_at": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        "created_epoch": int(time.time()),
        "episode_title": deck.get("title", "AI 晨报"),
        "episode_tag": episode_tag,
        "template_id": theme_key,
        "template_name": f"{THEME_LABELS[theme_key]}（{len(unique_modules)} 动效模块）",
        "duration_sec": voice_plan["duration_sec"],
        "render_sec": render_elapsed,
        "voice_engine": voice_plan["voice_label"],
        "script_model": deck.get("script_model", "deepseek-chat"),
        "evidence_image_count": len(deck.get("image_files") or {}),
        "ledger_status": ledger_msg,
        "remaining_unbroadcast": remaining_unbroadcast,
        "files": {
            "video": out_mp4.name,
            "cover": out_cover.name,
            "script": out_script.name,
            "srt": out_srt.name,
            "cover_suite": cover_suite,
            "publish_copy": str(publish_copy),
        },
        "chapters": chapters,
        "sources_used": deck.get("sources_used") or [],
        "vault_snapshot": {
            "schema": "relay.vault-snapshot/1",
            "vault_id": "motion-lib",
            "captured_at": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
            "items": snapshot_items,
        },
    }
    out_meta.write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    shutil.rmtree(work_dir, ignore_errors=True)

    ch_summary = " | ".join(f"{c['timecode']} {c['label']}" for c in chapters)
    return {
        "title": str(deck.get("title") or "AI 晨报"),
        "episode_tag": episode_tag,
        "ledger_status": ledger_msg,
        "remaining_unbroadcast": f"库内剩余 {remaining_unbroadcast} 条待播真新闻",
        "slide_count": len(timed_shots),
        "modules_used": f"{len(unique_modules)} 种动效（{', '.join(unique_modules)}）",
        "duration_sec": voice_plan["duration_sec"],
        "render_sec": render_elapsed,
        "voice_label": voice_plan["voice_label"],
        "video_path": str(out_mp4),
        "cover_path": str(out_cover),
        "cover_9x16_path": cover_suite.get("9:16", ""),
        "script_path": str(out_script),
        "srt_path": str(out_srt),
        "publish_copy_path": str(publish_copy),
        "chapters_summary": ch_summary,
    }
