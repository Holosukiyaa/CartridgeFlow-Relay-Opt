"""Room 06 · 原子写入新闻素材证据库（radar.db），输出含实拍网页缩略图+发源地+名人原话的证据档案卡 PNG 与完整新闻素材稿 MD。"""

from __future__ import annotations

import datetime as dt
import os
import time
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

from rooms.room02_redline import canonicalize_url, open_radar_db

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"

FONT_REG_CANDS = [
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\arial.ttf",
]
FONT_BOLD_CANDS = [
    r"C:\Windows\Fonts\msyhbd.ttc",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simhei.ttf",
]


def _load_font(size: int, bold: bool = False) -> Any:
    for p in (FONT_BOLD_CANDS if bold else FONT_REG_CANDS):
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _wrap_text(draw: ImageDraw.ImageDraw, text: str, font: Any, max_width: int, max_lines: int = 4) -> list[str]:
    lines: list[str] = []
    cur = ""
    raw = str(text or "").replace("\r", "").replace("\n", " ").strip()
    consumed = 0
    for idx, ch in enumerate(raw):
        if not cur and ch in "。，、；：！？）》」】.,;:!?" and lines:
            lines[-1] += ch
            consumed = idx + 1
            continue
        test = cur + ch
        bbox = draw.textbbox((0, 0), test, font=font)
        if bbox[2] - bbox[0] <= max_width or not cur:
            cur = test
            consumed = idx + 1
        else:
            lines.append(cur.strip())
            if len(lines) >= max_lines:
                cur = ""
                break
            cur = ch
            consumed = idx + 1
    if cur.strip() and len(lines) < max_lines:
        lines.append(cur.strip())
    if lines and consumed < len(raw):
        last = lines[-1]
        while last and draw.textbbox((0, 0), last + "…", font=font)[2] > max_width:
            last = last[:-1]
        lines[-1] = last.rstrip() + "…"
    return lines


