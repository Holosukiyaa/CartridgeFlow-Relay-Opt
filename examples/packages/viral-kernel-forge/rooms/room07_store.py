"""Room 07 · 爆款作品母版库与 C2V 复刻施工队列落盘（arsenal.db + feedstock_queue.jsonl + 含 9 宫格真实分镜的双栏档案卡 PNG + 施工图 MD）。"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import os
import time
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

from rooms.room02_redline import open_arsenal_db

ROOT_DIR = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT_DIR / "out"
DATA_DIR = ROOT_DIR / "data"
FEEDSTOCK_QUEUE_PATH = DATA_DIR / "feedstock_queue.jsonl"
VIP_INBOX_PATH = ROOT_DIR / "config" / "sources" / "vip_inbox.json"

FONT_REG_CANDS = [r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf", r"C:\Windows\Fonts\arial.ttf"]
FONT_BOLD_CANDS = [r"C:\Windows\Fonts\msyhbd.ttc", r"C:\Windows\Fonts\msyh.ttc", r"C:\Windows\Fonts\simhei.ttf"]


def _load_font(size: int, bold: bool = False) -> Any:
    for p in (FONT_BOLD_CANDS if bold else FONT_REG_CANDS):
        if os.path.isfile(p):
            try:
                return ImageFont.truetype(p, size=size)
            except Exception:
                continue
    return ImageFont.load_default()


def _fmt_views(v: int) -> str:
    return f"{v / 10000.0:.1f}万播放" if v >= 10000 else f"{v}播放"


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


def _render_kernel_dossier_png(
    out_png: Path,
    item: dict[str, Any],
    forged: dict[str, Any],
    kernel_id: int,
    total_seeds: int,
    forge_engine: str,
) -> None:
    W, H = 1420, 1020
    bg = (245, 246, 251)
    card_bg = (255, 255, 255)
    ink = (26, 28, 38)
    ink2 = (64, 68, 86)
    muted = (114, 118, 134)
    border = (222, 224, 236)
    accent = (79, 70, 229)
    accent_soft = (238, 236, 254)
    teal = (16, 116, 88)
    teal_soft = (230, 247, 241)
    amber = (154, 88, 14)
    amber_soft = (254, 245, 228)

    img = Image.new("RGB", (W, H), bg)
    draw = ImageDraw.Draw(img)

    pad = 24
    draw.rounded_rectangle([pad, pad, W - pad, H - pad], radius=20, fill=card_bg, outline=border, width=2)
    draw.rounded_rectangle([pad + 2, pad + 2, W - pad - 2, pad + 10], radius=4, fill=accent)

    f_badge = _load_font(17, bold=True)
    f_title = _load_font(29, bold=True)
    f_sec = _load_font(17, bold=True)
    f_body = _load_font(18, bold=False)
    f_bold_body = _load_font(18, bold=True)
    f_small = _load_font(15, bold=False)

    lx0, lx1 = pad + 30, 825
    lw = lx1 - lx0
    rx0, rx1 = 852, W - pad - 30
    rw = rx1 - rx0
    y = pad + 28

    views = int(item.get("views") or 0)
    favs = int(item.get("favorites") or 0)
    is_ui_fmt = str(item.get("track_id") or "") == "ui_craft_light_desktop" or "gpui" in str((forged.get("cf_pipeline_spec") or {}).get("format_type") or "").lower()
    tr_short = str(item.get("track_name") or "高流作品").split("·")[-1].strip()[:14]
    tr_txt = f"浅色 UI 工艺标杆 · {item.get('author', '')}" if is_ui_fmt else f"{tr_short} · {_fmt_views(views)} / {favs}藏"
    tb = draw.textbbox((0, 0), tr_txt, font=f_badge)
    tw = (tb[2] - tb[0]) + 22
    draw.rounded_rectangle([lx0, y, lx0 + tw, y + 32], radius=8, fill=teal_soft)
    draw.text((lx0 + 11, y + 5), tr_txt, font=f_badge, fill=teal)

    score = float(forged.get("kernel_score") or 8.2)
    sc_txt = f"★ {score:.1f} {forged.get('verdict', '高流好作')}"
    sb = draw.textbbox((0, 0), sc_txt, font=f_badge)
    sw = (sb[2] - sb[0]) + 22
    draw.rounded_rectangle([lx0 + tw + 10, y, lx0 + tw + 10 + sw, y + 32], radius=8, fill=accent_soft)
    draw.text((lx0 + tw + 21, y + 5), sc_txt, font=f_badge, fill=accent)
    y += 44

    # 拆解主标题 + 原片名
    for line in _wrap_text(draw, str(forged.get("zh_title") or item.get("title")), f_title, lw, max_lines=2):
        draw.text((lx0, y), line, font=f_title, fill=ink)
        y += 39
    orig_line = f"被拆原片：《{str(item.get('title') or '')[:38]}》（UP/作者：{item.get('author', '')}）"
    draw.text((lx0, y + 2), orig_line, font=f_small, fill=muted)
    y += 30

    # 拆选题 + 拆做法浓缩框
    why_lines = _wrap_text(draw, f"【选题为什么爆】{forged.get('why_it_exploded', '')}", f_small, lw - 26, max_lines=2)
    craft_lines = _wrap_text(draw, f"【原片画面做法】{forged.get('original_craft_breakdown', '')}", f_small, lw - 26, max_lines=2)
    box1_h = 16 + (len(why_lines) + len(craft_lines)) * 22 + 10
    draw.rounded_rectangle([lx0, y, lx1, y + box1_h], radius=10, fill=amber_soft, outline=(238, 202, 132), width=1)
    by = y + 10
    for wl in why_lines:
        draw.text((lx0 + 13, by), wl, font=f_small, fill=amber)
        by += 22
    by += 3
    for cl in craft_lines:
        draw.text((lx0 + 13, by), cl, font=f_small, fill=ink)
        by += 22
    y += box1_h + 12

    # 逐幕做法与节奏表
    draw.text((lx0, y), "逐幕叙事与画面做法状态机", font=f_sec, fill=accent)
    y += 25
    for idx, sl in enumerate((forged.get("slot_state_machine") or [])[:4], 1):
        head = f"{sl.get('slot_id', f'M{idx}')}[{sl.get('ratio_pct', '20%')}] {sl.get('slot_name', '')}：{sl.get('fill_template') or sl.get('mechanism', '')}"
        for sline in _wrap_text(draw, head, f_small, lw - 10, max_lines=2):
            draw.text((lx0 + 4, y), sline, font=f_small, fill=ink2)
            y += 21
        y += 5

    y += 6
    # 3 份高流量同内核复刻施工单
    draw.text((lx0, y), "3 份可直接开拍的高流量复刻选题施工单", font=f_sec, fill=teal)
    y += 25
    for idx, sd in enumerate((forged.get("feedstock_seeds") or [])[:3], 1):
        stxt = f"施工单#{idx}《{sd.get('seed_title', '')}》 → 首帧：{sd.get('opening_hook', '')}"
        for sln in _wrap_text(draw, stxt, f_body, lw - 8, max_lines=2):
            draw.text((lx0 + 4, y), sln, font=f_body, fill=ink)
            y += 24
        y += 6

    # 右栏上半部：9 宫格真实时间轴分镜拉片图
    ry0 = pad + 28
    r_mid = 545
    draw.rounded_rectangle([rx0, ry0, rx1, r_mid], radius=14, fill=(28, 30, 42), outline=border, width=2)
    shot_p = Path(str(item.get("origin_screenshot_path") or ""))
    if shot_p.is_file():
        try:
            s_img = Image.open(str(shot_p)).convert("RGB")
            iw, ih = rw - 16, (r_mid - ry0) - 16
            sc = min(iw / max(1, s_img.width), ih / max(1, s_img.height))
            nw, nh = max(1, int(s_img.width * sc)), max(1, int(s_img.height * sc))
            thumb = s_img.resize((nw, nh), Image.Resampling.LANCZOS)
            px = rx0 + (rw - nw) // 2
            py = ry0 + (r_mid - ry0 - nh) // 2
            img.paste(thumb, (px, py))
        except Exception:
            draw.text((rx0 + 20, ry0 + 60), "（分镜雪碧图已存盘）", font=f_small, fill=(210, 214, 230))

    # 右栏下半部：Google Flow Agent / 浅色 UI GPUI 规范 / Code-to-Video
    cf_spec = forged.get("cf_pipeline_spec") or {}
    is_flow_fmt = "flow" in str(cf_spec.get("format_type") or "").lower()
    cy0, cy1 = r_mid + 14, H - pad - 60
    draw.rounded_rectangle([rx0, cy0, rx1, cy1], radius=14, fill=accent_soft, outline=(202, 198, 248), width=2)
    box_hdr = (
        "我方 Figma / Nano Banana 3 / Rust GPUI 浅色复刻规范"
        if is_ui_fmt
        else ("我方 Google Flow Agent（Gemini 4 Neon）多镜复刻施工图" if is_flow_fmt else "我方 Code-to-Video / 强设定剧复刻施工图")
    )
    draw.text((rx0 + 16, cy0 + 12), box_hdr, font=f_sec, fill=accent)
    cy = cy0 + 40
    fmt_txt = f"技术路线：{cf_spec.get('format_type', '2D C2V 程序化动画')}（{cf_spec.get('est_unit_cost', '<¥0.15')}）"
    for ln in _wrap_text(draw, fmt_txt, f_bold_body, rw - 30, max_lines=2):
        draw.text((rx0 + 16, cy), ln, font=f_bold_body, fill=ink)
        cy += 25
    cy += 6
    prim_lbl = "GPUI 浅色 Token：" if is_ui_fmt else ("Flow 视觉圣经&锁脸运镜：" if is_flow_fmt else "C2V 画面代码原语：")
    prim_txt = f"{prim_lbl}{cf_spec.get('c2v_visual_primitives', '')}"
    for ln in _wrap_text(draw, prim_txt, f_small, rw - 30, max_lines=5):
        draw.text((rx0 + 16, cy), ln, font=f_small, fill=ink2)
        cy += 22
    cy += 6
    comm_txt = f"观众爽点反馈：{forged.get('top_comment_insight', '')}"
    for ln in _wrap_text(draw, comm_txt, f_small, rw - 30, max_lines=4):
        draw.text((rx0 + 16, cy), ln, font=f_small, fill=teal)
        cy += 21

    # 底栏
    fy = H - pad - 38
    draw.line([(lx0, fy - 10), (rx1, fy - 10)], fill=border, width=1)
    now_str = dt.datetime.now().strftime("%Y-%m-%d %H:%M")
    draw.text(
        (lx0, fy),
        f"爆款作品选题与C2V做法逆向复刻厂 · 第 #{kernel_id} 号作品母版 / 待拍库 {total_seeds} 单 · {now_str}",
        font=f_small,
        fill=muted,
    )
    eng_txt = f"视觉冷读+逆向引擎: vt:gemini-3.8-flash + {forge_engine}"
    eb = draw.textbbox((0, 0), eng_txt, font=f_small)
    draw.text((rx1 - (eb[2] - eb[0]), fy), eng_txt, font=f_small, fill=ink2)

    out_png.parent.mkdir(parents=True, exist_ok=True)
    img.save(str(out_png), format="PNG", optimize=True)


def _write_blueprint_md(
    out_md: Path,
    item: dict[str, Any],
    forged: dict[str, Any],
    kernel_id: int,
    total_seeds: int,
    forge_engine: str,
) -> None:
    cf_spec = forged.get("cf_pipeline_spec") or {}
    is_ui_fmt = str(item.get("track_id") or "") == "ui_craft_light_desktop" or "gpui" in str(cf_spec.get("format_type") or "").lower()
    is_flow_fmt = (not is_ui_fmt) and ("flow" in str(cf_spec.get("format_type") or "").lower())
    prompt_target_lbl = (
        "直接发给 Nano Banana 3（高保真概念图）或 Figma / Rust GPUI 的浅色设计施工指令"
        if is_ui_fmt
        else (
            "直接复制粘进 Google Flow Creative Agent（Gemini 4 Neon）一键出多镜头成片的导演工单"
            if is_flow_fmt
            else "直接复制喂给 CF 运行台 / C2V 生产线的开拍指令"
        )
    )
    sec3_title = (
        "## 三、我方浅色原生移植方案（Figma Auto-Layout/Variables + Nano Banana 3 + Rust GPUI）"
        if is_ui_fmt
        else (
            "## 三、我方降维复刻方案（Google Flow Creative Agent `Gemini 4 Neon` 多镜头成片施工规范）"
            if is_flow_fmt
            else "## 三、我方降维复刻方案（Code-to-Video `frame(t)` 代码动画 / 强设定剧施工规范）"
        )
    )
    prim_md_lbl = (
        "Figma Variables & Rust GPUI 浅色 `ThemeColor` 精准色阶规范"
        if is_ui_fmt
        else (
            "Flow Agent 视觉圣经、角色锁脸锚点与多镜运镜规范"
            if is_flow_fmt
            else "C2V 画面代码原语与 `frame(t)` 状态跃迁设计"
        )
    )
    slots_md = "\n".join(
        f"- **{s.get('slot_id', '')} `{s.get('ratio_pct', '')}` {s.get('slot_name', '')}**\n"
        f"  - 叙事与画面配合机关：{s.get('mechanism', '')}\n"
        f"  - 台词与画面动作模板：`{s.get('fill_template', '')}`"
        for s in (forged.get("slot_state_machine") or [])
    )
    seeds_md_parts = []
    for idx, sd in enumerate(forged.get("feedstock_seeds") or [], 1):
        seeds_md_parts.append(
            f"### 复刻施工单 #{idx}：《{sd.get('seed_title')}》\n"
            f"- **黄金前 3~5 秒台词 & 首镜奇观画面**：{sd.get('opening_hook')}\n"
            f"- **全片核心递进 / 规则升级 / 镜头冲突过程**：{sd.get('core_mechanism')}\n"
            f"- **终极反转 / 视觉暴击收尾**：{sd.get('twist_payoff')}\n"
            f"- **{prompt_target_lbl}**：\n\n```text\n{sd.get('ready_input_prompt')}\n```"
        )
    seeds_md = "\n\n".join(seeds_md_parts)

    comms_md = "\n".join(
        f"- `[{c.get('likes', 0)}赞]` **{c.get('author')}**：{c.get('text')}"
        for c in (item.get("top_comments") or [])[:12]
    ) or "- （无公开评论文本）"

    views = int(item.get("views") or 0)
    md = f"""# {forged.get('zh_title')}

