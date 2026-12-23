#!/usr/bin/env python3
"""CF-Relay-Opt 通用房间式施工框架自动化体检工具（7 项架构适应度标准 + MAP.md 生成器，仅用标准库）。

3 条硬红线（阻断）：
1. 三格完整与 FBP 边界门禁：`code/` 下严禁跨房 import / `use crate::...`；`ports/` 跨房必须走对方 `ports/`。
2. 连接真实性对账：解析 `ports/` 下的真实跨房引用，确保全部登记在 `ports/room.json`。
3. 速读卡体积硬上限：`docs/room.md` 按有效字符（<= 600）与字节（<= 2048 B）双卡，堵死超长段落。

4 条黄灯区间（预警，不阻断）：
4. 单源码文件体量：`code/` 与 `ports/` 内单文件超过 1,000 行亮黄灯（推荐 300~700 行甜区）。
5. 目录深度：超过 `arch.policy.json` 的 `max_depth`（默认 3）亮黄灯。
6. 全仓门面/胶水占比 `γ`：`ports/` 代码占比超过阈值（默认 25%）亮黄灯提醒精简薄导出。
7. 体检耗时 `t_gate` 与文档防过期基线（`tools/doc_baseline.json`）。
"""
from __future__ import annotations

import argparse
import ast
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys
import time
from typing import Any