def _render_evidence_dossier_card(
    out_png: Path,
    item: dict[str, Any],
    distilled: dict[str, Any],
    total_archived: int,
    llm_engine: str,
) -> None:
    """生成 1360×920 横版双栏新闻证据档案卡（左栏：标题+发源地+名人原话+三点事实；右栏：内嵌真实网页实拍证据框）。"""
    W, H = 1360, 920
    bg = (248, 247, 244)
    card_bg = (255, 255, 255)
    ink = (32, 33, 42)
    ink2 = (74, 77, 92)
    muted = (118, 120, 134)
    border = (228, 228, 235)
    accent = (87, 82, 206)
    accent_soft = (238, 237, 252)
    green = (38, 115, 82)
    green_soft = (234, 246, 240)
    amber = (146, 94, 20)
    amber_soft = (253, 246, 231)

    img = Image.new("RGB", (W, H), bg)
    draw = ImageDraw.Draw(img)

    pad = 28
    draw.rounded_rectangle([pad, pad, W - pad, H - pad], radius=20, fill=card_bg, outline=border, width=2)
    draw.rounded_rectangle([pad + 2, pad + 2, W - pad - 2, pad + 9], radius=4, fill=accent)

    f_kicker = _load_font(18, bold=True)
    f_badge = _load_font(20, bold=True)
    f_title = _load_font(34, bold=True)
    f_sec = _load_font(17, bold=True)
    f_body = _load_font(21, bold=False)
    f_quote_zh = _load_font(21, bold=True)
    f_quote_en = _load_font(16, bold=False)
    f_foot = _load_font(16, bold=False)

    # 双栏坐标：左栏文字证据链 (730px)，右栏实拍网页截图框 (510px)
    lx0, lx1 = pad + 34, 788
    lw = lx1 - lx0
    rx0, rx1 = 820, W - pad - 34
    rw = rx1 - rx0
    y = pad + 32

    score = float(distilled.get("value_score") or 7.5)
    verdict = str(distilled.get("verdict") or "一手好料")
    cat = str(distilled.get("category") or "AI 一手动态")
    age_h = float(item.get("age_hours") or 1.0)

    # 顶栏徽章：关注度梯队 + 24h 鲜活度 + Decision 2 校准评分
    tier_short = str(item.get("attention_tier") or distilled.get("attention_tier") or cat).split(" ")[0]
    cat_txt = f"{tier_short} · {cat} · {age_h:.1f}h 前首发"
    cb = draw.textbbox((0, 0), cat_txt, font=f_kicker)
    cw_pill = (cb[2] - cb[0]) + 24
    draw.rounded_rectangle([lx0, y, lx0 + cw_pill, y + 34], radius=8, fill=green_soft)
    draw.text((lx0 + 12, y + 6), cat_txt, font=f_kicker, fill=green)

    sc_txt = f"★ {score:.1f}  {verdict}"
    sb = draw.textbbox((0, 0), sc_txt, font=f_badge)
    sw = (sb[2] - sb[0]) + 24
    s_fill = accent_soft if score >= 8.5 else amber_soft
    s_ink = accent if score >= 8.5 else amber
    draw.rounded_rectangle([lx0 + cw_pill + 12, y, lx0 + cw_pill + 12 + sw, y + 34], radius=8, fill=s_fill)
    draw.text((lx0 + cw_pill + 24, y + 4), sc_txt, font=f_badge, fill=s_ink)

    y += 50

    # 中文新闻主标题
    zh_title = str(distilled.get("zh_title") or item.get("title") or "")
    for line in _wrap_text(draw, zh_title, f_title, lw, max_lines=2):
        draw.text((lx0, y), line, font=f_title, fill=ink)
        y += 46

    y += 8
    # 一手发源地标签框
    orig_txt = f"一手发源地：{distilled.get('origin_summary') or item.get('origin_type')}  ({item.get('origin_host') or ''})"
    for line in _wrap_text(draw, orig_txt, f_foot, lw, max_lines=1):
        draw.text((lx0, y), line, font=f_foot, fill=accent)
        y += 26

    y += 10
    # 关键人物原话证据框（核心卖点！）
    person = str(distilled.get("key_person") or "一手发布方").strip()
    role = str(distilled.get("key_person_role") or "").strip()
    q_zh = str(distilled.get("quote_zh") or "").strip()
    q_en = str(distilled.get("quote_original") or "").strip()
    if q_zh or q_en:
        q_head = f"人物原话证据  ·  {person}" + (f"（{role}）" if role else "")
        zh_lines = _wrap_text(draw, f"“{q_zh or q_en}”", f_quote_zh, lw - 34, max_lines=3)
        en_lines = _wrap_text(draw, q_en, f_quote_en, lw - 34, max_lines=2) if (q_en and q_en != q_zh) else []
        q_box_h = 42 + len(zh_lines) * 30 + (len(en_lines) * 23 + 6 if en_lines else 0) + 14
        draw.rounded_rectangle([lx0, y, lx1, y + q_box_h], radius=12, fill=amber_soft, outline=(234, 200, 128), width=1)
        for line in _wrap_text(draw, q_head, f_sec, lw - 32, max_lines=1):
            draw.text((lx0 + 16, y + 11), line, font=f_sec, fill=amber)
        qy = y + 38
        for zl in zh_lines:
            draw.text((lx0 + 16, qy), zl, font=f_quote_zh, fill=ink)
            qy += 30
        if en_lines:
            qy += 4
            for el in en_lines:
                draw.text((lx0 + 16, qy), el, font=f_quote_en, fill=ink2)
                qy += 23
        y += q_box_h + 18

    # 3 条核查事实要点
    draw.text((lx0, y), "核查事实与素材看点", font=f_sec, fill=muted)
    y += 28
    for idx, tk in enumerate((distilled.get("takeaways") or [])[:3], 1):
        draw.rounded_rectangle([lx0, y + 3, lx0 + 26, y + 29], radius=7, fill=accent_soft)
        draw.text((lx0 + 8, y + 4), str(idx), font=f_sec, fill=accent)
        for tl in _wrap_text(draw, tk, f_body, lw - 38, max_lines=2):
            draw.text((lx0 + 36, y), tl, font=f_body, fill=ink)
            y += 30
        y += 10

    # 右栏：嵌入真实网页实拍证据缩略预览（若存在）
    ry0 = pad + 34
    ry1 = H - pad - 72
    rh = ry1 - ry0
    draw.rounded_rectangle([rx0, ry0, rx1, ry1], radius=14, fill=(241, 241, 246), outline=border, width=2)
    draw.text((rx0 + 16, ry0 + 12), "一手网页实拍证据预览（原图见附件 1）", font=f_sec, fill=ink2)

    shot_path = Path(str(item.get("origin_screenshot_path") or ""))
    if shot_path.is_file():
        try:
            s_img = Image.open(str(shot_path)).convert("RGB")
            inner_w = rw - 24
            inner_h = rh - 56
            scale = min(inner_w / max(1, s_img.width), inner_h / max(1, s_img.height))
            nw, nh = max(1, int(s_img.width * scale)), max(1, int(s_img.height * scale))
            thumb = s_img.resize((nw, nh), Image.Resampling.LANCZOS)
            px = rx0 + (rw - nw) // 2
            py = ry0 + 44 + (inner_h - nh) // 2
            draw.rounded_rectangle([px - 2, py - 2, px + nw + 2, py + nh + 2], radius=8, outline=(196, 198, 214), width=2)
            img.paste(thumb, (px, py))
        except Exception:
            draw.text((rx0 + 24, ry0 + 80), "（实拍证据大图已独立保存）", font=f_body, fill=muted)
    else:
        draw.text((rx0 + 24, ry0 + 80), str(item.get("evidence_note") or "无实拍图"), font=f_body, fill=muted)

    # 底栏
    fy = H - pad - 44
    draw.line([(lx0, fy - 12), (rx1, fy - 12)], fill=border, width=1)
    now_str = dt.datetime.now().strftime("%Y-%m-%d %H:%M")
    draw.text(
        (lx0, fy),
        f"AI 前沿 24h 证据雷达 · 第 #{total_archived} 号新闻素材包 · 取证于 {now_str}",
        font=f_foot,
        fill=muted,
    )
    eng_txt = f"核验引擎: {llm_engine}  ·  取证浏览器: {item.get('evidence_browser', 'headless')}"
    eb = draw.textbbox((0, 0), eng_txt, font=f_foot)
    draw.text((rx1 - (eb[2] - eb[0]), fy), eng_txt, font=f_foot, fill=ink2)

    out_png.parent.mkdir(parents=True, exist_ok=True)
    img.save(str(out_png), format="PNG", optimize=True)