> **作品复刻评级**：**{float(forged.get('kernel_score', 8.2)):.1f} / 10**（{forged.get('verdict')}） · **所属猎场**：**{item.get('track_name')}** · **原片真实流量**：**{_fmt_views(views)}**（点赞 {item.get('likes')} · 收藏 {item.get('favorites', 0)} · 评论/弹幕 {item.get('comments')}）

## 一、拆选题：为什么人家这个选题能拿高流量？

- **被拆原作品**：《{item.get('title')}》（作者：`{item.get('author')}`）
- **原作品直达**：{item.get('url')}
- **高流量选题底层成因**：{forged.get('why_it_exploded')}
- **高概念选题 & 前 5 秒钩子套词公式**：
  > `{forged.get('hook_3s_formula')}`
- **评论区观众最买账的爽点 / 衍生呼声**：{forged.get('top_comment_insight')}

## 二、拆做法：人家到底是怎么做出来的？（含 9 宫格真实分镜冷读）

- **全片 9 宫格分镜多模态冷读实测**：{item.get('visual_cold_read', '')}
- **视听与叙事做法综合还原**：{forged.get('original_craft_breakdown')}
- **我方复刻舞台布局规范**：{forged.get('visual_layout_dna')}

### 逐幕叙事与画面配合状态机
{slots_md}

