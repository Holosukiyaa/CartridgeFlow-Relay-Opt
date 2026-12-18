"""Room 01 · 高质量人生副本原料仓提料房（内置 6 套高颗粒度原料库 dungeon_bank.db + 打通上游 viral-kernel-forge）。"""

from __future__ import annotations

import hashlib
import json
import os
import sqlite3
import time
from pathlib import Path
from typing import Any

ROOT_DIR = Path(__file__).resolve().parent.parent
MATERIALS_JSON = ROOT_DIR / "config" / "dungeon_materials.json"
DATA_DIR = ROOT_DIR / "data"
BANK_DB = DATA_DIR / "dungeon_bank.db"


def open_dungeon_bank() -> sqlite3.Connection:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(str(BANK_DB), timeout=10)
    con.row_factory = sqlite3.Row
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS dungeon_materials (
            material_id TEXT PRIMARY KEY,
            ep_code TEXT NOT NULL,
            title TEXT NOT NULL,
            category TEXT NOT NULL,
            hook TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            status TEXT DEFAULT 'ready',
            created_at INTEGER NOT NULL,
            produced_at INTEGER DEFAULT 0,
            video_path TEXT DEFAULT ''
        )
        """
    )
    con.execute(
        """
        CREATE TABLE IF NOT EXISTS dungeon_episodes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            material_id TEXT NOT NULL,
            title TEXT NOT NULL,
            resolution TEXT NOT NULL,
            duration_sec REAL NOT NULL,
            size_mb REAL NOT NULL,
            visual_engine TEXT NOT NULL,
            iron_rules_passed INTEGER DEFAULT 1,
            video_path TEXT NOT NULL,
            cover_path TEXT NOT NULL,
            cast_anchor_path TEXT NOT NULL,
            contact_sheet_path TEXT NOT NULL,
            srt_path TEXT NOT NULL,
            copy_md_path TEXT NOT NULL,
            produced_at INTEGER NOT NULL
        )
        """
    )
    con.commit()

    # Sync seed JSON into SQLite (INSERT OR IGNORE so produced statuses persist!)
    if MATERIALS_JSON.is_file():
        doc = json.loads(MATERIALS_JSON.read_text(encoding="utf-8"))
        now_ts = int(time.time())
        for m in doc.get("materials") or []:
            mid = str(m.get("material_id") or "").strip()
            if not mid:
                continue
            con.execute(
                """
                INSERT OR IGNORE INTO dungeon_materials (
                    material_id, ep_code, title, category, hook, payload_json, status, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, 'ready', ?)
                """,
                (
                    mid,
                    str(m.get("ep_code") or "LD.XX"),
                    str(m.get("title") or ""),
                    str(m.get("category") or "现实警示"),
                    str(m.get("hook") or ""),
                    json.dumps(m, ensure_ascii=False),
                    now_ts,
                ),
            )
        con.commit()
    return con


def _resolve_upstream_arsenal_db() -> Path | None:
    local_app = Path(os.environ.get("LOCALAPPDATA") or "C:/Users/Holo/AppData/Local")
    for p in (
        ROOT_DIR.parent / "viral-kernel-forge" / "data" / "arsenal.db",
        local_app / "Temp" / "cf-relay-opt-live" / "author-desk" / "cards" / "viral-kernel-forge" / "data" / "arsenal.db",
    ):
        if p.is_file():
            return p
    return None


def pickup_dungeon_material(
    pick_mode: str = "next_ready",
    material_override: str = "",
) -> dict[str, Any]:
    """步骤 01：从高质量人生副本原料仓按序提取 1 条未拍原料（或按 override / 上游 arsenal.db 提料）。"""
    mode = (pick_mode or "next_ready").strip().lower()
    override = (material_override or "").strip()

    con = open_dungeon_bank()
    try:
        ready_count = int(con.execute("SELECT COUNT(*) FROM dungeon_materials WHERE status = 'ready'").fetchone()[0])

        # 情况 1：用户指定了某条 material_id，或输入了自定义一句副本梗概
        if override:
            row = con.execute("SELECT * FROM dungeon_materials WHERE material_id = ? LIMIT 1", (override,)).fetchone()
            if not row:
                row = con.execute(
                    "SELECT * FROM dungeon_materials WHERE title LIKE ? LIMIT 1", (f"%{override}%",)
                ).fetchone()
            if row:
                mat = json.loads(row["payload_json"])
                return {
                    "empty": False,
                    "source_kind": "dungeon_bank",
                    "bank_db_path": str(BANK_DB),
                    "remaining_ready_before": ready_count,
                    "material": mat,
                    "pickup_headline": f"已定向提取高质量原料 {mat['ep_code']}《{mat['title']}》（待拍余量 {ready_count} 套）",
                }
            # 自定义一句话梗概
            uid = "custom_" + hashlib.sha256(f"{override}:{int(time.time())}".encode("utf-8")).hexdigest()[:10]
            mat = {
                "material_id": uid,
                "ep_code": "LD.CUSTOM",
                "title": override[:18],
                "category": "自定义人生副本",
                "hook": override if override.startswith("今天体验的人生副本是") else f"今天体验的人生副本是：{override}",
                "protagonist": "28岁中国年轻上班族，短黑发、黑框眼镜、日常通勤卫衣配旧帆布包；家人朴素温和。",
                "warm_prop": "家人塞进包里的旧保温饭盒或手写便利贴",
                "warm_prop_keywords": ["饭盒", "便利贴", "保温"],
                "hard_wall": "现实账单/成绩单/裁员通知书当场击碎所有自我欺骗",
                "climax_ui": {"title": "现实审判终局", "big": "终局揭晓", "sub": override[:26]},
                "ending_wechat": {"sender": "家人", "msg": "最近还好吗？别太累着，回家吃饭。"},
                "reality_anchors": [override],
                "knife_contrast": "家人朴素的付出紧接着主角的虚荣或自我欺骗。",
                "six_act_outline": [override],
            }
            return {
                "empty": False,
                "source_kind": "custom_premise",
                "bank_db_path": str(BANK_DB),
                "remaining_ready_before": ready_count,
                "material": mat,
                "pickup_headline": f"自定义副本梗概直通：《{mat['title']}》",
            }

        # 情况 2：显式从上游 viral-kernel-forge/arsenal.db 拉取强设定副本原料
        if mode == "upstream_arsenal":
            up_db = _resolve_upstream_arsenal_db()
            if up_db:
                cu = sqlite3.connect(str(up_db), timeout=10)
                cu.row_factory = sqlite3.Row
                try:
                    urow = cu.execute(
                        "SELECT * FROM feedstock_items WHERE status = 'ready' AND (track_id = 'series_life_dungeon' OR recommended_pipeline LIKE '%人生副本%' OR recommended_pipeline LIKE '%漫剧%') ORDER BY created_at ASC LIMIT 1"
                    ).fetchone()
                    if urow:
                        mat = {
                            "material_id": f"up_{urow['seed_id']}",
                            "upstream_seed_id": str(urow["seed_id"]),
                            "upstream_db_path": str(up_db),
                            "ep_code": "LD.UP",
                            "title": str(urow["seed_title"])[:20],
                            "category": str(urow["track_name"]),
                            "hook": f"今天体验的人生副本是：{urow['seed_title']}。",
                            "protagonist": "28岁中国职场年轻人，短黑发、微疲惫眼神、深灰通勤夹克配工牌。",
                            "warm_prop": "老同事留下的旧笔记本或家人塞的保温杯",
                            "warm_prop_keywords": ["笔记本", "保温杯", "工牌"],
                            "hard_wall": str(urow["twist_payoff"]),
                            "climax_ui": {"title": "局势终局揭示", "big": str(urow["seed_title"])[:10], "sub": str(urow["twist_payoff"])[:24]},
                            "ending_wechat": {"sender": "系统通知", "msg": str(urow["twist_payoff"])[:42]},
                            "reality_anchors": [str(urow["opening_hook"]), str(urow["core_mechanism"])],
                            "knife_contrast": str(urow["core_mechanism"]),
                            "six_act_outline": [str(urow["ready_input_prompt"])],
                        }
                        return {
                            "empty": False,
                            "source_kind": "upstream_arsenal",
                            "bank_db_path": str(BANK_DB),
                            "remaining_ready_before": ready_count,
                            "material": mat,
                            "pickup_headline": f"已从上游 arsenal.db 提取人生副本原料：《{mat['title']}》",
                        }
                finally:
                    cu.close()

        # 情况 3：默认按序消化 6 套高质量原料库
        row = con.execute("SELECT * FROM dungeon_materials WHERE status = 'ready' ORDER BY ep_code ASC LIMIT 1").fetchone()
        if not row and mode == "preview_no_mark":
            row = con.execute("SELECT * FROM dungeon_materials ORDER BY ep_code ASC LIMIT 1").fetchone()
        if not row:
            return {
                "empty": True,
                "bank_db_path": str(BANK_DB),
                "remaining_ready_before": 0,
                "reason": "6 套高质量人生副本原料已全部拍完！可在 config/dungeon_materials.json 增补新选题或选 upstream_arsenal 从上游拉料。",
            }
        mat = json.loads(row["payload_json"])
    finally:
        con.close()

    return {
        "empty": False,
        "source_kind": "dungeon_bank",
        "bank_db_path": str(BANK_DB),
        "remaining_ready_before": ready_count,
        "material": mat,
        "pickup_headline": f"已提取高质量人生副本原料 {mat['ep_code']}《{mat['title']}》（待拍余量 {ready_count} 套）",
    }