def _write_evidence_markdown(
    out_md: Path,
    item: dict[str, Any],
    distilled: dict[str, Any],
    total_archived: int,
    llm_engine: str,
) -> None:
    now_str = dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    age_h = float(item.get("age_hours") or 1.0)
    tags = " · ".join(f"`{t}`" for t in (distilled.get("tags") or []))
    takeaways_md = "\n".join(f"{i}. {t}" for i, t in enumerate(distilled.get("takeaways") or [], 1))
    trace_md = "\n".join(f"- {step}" for step in (item.get("trace_chain") or []))

    all_quotes_md_parts = []
    for q in (item.get("quotes") or [])[:4]:
        all_quotes_md_parts.append(
            f"- **{q.get('speaker')}**（{q.get('role')}）：\n"
            f"  > \"{q.get('quote_text')}\"\n"
            f"  - 原话证据链接：{q.get('quote_url')}"
        )
    all_quotes_md = "\n".join(all_quotes_md_parts) if all_quotes_md_parts else "- （详见一手发源地实拍截图）"

    md = f"""# {distilled.get('zh_title') or item.get('title')}

> **Decision 2 校准分**：**{float(distilled.get('value_score', 7.5)):.1f} / 10**（{distilled.get('verdict')}） · **关注度梯队**：**{item.get('attention_tier', 'L2 行业知名标杆')}**（热度指数 {item.get('priority_index', 80)} · 红线审查 {float(item.get('redline_prob', 1.0))*100:.0f}% 通过） · **真实时效**：发布于 **{age_h:.1f} 小时前**（严格 ≤24h）

## 一、一手发源地溯源（Origin Evidence）

- **一手发源地**：**{distilled.get('origin_summary') or item.get('origin_type')}**
- **发源地直达 URL**：{item.get('origin_url')}
- **发现渠道**：{item.get('discovery_source_name')}（{item.get('discovery_url')}）
{f"- **社区讨论现场**：{item.get('discussion_url')}" if item.get('discussion_url') and item.get('discussion_url') != item.get('discovery_url') else ""}
- **网页实拍取证状态**：{item.get('evidence_note')}（浏览器：`{item.get('evidence_browser', 'chrome')}`）

### 溯源路径记录
{trace_md}

## 二、关键人物 / 名人原话铁证（Who Said What）

- **核心发声人**：**{distilled.get('key_person')}**（{distilled.get('key_person_role')}）
- **中文精准译文**：
  > “{distilled.get('quote_zh') or distilled.get('quote_original')}”
- **一手原句（Verbatim）**：
  > "{distilled.get('quote_original')}"
- **原话出处直达**：{distilled.get('quote_url') or item.get('origin_url')}

### 全部采集到的当事人与一线原话清单
{all_quotes_md}

## 三、三点核查事实与报道切入点

{takeaways_md}

- **新闻选题切入角度**：{distilled.get('why_it_matters')}

## 四、归档元数据
- **原标题**：{item.get('title')}
- **档案编号**：第 #{total_archived} 号 24h 新闻证据包 · 取证时间 {now_str} · 核验引擎 `{llm_engine}`
{f"- **标签**：{tags}" if tags else ""}
"""
    out_md.parent.mkdir(parents=True, exist_ok=True)
    out_md.write_text(md, encoding="utf-8")