{sec3_title}

- **复刻技术路线**：**{cf_spec.get('format_type')}**（预估单条成本：`{cf_spec.get('est_unit_cost')}`）
- **{prim_md_lbl}**：
  > {cf_spec.get('c2v_visual_primitives')}
- **建议 CF 生产卡带节点拓扑**：`{" -> ".join(str(n) for n in (cf_spec.get('recommended_nodes') or []))}`
- **核心『编剧 + C2V 分镜规格节点』即用 System Prompt**：

```text
{cf_spec.get('writer_system_prompt')}
```

## 四、3 份可直接上运行台开拍的高流量复刻施工单（已写入 `data/feedstock_queue.jsonl`）

{seeds_md}

## 五、原作品高赞观众热评实证（Top 12）
{comms_md}

---
*母版编号：第 #{kernel_id} 号爆款作品母版 · 待拍施工库累计 {total_seeds} 单 · 逆向引擎 `{forge_engine}`*
"""
    out_md.parent.mkdir(parents=True, exist_ok=True)
    out_md.write_text(md, encoding="utf-8")


def _mark_vip_inbox_consumed(canon_or_raw_urls: set[str]) -> None:
    if not VIP_INBOX_PATH.is_file() or not canon_or_raw_urls:
        return
    try:
        inbox = json.loads(VIP_INBOX_PATH.read_text(encoding="utf-8")) or {}
        changed = False
        for entry in inbox.get("items") or []:
            if isinstance(entry, dict) and str(entry.get("url") or "").strip() in canon_or_raw_urls:
                if not entry.get("consumed"):
                    entry["consumed"] = True
                    entry["consumed_at"] = int(time.time())
                    changed = True
        if changed:
            VIP_INBOX_PATH.write_text(json.dumps(inbox, ensure_ascii=False, indent=2), encoding="utf-8")
    except Exception:
        pass


def archive_kernel_arsenal(forged_pack: dict[str, Any]) -> dict[str, Any]:
    """步骤 07：原子入库作品母版库与 C2V 复刻队列，生成含 9 宫格真实分镜的双栏档案卡 PNG 与施工单 MD。"""
    if forged_pack.get("empty"):
        ek = int(forged_pack.get("existing_kernels") or 0)
        es = int(forged_pack.get("existing_seeds") or 0)
        return {
            "title": str(forged_pack.get("reason") or "当前池内高分作品已拆完（0 生成 Token 静默跳过）"),
            "track_badge": "静默守护中",
            "kernel_score": "—",
            "recommended_pipeline": "—",
            "hook_formula": "切换猎场词或粘贴指定作品链接即可继续拆解新神作",
            "slot_chain": "—",
            "feedstock_summary": "本轮新增 0 单",
            "origin_url": "",
            "total_archived": f"{ek} 套作品母版 / {es} 份待拍施工单",
            "origin_screenshot_path": "",
            "card_image_path": "",
            "blueprint_md_path": "",
        }

    item = forged_pack["item"]
    forged = forged_pack["forged"]
    forge_engine = str(forged_pack.get("forge_engine") or "vt:deepseek-v4.1-flash")

    if forged_pack.get("rejected_low_score"):
        ek = int(forged_pack.get("existing_kernels") or 0)
        es = int(forged_pack.get("existing_seeds") or 0)
        return {
            "title": f"作品复刻评分 {forged.get('kernel_score')} 低于门槛，已自动淘汰",
            "track_badge": str(item.get("track_name") or ""),
            "kernel_score": f"{forged.get('kernel_score')}（已淘汰）",
            "recommended_pipeline": "—",
            "hook_formula": "—",
            "slot_chain": "—",
            "feedstock_summary": "已拦截低复刻价值样本",
            "origin_url": str(item.get("url") or ""),
            "total_archived": f"{ek} 套作品母版 / {es} 份待拍施工单",
            "origin_screenshot_path": "",
            "card_image_path": "",
            "blueprint_md_path": "",
        }

    now_ts = int(time.time())
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    DATA_DIR.mkdir(parents=True, exist_ok=True)

    cf_spec = forged.get("cf_pipeline_spec") or {}
    rec_pipe = f"{cf_spec.get('format_type', '2D C2V 程序化动画')}（{cf_spec.get('est_unit_cost', '<¥0.15')}）"
    slots = forged.get("slot_state_machine") or []
    seeds = forged.get("feedstock_seeds") or []

    out_png = OUT_DIR / f"kernel_card_{now_ts}.png"
    out_md = OUT_DIR / f"kernel_blueprint_{now_ts}.md"

    con = open_arsenal_db()
    try:
        cur = con.execute(
            """
            INSERT OR REPLACE INTO viral_kernels (
                canon_url, title_hash, track_id, track_name, source_name, origin_url,
                raw_title, zh_title, kernel_score, outlier_ratio, recommended_pipeline,
                hook_formula, slot_chain_json, writer_system_prompt, feedstock_json,
                top_comment_insight, published_at, forged_at, forge_engine,
                origin_screenshot_path, card_image_path, blueprint_md_path
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                str(item.get("canon_url") or item.get("url")),
                str(item.get("title_hash") or ""),
                str(item.get("track_id") or "c2v_sim_science"),
                str(item.get("track_name") or ""),
                str(item.get("source_name") or ""),
                str(item.get("url") or ""),
                str(item.get("title") or ""),
                str(forged.get("zh_title") or item.get("title")),
                float(forged.get("kernel_score") or 8.2),
                float(item.get("outlier_ratio") or 1.0),
                rec_pipe,
                str(forged.get("hook_3s_formula") or ""),
                json.dumps(slots, ensure_ascii=False),
                str(cf_spec.get("writer_system_prompt") or ""),
                json.dumps(seeds, ensure_ascii=False),
                str(forged.get("top_comment_insight") or ""),
                int(item.get("published_at") or now_ts),
                now_ts,
                forge_engine,
                str(item.get("origin_screenshot_path") or ""),
                str(out_png),
                str(out_md),
            ),
        )
        kernel_id = int(cur.lastrowid or 1)

        queue_lines: list[str] = []
        for idx, sd in enumerate(seeds[:4], 1):
            seed_uid = hashlib.sha256(f"{item.get('canon_url')}#{idx}#{sd.get('seed_title')}".encode("utf-8")).hexdigest()[:16]
            con.execute(
                """
                INSERT OR REPLACE INTO feedstock_items (
                    seed_id, kernel_id, track_id, track_name, recommended_pipeline,
                    seed_title, opening_hook, core_mechanism, twist_payoff,
                    ready_input_prompt, status, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'ready', ?)
                """,
                (
                    seed_uid,
                    kernel_id,
                    str(item.get("track_id") or ""),
                    str(item.get("track_name") or ""),
                    rec_pipe,
                    str(sd.get("seed_title") or ""),
                    str(sd.get("opening_hook") or ""),
                    str(sd.get("core_mechanism") or ""),
                    str(sd.get("twist_payoff") or ""),
                    str(sd.get("ready_input_prompt") or ""),
                    now_ts,
                ),
            )
            queue_lines.append(
                json.dumps(
                    {
                        "seed_id": seed_uid,
                        "kernel_id": kernel_id,
                        "track": item.get("track_name"),
                        "recommended_pipeline": rec_pipe,
                        "c2v_visual_primitives": cf_spec.get("c2v_visual_primitives"),
                        "writer_system_prompt": cf_spec.get("writer_system_prompt"),
                        "seed_title": sd.get("seed_title"),
                        "opening_hook": sd.get("opening_hook"),
                        "ready_input_prompt": sd.get("ready_input_prompt"),
                        "created_at": now_ts,
                    },
                    ensure_ascii=False,
                )
            )
        con.commit()
        total_kernels = int(con.execute("SELECT COUNT(*) FROM viral_kernels").fetchone()[0])
        total_seeds = int(con.execute("SELECT COUNT(*) FROM feedstock_items").fetchone()[0])
    finally:
        con.close()

    if queue_lines:
        with open(FEEDSTOCK_QUEUE_PATH, "a", encoding="utf-8") as fq:
            fq.write("\n".join(queue_lines) + "\n")

    if item.get("is_vip"):
        urls_done = {str(item.get("url") or "")} | {str(x.get("url") or "") for x in (forged_pack.get("vip_batch") or [])}
        _mark_vip_inbox_consumed(urls_done)

    _render_kernel_dossier_png(out_png, item, forged, total_kernels, total_seeds, forge_engine)
    _write_blueprint_md(out_md, item, forged, total_kernels, total_seeds, forge_engine)

    # 浅色 UI 拆解模式：额外独立输出一份可直接用于 Figma Variables / Nano Banana 3 / Rust GPUI 的浅色设计规范
    if str(item.get("track_id") or "") == "ui_craft_light_desktop" or str(item.get("source_kind") or "") in ("ui_showcase", "ui_tutorial_video"):
        design_md_path = OUT_DIR / f"ui_figma_banana_spec_{now_ts}.md"
        dom_json = json.dumps(item.get("ui_dom_tokens") or {}, ensure_ascii=False, indent=2)
        design_md_text = (
            f"# {forged.get('zh_title')} · Light Mode Spec (Figma / Nano Banana 3 / Rust GPUI)\n\n"
            f"> Source: `{item.get('url')}` ({item.get('author')} · {item.get('source_kind')})\n\n"
            f"## 1. Visual Philosophy (Light Mode First)\n{forged.get('why_it_exploded')}\n\n"
            f"## 2. Exact Light-Mode Design Tokens\n{forged.get('visual_layout_dna')}\n\n"
            f"## 3. Figma Variables & Rust `gpui-component` Theme Mapping\n{cf_spec.get('c2v_visual_primitives')}\n\n"
            f"## 4. Figma / Nano Banana 3 Design System Bible\n{cf_spec.get('writer_system_prompt')}\n\n"
            f"## 5. Measured CDP DOM & Pixel Evidence\n```json\n{dom_json}\n```\n"
        )
        design_md_path.write_text(design_md_text, encoding="utf-8")

    for pat in ("storyboard_evidence_*.png", "kernel_card_*.png", "kernel_blueprint_*.md"):
        files = sorted(OUT_DIR.glob(pat), key=lambda p: p.stat().st_mtime, reverse=True)
        for stale in files[300:]:
            stale.unlink(missing_ok=True)

    slot_chain_short = " → ".join(f"{s.get('slot_name')}({s.get('ratio_pct')})" for s in slots[:5])
    seed_titles_short = " | ".join(f"《{s.get('seed_title')}》" for s in seeds[:3])
    views = int(item.get("views") or 0)

    return {
        "title": str(forged.get("zh_title") or item.get("title")),
        "track_badge": f"{item.get('track_name')} · {forged.get('verdict')}",
        "kernel_score": f"{float(forged.get('kernel_score', 8.2)):.1f} / 10（原片 {_fmt_views(views)} / {item.get('favorites',0)}藏）",
        "recommended_pipeline": rec_pipe,
        "hook_formula": str(forged.get("hook_3s_formula") or ""),
        "slot_chain": slot_chain_short,
        "feedstock_summary": f"新增 {len(seeds)} 单：{seed_titles_short}",
        "origin_url": str(item.get("url") or ""),
        "total_archived": f"{total_kernels} 套作品母版 / {total_seeds} 份待拍施工单",
        "origin_screenshot_path": str(item.get("origin_screenshot_path") or out_png),
        "card_image_path": str(out_png),
        "blueprint_md_path": str(out_md),
    }