for _stream in (sys.stdin, sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        try:
            _stream.reconfigure(encoding="utf-8")
        except Exception:
            pass

CONTENT_DIRS = ("ports", "code", "docs")
BASELINE_REL = Path("tools") / "doc_baseline.json"
CODE_EXTS = (".py", ".js", ".mjs", ".ts", ".tsx", ".jsx", ".rs")
COUNT_EXTS = (".py", ".js", ".mjs", ".ts", ".tsx", ".jsx", ".rs", ".css", ".html")
JS_EXTS = (".js", ".mjs", ".ts", ".tsx", ".jsx")
IGNORE_DIRS = {"__pycache__", "node_modules", "target", ".git", "dist", "build"}

JS_IMPORT_RE = re.compile(
    r"""(?:import\s+(?:[\s\S]*?\s+from\s+)?|export\s+[\s\S]*?\s+from\s+|require\s*\(\s*)["'](\.[^"']+)["']"""
)
RUST_PATH_MOD_RE = re.compile(
    r"""#\[path\s*=\s*"([^"]+)"\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z0-9_]+)\s*;"""
)
RUST_CRATE_USE_RE = re.compile(r"""\bcrate::([A-Za-z0-9_]+)(?:::([A-Za-z0-9_]+))?""")


def load_policy(root: Path) -> dict[str, Any]:
    policy_path = root / "arch.policy.json"
    if policy_path.is_file():
        return json.loads(policy_path.read_text(encoding="utf-8-sig"))
    return {
        "project_name": root.name,
        "roots": load_roots(root),
        "map_file": "MAP.md",
        "baseline_file": BASELINE_REL.as_posix(),
        "hard_gates": {
            "max_doc_bytes": 2048,
            "max_doc_chars": 600,
        },
        "soft_gates": {
            "sweet_spot_min": 300,
            "sweet_spot_max": 700,
            "max_file_lines_warn": 1000,
            "max_depth": 3,
            "max_ports_ratio_warn": 0.25,
            "max_fast_gate_seconds": 3.0,
        },
        "waivers": {"files": {}, "rooms": {}},
    }


def load_roots(root: Path) -> list[str]:
    cfg_path = root / "project.config.json"
    if not cfg_path.is_file():
        raise RuntimeError(f"缺少 project.config.json：{cfg_path}")
    cfg = json.loads(cfg_path.read_text(encoding="utf-8-sig"))
    roots = cfg.get("roots")
    if not isinstance(roots, list) or not roots:
        raise RuntimeError("project.config.json 中 roots 必须为非空数组")
    return [str(r) for r in roots]


def count_lines(path: Path) -> int:
    try:
        return len(path.read_text(encoding="utf-8-sig").splitlines())
    except (OSError, UnicodeDecodeError):
        return 0


def sha256_dir(directory: Path, exts: tuple[str, ...]) -> str:
    h = hashlib.sha256()
    if not directory.is_dir():
        return h.hexdigest()
    for path in sorted(directory.rglob("*")):
        if any(p in IGNORE_DIRS for p in path.parts) or not path.is_file():
            continue
        if path.suffix.lower() not in exts:
            continue
        rel = path.relative_to(directory).as_posix()
        h.update(rel.encode("utf-8"))
        h.update(b"\0")
        h.update(path.read_bytes())
        h.update(b"\0")
    return h.hexdigest()


def discover_rooms(root: Path, root_names: list[str]) -> list[dict[str, Any]]:
    rooms: list[dict[str, Any]] = []
    for top in root_names:
        base = root / top
        if not base.is_dir():
            continue
        for meta_path in sorted(base.rglob("ports/room.json")):
            if any(p in IGNORE_DIRS for p in meta_path.parts):
                continue
            room_dir = meta_path.parents[1]
            meta = json.loads(meta_path.read_text(encoding="utf-8-sig"))
            rel = room_dir.relative_to(root).as_posix()
            rooms.append({
                "id": meta["id"],
                "name": meta["name"],
                "root": top,
                "dir": room_dir,
                "rel": rel,
                "depth": len(rel.split("/")),
                "meta": meta,
            })
    return rooms


def owner_room_for_path(path: Path, root: Path, rel_to_id: dict[str, str]) -> str | None:
    try:
        rel_parts = path.resolve().relative_to(root.resolve()).parts
    except ValueError:
        return None
    for i in range(len(rel_parts), 0, -1):
        candidate = "/".join(rel_parts[:i])
        if candidate in rel_to_id:
            return rel_to_id[candidate]
    return None


def discover_rust_mod_map(root: Path) -> dict[str, Path]:
    """从 src/lib.rs 读取 #[path = "..."] pub mod <name>; 建立 Rust 模块名 -> 真实文件路径映射。"""
    lib_rs = root / "src" / "lib.rs"
    mod_map: dict[str, Path] = {}
    if not lib_rs.is_file():
        return mod_map
    text = lib_rs.read_text(encoding="utf-8-sig")
    for m in RUST_PATH_MOD_RE.finditer(text):
        rel_path, mod_name = m.group(1), m.group(2)
        target = (lib_rs.parent / rel_path).resolve()
        if target.is_file():
            mod_map[mod_name] = target
    return mod_map


def strip_rust_comments_and_tests(source: str) -> str:
    """去掉 Rust 注释、字符串字面量与 #[cfg(test)] 块，避免测试或注释误报跨房引用。"""
    cleaned = re.sub(r"//[^\n]*|/\*[\s\S]*?\*/", " ", source)
    cleaned = re.sub(r'"(?:\\.|[^"\\])*"', '""', cleaned)
    out: list[str] = []
    i = 0
    n = len(cleaned)
    marker = "#[cfg(test)]"
    while i < n:
        pos = cleaned.find(marker, i)
        if pos == -1:
            out.append(cleaned[i:])
            break
        out.append(cleaned[i:pos])
        j = pos + len(marker)
        brace = cleaned.find("{", j)
        semi = cleaned.find(";", j)
        if semi != -1 and (brace == -1 or semi < brace):
            i = semi + 1
            continue
        if brace == -1:
            break
        depth = 0
        k = brace
        while k < n:
            ch = cleaned[k]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    k += 1
                    break
            k += 1
        i = k
    return "".join(out)


def extract_rust_imports(rs_path: Path, mod_map: dict[str, Path]) -> list[Path]:
    source = strip_rust_comments_and_tests(rs_path.read_text(encoding="utf-8-sig"))
    targets: list[Path] = []
    seen: set[Path] = set()
    for m in RUST_CRATE_USE_RE.finditer(source):
        mod_name = m.group(1)
        if mod_name in mod_map and mod_map[mod_name] not in seen:
            seen.add(mod_map[mod_name])
            targets.append(mod_map[mod_name])
    idx = 0
    while True:
        pos = source.find("crate::{", idx)
        if pos == -1:
            break
        depth = 0
        start = pos + len("crate::{")
        end = start
        buf: list[str] = []
        for i in range(start, len(source)):
            ch = source[i]
            if ch == "{":
                depth += 1
            elif ch == "}":
                if depth == 0:
                    end = i
                    break
                depth -= 1
            elif depth == 0:
                buf.append(ch)
        for item in "".join(buf).split(","):
            head = item.strip().split("::", 1)[0].split(" as ", 1)[0].strip()
            if head in mod_map and mod_map[head] not in seen:
                seen.add(mod_map[head])
                targets.append(mod_map[head])
        idx = end + 1
    return targets


def extract_python_imports(py_path: Path, root: Path, root_names: set[str]) -> tuple[list[Path], list[str]]:
    source = py_path.read_text(encoding="utf-8-sig")
    tree = ast.parse(source, filename=str(py_path))
    rel = py_path.relative_to(root)
    pkg = ".".join(rel.parts[:-1])
    resolved_targets: list[Path] = []
    forbidden_calls: list[str] = []

    for node in ast.walk(tree):
        names: list[str] = []
        if isinstance(node, ast.Import):
            names = [alias.name for alias in node.names]
        elif isinstance(node, ast.ImportFrom):
            raw = "." * node.level + (node.module or "")
            try:
                resolved = importlib.util.resolve_name(raw, pkg) if node.level else raw
            except ValueError:
                resolved = raw
            names = [resolved]
        elif isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
            if node.func.id in {"eval", "exec", "__import__"}:
                forbidden_calls.append(f"{rel.as_posix()}:{node.lineno} 调用了 {node.func.id}()")

        for target in names:
            if target.split(".")[0] not in root_names:
                continue
            cand = root.joinpath(*target.split(".")).with_suffix(".py")
            if not cand.is_file():
                cand = root.joinpath(*target.split("."), "__init__.py")
            if cand.is_file():
                resolved_targets.append(cand)
    return resolved_targets, forbidden_calls


def extract_js_imports(js_path: Path, root: Path) -> list[Path]:
    source = js_path.read_text(encoding="utf-8-sig")
    targets: list[Path] = []
    for match in JS_IMPORT_RE.finditer(source):
        spec = match.group(1)
        base = (js_path.parent / spec).resolve()
        if base.is_file():
            targets.append(base)
            continue
        for ext in JS_EXTS:
            cand = Path(str(base) + ext)
            if cand.is_file():
                targets.append(cand)
                break
            idx = base / ("index" + ext)
            if idx.is_file():
                targets.append(idx)
                break
    return targets


def sha256_dirs(directories: list[tuple[str, Path]], exts: tuple[str, ...]) -> str:
    h = hashlib.sha256()
    for label, directory in directories:
        if not directory.is_dir():
            continue
        for path in sorted(directory.rglob("*")):
            if any(p in IGNORE_DIRS for p in path.parts) or not path.is_file():
                continue
            if path.suffix.lower() not in exts:
                continue
            rel = f"{label}/{path.relative_to(directory).as_posix()}"
            h.update(rel.encode("utf-8"))
            h.update(b"\0")
            h.update(path.read_bytes())
            h.update(b"\0")
    return h.hexdigest()


def build_baseline(rooms: list[dict[str, Any]]) -> dict[str, dict[str, str]]:
    snap: dict[str, dict[str, str]] = {}
    for room in rooms:
        snap[room["id"]] = {
            "name": room["name"],
            "code_sha256": sha256_dirs(
                [("code", room["dir"] / "code"), ("ports", room["dir"] / "ports")],
                CODE_EXTS,
            ),
            "docs_sha256": sha256_dir(room["dir"] / "docs", (".md",)),
        }
    return snap


def render_map_md(policy: dict[str, Any], rooms: list[dict[str, Any]], metrics: dict[str, Any]) -> str:
    root_labels = policy.get("root_labels") or {}
    soft = policy.get("soft_gates") or {}
    lines: list[str] = [
        f"# {policy.get('project_name', 'CartridgeFlow-Relay')} · 全景房间地图（MAP）",
        "",
        "> 自动生成（`python -B tools/health_check.py --write-map`），供 AI 第一跳快速定位。请勿手工编辑。",
        "> 离线交互全景图：`python -B tools/build_viewer_data.py` 后双击打开 `index.html`；AI 协作规程见 `AGENTS.md`。",
        "",
        f"- **总规模**：`{metrics['room_count']}` 间房 ｜ `{metrics['total_lines']}` 行（`code/` `{metrics['code_lines']}` 行 + `ports/` `{metrics['ports_lines']}` 行，门面占比 `γ = {metrics['ports_ratio'] * 100:.1f}%`）",
        f"- **单文件健康度**：最大单文件 `{metrics['max_file_lines']}` 行（`{metrics['max_file_path']}`）｜ 超过 `{soft.get('max_file_lines_warn', 1000)}` 行文件数：`{metrics['oversized_files']}`",
        "",
    ]
    for root_name in policy["roots"]:
        label = root_labels.get(root_name, root_name)
        group = [r for r in rooms if r["root"] == root_name]
        lines.append(f"## `{root_name}/` — {label}（{len(group)} 间房）")
        lines.append("")
        lines.append("| ID | 房间 | 路径 | 行数 (code/ports) | 依赖 | 一句话职责 |")
        lines.append("| :--- | :--- | :--- | :---: | :--- | :--- |")
        for r in group:
            conns = ", ".join(sorted({c["to"] for c in r["meta"].get("connections", [])})) or "-"
            summary = str(r["meta"].get("summary", "")).replace("|", "\\|").replace("\n", " ")
            stat = f"{r['total_lines']} ({r['code_lines']}/{r['ports_lines']})"
            lines.append(f"| `{r['id']}` | {r['name']} | `{r['rel']}` | {stat} | {conns} | {summary} |")
        lines.append("")
    return "\n".join(lines)


def run_check(
    root: Path,
    *,
    record_baseline: bool = False,
    write_map: bool = False,
    json_out: bool = False,
) -> int:
    t0 = time.perf_counter()
    policy = load_policy(root)
    hard = policy.get("hard_gates") or {}
    soft = policy.get("soft_gates") or {}
    file_waivers = ((policy.get("waivers") or {}).get("files")) or {}

    root_names = load_roots(root)
    root_name_set = set(root_names)
    rooms = discover_rooms(root, root_names)
    if not rooms:
        print(f"未在 {root_names} 中发现任何房间。", file=sys.stderr)
        return 1

    rel_to_id = {r["rel"]: r["id"] for r in rooms}
    id_to_name = {r["id"]: r["name"] for r in rooms}
    rust_mod_map = discover_rust_mod_map(root)
    errors: list[str] = []
    warnings: list[str] = []

    max_doc_bytes = int(hard.get("max_doc_bytes", 2048))
    max_doc_chars = int(hard.get("max_doc_chars", 600))
    max_file_lines = int(soft.get("max_file_lines_warn", 1000))
    max_depth = int(soft.get("max_depth", 3))
    max_ports_ratio = float(soft.get("max_ports_ratio_warn", 0.25))
    max_fast_sec = float(soft.get("max_fast_gate_seconds", 3.0))

    total_code_lines = 0
    total_ports_lines = 0
    max_file_lines_seen = 0
    max_file_path_seen = "-"
    oversized_files = 0

    for room in rooms:
        rdir: Path = room["dir"]
        rid, rname = room["id"], room["name"]

        # 1. 三格完整 + 拆分依据 + 速读卡字数/字节硬上限
        for part in CONTENT_DIRS:
            if not (rdir / part).is_dir():
                errors.append(f"[{rid} {rname}] 缺少分区目录：{part}/")
        doc_file = rdir / "docs" / "room.md"
        if not doc_file.is_file():
            errors.append(f"[{rid} {rname}] 缺少：docs/room.md")
        else:
            raw_bytes = doc_file.read_bytes()
            doc_text = raw_bytes.decode("utf-8-sig", errors="replace").strip()
            doc_chars = len(re.sub(r"\s+", "", doc_text))
            if not doc_text:
                errors.append(f"[{rid} {rname}] 空白：docs/room.md")
            elif len(raw_bytes) > max_doc_bytes or doc_chars > max_doc_chars:
                errors.append(
                    f"[{rid} {rname}] docs/room.md 超出速读卡硬上限（当前 {doc_chars} 字 / {len(raw_bytes)} B，"
                    f"要求 <= {max_doc_chars} 字且 <= {max_doc_bytes} B），请精简为速读卡"
                )
        if not isinstance(room["meta"].get("division"), dict) or not room["meta"]["division"]:
            warnings.append(f"[{rid} {rname}] ports/room.json 未填写 division 拆分依据")

        # 2. FBP 边界门禁：code/ 严禁跨房引用 + 单文件行数统计
        code_lines = 0
        code_dir = rdir / "code"
        if code_dir.is_dir():
            for src in sorted(code_dir.rglob("*")):
                if any(p in IGNORE_DIRS for p in src.parts) or not src.is_file():
                    continue
                rel_src = src.relative_to(root).as_posix()
                if src.suffix.lower() in COUNT_EXTS:
                    n = count_lines(src)
                    code_lines += n
                    if n > max_file_lines_seen:
                        max_file_lines_seen = n
                        max_file_path_seen = rel_src
                    if n > max_file_lines and rel_src not in file_waivers:
                        oversized_files += 1
                        warnings.append(
                            f"[{rid} {rname}] {rel_src} 已达 {n} 行（>{max_file_lines} 行黄灯，建议在房内按职责拆分子模块）"
                        )
                targets: list[Path] = []
                if src.suffix == ".py":
                    targets, bad_calls = extract_python_imports(src, root, root_name_set)
                    errors.extend(bad_calls)
                elif src.suffix in JS_EXTS:
                    targets = extract_js_imports(src, root)
                elif src.suffix == ".rs":
                    targets = extract_rust_imports(src, rust_mod_map)
                for tpath in targets:
                    target_rid = owner_room_for_path(tpath, root, rel_to_id)
                    if target_rid and target_rid != rid:
                        errors.append(
                            f"[{rid} {rname}] 越界引用：{rel_src} "
                            f"直接引用了 [{target_rid} {id_to_name[target_rid]}]，请收口到 ports/"
                        )

        # 3. 连接真实性对账：ports/ 真实引用 vs room.json 声明 + 单文件行数统计
        declared_targets = {c["to"] for c in room["meta"].get("connections", [])}
        actual_targets: set[str] = set()
        port_lines = 0
        conn_dir = rdir / "ports"
        if conn_dir.is_dir():
            for src in sorted(conn_dir.rglob("*")):
                if any(p in IGNORE_DIRS for p in src.parts) or not src.is_file():
                    continue
                rel_src = src.relative_to(root).as_posix()
                if src.suffix.lower() in COUNT_EXTS:
                    n = count_lines(src)
                    port_lines += n
                    if n > max_file_lines_seen:
                        max_file_lines_seen = n
                        max_file_path_seen = rel_src
                    if n > max_file_lines and rel_src not in file_waivers:
                        oversized_files += 1
                        warnings.append(
                            f"[{rid} {rname}] {rel_src} 已达 {n} 行（>{max_file_lines} 行黄灯，建议拆薄门面）"
                        )
                if src.stem in {"self_test", "test"}:
                    continue
                targets = []
                if src.suffix == ".py":
                    targets, bad_calls = extract_python_imports(src, root, root_name_set)
                    errors.extend(bad_calls)
                elif src.suffix in JS_EXTS:
                    targets = extract_js_imports(src, root)
                elif src.suffix == ".rs":
                    targets = extract_rust_imports(src, rust_mod_map)
                for tpath in targets:
                    target_rid = owner_room_for_path(tpath, root, rel_to_id)
                    if target_rid and target_rid != rid:
                        actual_targets.add(target_rid)
                        if "ports" not in tpath.resolve().relative_to(root.resolve()).parts:
                            errors.append(
                                f"[{rid} {rname}] 绕过大门：{rel_src} "
                                f"直接引用了 {tpath.resolve().relative_to(root.resolve()).as_posix()}（应通过对方 ports/ 导入）"
                            )

        for missing in sorted(actual_targets - declared_targets):
            errors.append(
                f"[{rid} {rname}] 连接漏报：ports 层代码引用了 [{missing} {id_to_name[missing]}]，但 ports/room.json 未声明"
            )
        declared_calls = {c["to"] for c in room["meta"].get("connections", []) if c.get("kind") == "call"}
        if room["meta"].get("status") != "骨架":
            for extra in sorted(declared_calls - actual_targets):
                warnings.append(
                    f"[{rid} {rname}] 声明了调用 [{extra} {id_to_name.get(extra, extra)}]，但 ports/ 未直接引用（若由参数注入可忽略）"
                )

        if room["depth"] > max_depth:
            warnings.append(f"[{rid} {rname}] 目录深度 {room['depth']}（>{max_depth} 层黄灯）：{room['rel']}")

        room["code_lines"] = code_lines
        room["ports_lines"] = port_lines
        room["total_lines"] = code_lines + port_lines
        total_code_lines += code_lines
        total_ports_lines += port_lines

    total_lines = total_code_lines + total_ports_lines
    ports_ratio = (total_ports_lines / total_lines) if total_lines else 0.0
    if total_lines >= 300 and ports_ratio > max_ports_ratio:
        warnings.append(
            f"全仓门面占比 γ = {ports_ratio * 100:.1f}%（>{max_ports_ratio * 100:.0f}% 黄灯），新增功能请优先薄导出减少透传样板"
        )

    # 4. 文档防过期基线
    current_snap = build_baseline(rooms)
    baseline_path = root / BASELINE_REL
    if record_baseline:
        baseline_path.parent.mkdir(parents=True, exist_ok=True)
        baseline_path.write_text(json.dumps(current_snap, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        if not json_out:
            print(f"已写入文档基线：{baseline_path.relative_to(root).as_posix()}（共 {len(current_snap)} 间房）")
    elif baseline_path.is_file():
        old_snap = json.loads(baseline_path.read_text(encoding="utf-8-sig"))
        for rid, cur in current_snap.items():
            prev = old_snap.get(rid)
            if not prev:
                warnings.append(f"[{rid} {cur['name']}] 新增房间，尚未纳入文档基线（可运行 --record-baseline 更新）")
            elif prev["code_sha256"] != cur["code_sha256"] and prev["docs_sha256"] == cur["docs_sha256"]:
                warnings.append(f"[{rid} {cur['name']}] 代码已改动，但 docs/room.md 未更新，请检查说明是否过期")
    else:
        warnings.append("尚未建立文档防过期基线，可运行：python -B tools/health_check.py --record-baseline")

    metrics = {
        "room_count": len(rooms),
        "code_lines": total_code_lines,
        "ports_lines": total_ports_lines,
        "total_lines": total_lines,
        "ports_ratio": round(ports_ratio, 4),
        "max_file_lines": max_file_lines_seen,
        "max_file_path": max_file_path_seen,
        "oversized_files": oversized_files,
    }

    if write_map and not errors:
        map_path = root / policy.get("map_file", "MAP.md")
        map_path.write_text(render_map_md(policy, rooms, metrics), encoding="utf-8", newline="\n")

    elapsed = round(time.perf_counter() - t0, 3)
    metrics["elapsed_sec"] = elapsed
    if elapsed > max_fast_sec:
        warnings.append(f"体检耗时 {elapsed}s（>{max_fast_sec}s 黄灯），请检查是否扫描了未忽略产物目录")

    if json_out:
        print(json.dumps({"ok": not errors, "errors": errors, "warnings": warnings, "metrics": metrics}, ensure_ascii=False, indent=2))
    else:
        print(
            f"=== 施工体检报告（{len(rooms)} 间房 · {total_lines} 行 · γ={ports_ratio * 100:.1f}% · "
            f"最大单文件 {max_file_lines_seen} 行 · {elapsed}s） ==="
        )
        print(f"1. 硬红线门禁（三格/FBP/对账/速读卡上限）：{'通过' if not errors else f'发现 {len(errors)} 处阻断项'}")
        for err in errors:
            print(f"   [阻断] {err}")
        print(f"2. 黄灯区间与说明保鲜提示：{len(warnings)} 条")
        for warn in warnings:
            print(f"   [提示] {warn}")
        if write_map and not errors:
            print(f"3. 已刷新轻量全景地图：{policy.get('map_file', 'MAP.md')}")
        if not errors:
            print("体检结论：通过。")
        else:
            print("体检结论：未通过，请先修复阻断项。", file=sys.stderr)
    return 0 if not errors else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="通用房间式施工框架自动化体检工具（7 项架构适应度标准）")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="工程根目录")
    parser.add_argument("--record-baseline", action="store_true", help="记录当前代码与说明哈希基线")
    parser.add_argument("--write-map", action="store_true", help="刷新根目录轻量 MAP.md 全景地图")
    parser.add_argument("--json", action="store_true", help="以 JSON 格式输出体检结果")
    args = parser.parse_args(argv)
    return run_check(
        args.root.resolve(),
        record_baseline=args.record_baseline,
        write_map=args.write_map,
        json_out=args.json,
    )


if __name__ == "__main__":
    raise SystemExit(main())