def archive_news_evidence(verified_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 06：将通过 24h 时效门禁与严苛评分的新闻素材+发源地+名人原话+实拍网页截图原子写入 radar.db。"""
    if verified_pack.get("empty"):
        existing = int(verified_pack.get("existing_db_count") or 0)
        return {
            "title": str(verified_pack.get("reason") or "当前无新增 24h 内未读鲜活新闻（0 Token 静默跳过）"),
            "verdict": "24h 静默轮空",
            "value_score": "—",
            "freshness": "严格 ≤24h 守护中",
            "origin_summary": "—",
            "key_quote_summary": "池内 24h 新动态已全部审完，绝不拿超期旧闻凑数",
            "origin_url": "",
            "total_archived": f"{existing} 条真新闻",
            "origin_screenshot_path": "",
            "secondary_evidence_path": "",
            "card_image_path": "",
            "brief_md_path": "",
        }

    item = verified_pack["item"]
    distilled = verified_pack["distilled"]
    llm_engine = str(verified_pack.get("llm_engine") or "rule-fast")
    existing = int(verified_pack.get("existing_db_count") or 0)

    if verified_pack.get("rejected_low_score"):
        sc = float(distilled.get("value_score") or 0)
        gate = float(verified_pack.get("gate_score") or 7.2)
        return {
            "title": f"【低分拦截未入库】{distilled.get('zh_title')}（仅 {sc:.1f} 分 < 门槛 {gate:.1f} 分）",
            "verdict": f"已淘汰 ({distilled.get('verdict')})",
            "value_score": f"{sc:.1f} / 10（未达标）",
            "freshness": f"{float(item.get('age_hours', 0)):.1f} 小时前",
            "origin_summary": str(distilled.get("origin_summary") or item.get("origin_type") or ""),
            "key_quote_summary": "已记入已审去重表，下一轮自动看下一条新鲜线索",
            "origin_url": str(item.get("origin_url") or ""),
            "total_archived": f"{existing} 条真新闻",
            "origin_screenshot_path": "",
            "secondary_evidence_path": "",
            "card_image_path": "",
            "brief_md_path": "",
        }

    ts_tag = dt.datetime.now().strftime("%Y%m%d_%H%M%S")
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_dossier_png = OUT_DIR / f"dossier_{ts_tag}.png"
    out_md = OUT_DIR / f"dossier_{ts_tag}.md"

    takeaway_joined = "；".join(distilled.get("takeaways") or [])
    now_epoch = int(time.time())
    origin_url = str(item.get("origin_url") or item.get("url") or "")
    canon_key = canonicalize_url(origin_url) or item["canon_url"]
    origin_shot = str(item.get("origin_screenshot_path") or "")
    sec_shot = str(item.get("secondary_evidence_path") or "")

    con = open_radar_db()
    try:
        src_short = str(item.get("discovery_source_name") or item.get("source_name") or item.get("origin_type") or "一手信源")[:36]
        val_sc = float(distilled.get("value_score", 7.5))
        person_s = str(distilled.get("key_person") or "").strip()
        role_s = str(distilled.get("key_person_role") or "").strip()
        q_zh_s = str(distilled.get("quote_zh") or "").strip()
        q_en_s = str(distilled.get("quote_original") or "").strip()
        content_preview = "\n".join(
            x for x in [
                f"【梯队】{item.get('attention_tier') or 'L2'} · 校准分 {val_sc:.1f}/10",
                f"【发源地】{distilled.get('origin_summary') or origin_url}",
                f"【人物原话】{person_s}{f'（{role_s}）' if role_s else ''}：“{q_zh_s}”" if q_zh_s else "",
                f"【英文原句】{q_en_s}" if q_en_s and q_en_s != q_zh_s else "",
                f"【实拍证据】{origin_shot}" if origin_shot else "",
            ]
            if x
        )
        con.execute(
            """
            INSERT OR IGNORE INTO news_items (
                canon_url, title_hash, raw_title, zh_headline,
                primary_source_name, primary_source_url,
                discovery_source_name, discovery_url, origin_type,
                key_person, key_person_role, quote_original, quote_zh, quote_url,
                category, value_score, verdict, attention_tier, redline_prob, prominence_score,
                key_takeaway, why_it_matters,
                editorial_flag, published_at, age_hours, fetched_at, llm_engine,
                origin_screenshot_path, secondary_evidence_path, card_image_path, brief_md_path,
                title, zh_title, source, url, score, content
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                canon_key,
                item["title_hash"],
                item["title"],
                distilled["zh_title"],
                str(distilled.get("origin_summary") or item.get("origin_type") or item.get("source_name")),
                origin_url,
                str(item.get("discovery_source_name") or item.get("source_name") or ""),
                str(item.get("discovery_url") or item.get("url") or ""),
                str(item.get("origin_type") or ""),
                person_s,
                role_s,
                q_en_s,
                q_zh_s,
                str(distilled.get("quote_url") or origin_url),
                distilled.get("category", "AI 一手动态"),
                val_sc,
                distilled.get("verdict", "一手好料"),
                str(item.get("attention_tier") or ""),
                float(item.get("redline_prob") or 1.0),
                float(item.get("prominence_score") or 0.0),
                takeaway_joined,
                distilled.get("why_it_matters", ""),
                "pinned" if val_sc >= 8.6 else "normal",
                int(item.get("published_at") or now_epoch),
                float(item.get("age_hours") or 0.0),
                now_epoch,
                llm_engine,
                origin_shot,
                sec_shot,
                str(out_dossier_png),
                str(out_md),
                item["title"],
                distilled["zh_title"],
                src_short,
                origin_url,
                round(val_sc * 10.0, 1),
                content_preview,
            ),
        )
        # 同步把发现页 URL 也写入已审表，防止同一事件的不同报道再次流入
        if item.get("canon_url") and item["canon_url"] != canon_key:
            con.execute(
                "INSERT OR REPLACE INTO seen_candidates (canon_url, title_hash, raw_title, reason, seen_at) VALUES (?, ?, ?, ?, ?)",
                (item["canon_url"], item["title_hash"], item["title"][:180], "archived_via_origin", now_epoch),
            )
        con.commit()
        total_archived = int(con.execute("SELECT COUNT(*) FROM news_items").fetchone()[0])
    finally:
        con.close()

    _render_evidence_dossier_card(out_dossier_png, item, distilled, total_archived, llm_engine)
    _write_evidence_markdown(out_md, item, distilled, total_archived, llm_engine)

        # 磁盘守护：保留最近 360 轮实拍与档案图（完整覆盖跨天 7 小时以上连续采集，SQLite 文字证据永久全量保留）
    for pattern in ("evidence_origin_*.png", "evidence_quote_*.png", "dossier_*.png", "dossier_*.md"):
        files = sorted(OUT_DIR.glob(pattern), key=lambda p: p.stat().st_mtime, reverse=True)
        for stale in files[360:]:
            try:
                stale.unlink()
            except Exception:
                pass

    person_lbl = str(distilled.get("key_person") or "").strip()
    role_lbl = str(distilled.get("key_person_role") or "").strip()
    q_txt = str(distilled.get("quote_zh") or distilled.get("quote_original") or "").strip()
    quote_summary = f"{person_lbl}{f'（{role_lbl}）' if role_lbl else ''}：“{q_txt[:96]}”" if q_txt else "详见实拍证据图"

    return {
        "title": distilled["zh_title"],
        "verdict": f"{item.get('attention_tier', 'L2')} · {distilled.get('verdict', '一手好料')}",
        "value_score": f"{float(distilled.get('value_score', 7.5)):.1f} / 10（热度 {item.get('priority_index', 80)}）",
        "freshness": f"{float(item.get('age_hours', 0)):.1f} 小时前首发（≤24h）",
        "origin_summary": str(distilled.get("origin_summary") or item.get("origin_type") or ""),
        "key_quote_summary": quote_summary,
        "origin_url": origin_url,
        "total_archived": f"{total_archived} 条真新闻",
        "origin_screenshot_path": origin_shot or str(out_dossier_png),
        "secondary_evidence_path": sec_shot,
        "card_image_path": str(out_dossier_png),
        "brief_md_path": str(out_md),
    }
