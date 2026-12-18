"""Room 01 · 从上游 viral-kernel-forge 的 arsenal.db 原料仓按序提取 1 条未消化 2D C2V 原料。"""

from __future__ import annotations

import hashlib
import os
import sqlite3
import time
from pathlib import Path
from typing import Any

ROOT_DIR = Path(__file__).resolve().parent.parent


def resolve_arsenal_db_path() -> Path:
    env_p = (os.environ.get("CF_ARSENAL_DB") or "").strip()
    if env_p and Path(env_p).is_file():
        return Path(env_p)
    local_app = Path(os.environ.get("LOCALAPPDATA") or "C:/Users/Holo/AppData/Local")
    candidates = [
        ROOT_DIR.parent / "viral-kernel-forge" / "data" / "arsenal.db",
        local_app / "Temp" / "cf-relay-opt-live" / "author-desk" / "cards" / "viral-kernel-forge" / "data" / "arsenal.db",
        Path(r"C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt\examples\packages\viral-kernel-forge\data\arsenal.db"),
    ]
    for c in candidates:
        if c.is_file():
            return c
    return candidates[0]


def pickup_c2v_feedstock(
    pick_mode: str = "next_ready",
    seed_override: str = "",
) -> dict[str, Any]:
    """步骤 01：直连上游 arsenal.db，提取 1 条未消化的 2D C2V 动画原料并带出母版配方。"""
    mode = (pick_mode or "next_ready").strip().lower()
    override = (seed_override or "").strip()

    if mode == "custom_only" and override:
        uid = hashlib.sha256(f"custom:{override}:{int(time.time())}".encode("utf-8")).hexdigest()[:16]
        return {
            "empty": False,
            "arsenal_db_path": str(resolve_arsenal_db_path()),
            "from_warehouse": False,
            "remaining_ready_before": 0,
            "seed": {
                "seed_id": uid,
                "kernel_id": 0,
                "track_name": "自填 C2V 选题",
                "recommended_pipeline": "2D C2V 程序化模拟/图解动画",
                "seed_title": override[:60],
                "opening_hook": f"为什么{override[:36]}？这背后有一套可以计算的数学规律。",
                "core_mechanism": override,
                "twist_payoff": "看清系统规则之后，最优解和直觉往往完全相反。",
                "ready_input_prompt": override,
                "parent_title": "自定义选题",
                "parent_origin_url": "",
                "writer_system_prompt": "",
            },
            "pickup_headline": f"自定义选题直通：《{override[:36]}》",
        }

    db_path = resolve_arsenal_db_path()
    if not db_path.is_file():
        raise RuntimeError(f"未找到上游原料仓 arsenal.db（期望路径：{db_path}），请先运行上游爆款拆解卡带积累原料。")

    con = sqlite3.connect(str(db_path), timeout=10)
    con.row_factory = sqlite3.Row
    try:
        # 优先筛选 2D C2V 原料（排除纯 Flow AI 视频原料）
        c2v_filter = "(recommended_pipeline LIKE '%C2V%' OR recommended_pipeline LIKE '%代码%' OR recommended_pipeline LIKE '%动画%')"
        ready_count = int(
            con.execute(f"SELECT COUNT(*) FROM feedstock_items WHERE status = 'ready' AND {c2v_filter}").fetchone()[0]
        )

        row = None
        if override:
            row = con.execute("SELECT * FROM feedstock_items WHERE seed_id = ? LIMIT 1", (override,)).fetchone()
            if not row:
                row = con.execute(
                    "SELECT * FROM feedstock_items WHERE seed_title LIKE ? ORDER BY created_at ASC LIMIT 1",
                    (f"%{override}%",),
                ).fetchone()

        if row is None:
            # 优先拿 status='ready' 且包含 2D C2V 的最老一条（按入仓顺序 FIFO 消料，如囚徒困境首条）
            row = con.execute(
                f"SELECT * FROM feedstock_items WHERE status = 'ready' AND {c2v_filter} ORDER BY kernel_id ASC, rowid ASC LIMIT 1"
            ).fetchone()

        if row is None and mode == "preview_no_mark":
            row = con.execute(
                f"SELECT * FROM feedstock_items WHERE {c2v_filter} ORDER BY kernel_id ASC, rowid ASC LIMIT 1"
            ).fetchone()

        if row is None:
            return {
                "empty": True,
                "arsenal_db_path": str(db_path),
                "remaining_ready_before": 0,
                "reason": "上游原料仓内所有 2D C2V 原料均已消化完毕！请先运行上游『爆款作品选题与C2V做法逆向复刻厂』补货，或填写自定义选题。",
            }

        k_row = con.execute("SELECT * FROM viral_kernels WHERE id = ? LIMIT 1", (row["kernel_id"],)).fetchone()
        seed_dict = {
            "seed_id": str(row["seed_id"]),
            "kernel_id": int(row["kernel_id"]),
            "track_id": str(row["track_id"]),
            "track_name": str(row["track_name"]),
            "recommended_pipeline": str(row["recommended_pipeline"]),
            "seed_title": str(row["seed_title"]),
            "opening_hook": str(row["opening_hook"]),
            "core_mechanism": str(row["core_mechanism"]),
            "twist_payoff": str(row["twist_payoff"]),
            "ready_input_prompt": str(row["ready_input_prompt"]),
            "status_before": str(row["status"]),
            "parent_title": str(k_row["zh_title"]) if k_row else "",
            "parent_origin_url": str(k_row["origin_url"]) if k_row else "",
            "writer_system_prompt": str(k_row["writer_system_prompt"]) if k_row else "",
        }
    finally:
        con.close()

    return {
        "empty": False,
        "arsenal_db_path": str(db_path),
        "from_warehouse": True,
        "remaining_ready_before": ready_count,
        "seed": seed_dict,
        "pickup_headline": (
            f"已从原料仓提取 2D C2V 原料 #{seed_dict['seed_id'][:8]}：《{seed_dict['seed_title']}》"
            f"（待消化库存 {ready_count} 条）"
        ),
    }
