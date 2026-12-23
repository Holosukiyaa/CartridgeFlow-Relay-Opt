#!/usr/bin/env python3
"""CF-Relay-Opt 房间式架构自动化体检工具（融合 Rust 骨架 6 大核心机制，仅用标准库）。

硬红线（阻断）：
1. 三格完整与 FBP 边界门禁：`code/` 严禁跨房引用；`ports/` 跨房走对方大门；词法级拦截越界 `#[path]` 与 `include!`。
2. 连接真实性对账：`ports/` 真实跨房引用必须全部登记在 `ports/room.json`。
3. 0 循环依赖 & 5 层单向依赖（`app -> authoring -> runtime -> spec -> foundation`）。
4. 速读卡体积硬上限：`docs/room.md` <= 600 有效字符且 <= 2,048 字节。
5. 对外接口指纹锁（`tools/doc_baseline.json`）：仅当 `ports/` 对外公开签名或连接变化时强制要求更新 `docs/room.md`
   （去空白归一化哈希，堵死加空格敷衍；纯改内部实现不打扰文档）。
6. 密钥与敏感文件扫描（`sk-` / `ghp_` / `AKIA` / `AIza` / `xox*` / 私钥 / `.env`）。
7. 可选 `--check-map` 校验 `MAP.md` 同步。

黄灯区间（预警，不阻断）：
- 单源码文件 > 1,000 行、目录深度 > 3、全仓门面占比 γ > 25%、体检耗时 > 3s。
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

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))
for _stream in (sys.stdin, sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        try:
            _stream.reconfigure(encoding="utf-8")
        except Exception:
            pass

import rust_surface  # noqa: E402
import secrets_scan  # noqa: E402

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


def load_policy(root: Path) -> dict[str, Any]:
    policy_path = root / "arch.policy.json"
    if policy_path.is_file():
        return json.loads(policy_path.read_text(encoding="utf-8-sig"))
    return {
        "project_name": root.name,
        "roots": load_roots(root),
        "layers": [],
        "room_layers": {},
        "map_file": "MAP.md",
        "baseline_file": BASELINE_REL.as_posix(),
        "hard_gates": {
            "max_doc_bytes": 2048,
            "max_doc_chars": 600,
            "forbid_cycles": True,
            "enforce_layers": True,
            "forbid_escape_macros": True,
            "require_api_doc_lock": True,
            "scan_secrets": True,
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


def doc_compact_hash(doc_file: Path) -> str:
    """对 docs/room.md 去除全部空白字符后哈希，防止末尾加空格/空行敷衍绕过。"""
    if not doc_file.is_file():
        return ""
    text = doc_file.read_text(encoding="utf-8-sig", errors="replace")
    compact = "".join(text.split())
    return hashlib.sha256(compact.encode("utf-8")).hexdigest()[:16]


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


def extract_js_imports(js_path: Path) -> list[Path]:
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


def find_room_cycles(edges: dict[str, set[str]]) -> list[list[str]]:
    state: dict[str, int] = {}
    stack: list[str] = []
    cycles: list[list[str]] = []

    def dfs(u: str) -> None:
        state[u] = 1
        stack.append(u)
        for v in sorted(edges.get(u, ())):
            if v not in edges:
                continue
            if state.get(v) == 1:
                cycles.append(stack[stack.index(v) :] + [v])
            elif v not in state:
                dfs(v)
        stack.pop()
        state[u] = 2

    for node in sorted(edges):
        if node not in state:
            dfs(node)
    return cycles


def read_lock_baseline(root: Path, policy: dict[str, Any]) -> dict[str, dict[str, str]]:
    baseline_path = root / policy.get("baseline_file", BASELINE_REL.as_posix())
    if not baseline_path.is_file():
        return {}
    try:
        raw = json.loads(baseline_path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        return {}
    if not isinstance(raw, dict):
        return {}
    rooms_map = raw.get("rooms") if isinstance(raw.get("rooms"), dict) else raw
    out: dict[str, dict[str, str]] = {}
    for rid, entry in rooms_map.items():
        if isinstance(entry, dict):
            out[str(rid)] = {
                "name": str(entry.get("name", "")),
                "api_sha256": str(entry.get("api_sha256", "")),
                "doc_sha256": str(entry.get("doc_sha256", "")),
            }
    return out


def build_lock_snapshot(rooms: list[dict[str, Any]]) -> dict[str, Any]:
    entries: dict[str, dict[str, str]] = {}
    for r in sorted(rooms, key=lambda x: x["id"]):
        entries[r["id"]] = {
            "name": r["name"],
            "api_sha256": r["api_sha256"],
            "doc_sha256": r["doc_sha256"],
        }
    return {
        "schema_version": 2,
        "mode": "public_api_surface_lock",
        "rooms": entries,
    }


def render_map_md(policy: dict[str, Any], rooms: list[dict[str, Any]]) -> str:
    """生成稳定不抖动的 MAP.md：不写易抖动的行数，只随房间、分层、依赖与公开导出符号变化。"""
    root_labels = policy.get("root_labels") or {}
    layers = policy.get("layers") or []
    room_layers = policy.get("room_layers") or {}
    lines: list[str] = [
        f"# {policy.get('project_name', 'CartridgeFlow-Relay')} · 全景房间地图（MAP）",
        "",
        "> 自动生成（`python -B tools/health_check.py --write-map`），请勿手改。",
        "> AI 第一跳读这里定位房间与对外符号，第二跳读目标房 `ports/room.json` + `docs/room.md`。",
        "> 离线交互亮灯图：`python -B tools/build_viewer_data.py` 后双击打开 `index.html`；规范见 `AGENTS.md`。",
        "",
    ]
    if layers:
        lines.append(f"- **架构分层（严格单向，0 循环依赖）**：`{'` → `'.join(layers)}`")
        lines.append(f"- **房间总数**：`{len(rooms)}` 间")
        lines.append("")

    for root_name in policy["roots"]:
        label = root_labels.get(root_name, root_name)
        group = sorted((r for r in rooms if r["root"] == root_name), key=lambda x: (x["id"], x["rel"]))
        lines.append(f"## `{root_name}/` — {label}（{len(group)} 间房）")
        lines.append("")
        lines.append("| ID | 层级 | 房间 | 路径 | 依赖 | 主要对外接口 | 一句话职责 |")
        lines.append("| :--- | :---: | :--- | :--- | :--- | :--- | :--- |")
        for r in group:
            layer = room_layers.get(r["id"], "-")
            conns = ", ".join(sorted({c["to"] for c in r["meta"].get("connections", [])})) or "-"
            exports = r.get("exports") or []
            if len(exports) > 5:
                shown_ex = ", ".join(f"`{e}`" for e in exports[:5]) + f" 等 {len(exports)} 项"
            elif exports:
                shown_ex = ", ".join(f"`{e}`" for e in exports)
            else:
                shown_ex = "-"
            summary = str(r["meta"].get("summary", "")).replace("|", "\\|").replace("\n", " ")
            lines.append(f"| `{r['id']}` | `{layer}` | {r['name']} | `{r['rel']}` | {conns} | {shown_ex} | {summary} |")
        lines.append("")
    return "\n".join(lines)


def inspect_workspace(root: Path, *, use_git: bool = True, check_map: bool = False) -> dict[str, Any]:
    """执行完整分析，返回结构化报告（供 CLI、sync_loop 与回归测试复用）。"""
    t0 = time.perf_counter()
    policy = load_policy(root)
    hard = policy.get("hard_gates") or {}
    soft = policy.get("soft_gates") or {}
    file_waivers = ((policy.get("waivers") or {}).get("files")) or {}
    layers = [str(x) for x in (policy.get("layers") or [])]
    layer_idx = {name: i for i, name in enumerate(layers)}
    room_layers = {str(k): str(v) for k, v in (policy.get("room_layers") or {}).items()}

    root_names = load_roots(root)
    root_name_set = set(root_names)
    rooms = discover_rooms(root, root_names)
    if not rooms:
        return {
            "ok": False,
            "errors": [f"未在 {root_names} 中发现任何房间。"],
            "warnings": [],
            "rooms": [],
            "metrics": {},
            "policy": policy,
        }

    rel_to_id = {r["rel"]: r["id"] for r in rooms}
    id_to_room = {r["id"]: r for r in rooms}
    id_to_name = {r["id"]: r["name"] for r in rooms}
    rust_mod_map = discover_rust_mod_map(root)

    # 识别每个房间的子房间集合（用于允许 R5 嵌入自己的子房 R5a/R5b 前端资源）
    children_of: dict[str, set[str]] = {r["id"]: set() for r in rooms}
    for r in rooms:
        for other in rooms:
            if other["id"] != r["id"] and other["rel"].startswith(r["rel"] + "/"):
                children_of[r["id"]].add(other["id"])

    errors: list[str] = []
    warnings: list[str] = []
    edges: dict[str, set[str]] = {r["id"]: set() for r in rooms}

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

        # 2. code/ FBP 边界门禁 + token 级越界宏扫描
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
                    targets = extract_js_imports(src)
                elif src.suffix == ".rs":
                    source_txt = src.read_text(encoding="utf-8-sig")
                    targets = rust_surface.extract_rust_crate_refs(source_txt, rust_mod_map)
                    if hard.get("forbid_escape_macros", True):
                        for v in rust_surface.scan_rust_boundary_violations(
                            source_txt, src, rdir, root, rel_to_id, rid, False, set()
                        ):
                            errors.append(f"[{rid} {rname}] {v}")
                for tpath in targets:
                    target_rid = owner_room_for_path(tpath, root, rel_to_id)
                    if target_rid and target_rid != rid:
                        errors.append(
                            f"[{rid} {rname}] 越界引用：{rel_src} "
                            f"直接引用了 [{target_rid} {id_to_name[target_rid]}]，请收口到 ports/"
                        )

        # 3. ports/ 连接真实性对账 + token 级越界宏扫描
        declared_targets = {c["to"] for c in room["meta"].get("connections", []) if isinstance(c, dict) and c.get("to")}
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
                    targets = extract_js_imports(src)
                elif src.suffix == ".rs":
                    source_txt = src.read_text(encoding="utf-8-sig")
                    targets = rust_surface.extract_rust_crate_refs(source_txt, rust_mod_map)
                    if hard.get("forbid_escape_macros", True):
                        for v in rust_surface.scan_rust_boundary_violations(
                            source_txt, src, rdir, root, rel_to_id, rid, True, children_of[rid]
                        ):
                            errors.append(f"[{rid} {rname}] {v}")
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
        declared_calls = {c["to"] for c in room["meta"].get("connections", []) if isinstance(c, dict) and c.get("kind") == "call"}
        if room["meta"].get("status") != "骨架":
            for extra in sorted(declared_calls - actual_targets):
                warnings.append(
                    f"[{rid} {rname}] 声明了调用 [{extra} {id_to_name.get(extra, extra)}]，但 ports/ 未直接引用（若由参数注入可忽略）"
                )

        all_deps = (declared_targets | actual_targets) & set(id_to_room)
        edges[rid] = all_deps

        # 4. 5 层严格单向依赖检查
        if hard.get("enforce_layers", True) and layers:
            my_layer = room_layers.get(rid)
            if my_layer is None:
                warnings.append(f"[{rid} {rname}] 尚未在 arch.policy.json 的 room_layers 中登记所属架构层")
            elif my_layer in layer_idx:
                my_rank = layer_idx[my_layer]
                for dep_id in sorted(all_deps):
                    dep_layer = room_layers.get(dep_id)
                    if dep_layer in layer_idx and layer_idx[dep_layer] < my_rank:
                        errors.append(
                            f"[{rid} {rname}] 反向分层依赖：`{my_layer}` 层不能依赖上游 `{dep_layer}` 层的 "
                            f"[{dep_id} {id_to_name[dep_id]}]（方向：{' -> '.join(layers)}）"
                        )

        if room["depth"] > max_depth:
            warnings.append(f"[{rid} {rname}] 目录深度 {room['depth']}（>{max_depth} 层黄灯）：{room['rel']}")

        # 5. 计算对外公开接口导出与指纹（剥离函数体、私有内容与文档注释）
        exports, api_sha = rust_surface.compute_room_surface(rdir, room["meta"])
        room["exports"] = exports
        room["api_sha256"] = api_sha
        room["doc_sha256"] = doc_compact_hash(doc_file)
        room["code_lines"] = code_lines
        room["ports_lines"] = port_lines
        room["total_lines"] = code_lines + port_lines
        total_code_lines += code_lines
        total_ports_lines += port_lines

    # 6. 房间级循环依赖检测（硬红线）
    if hard.get("forbid_cycles", True):
        for cyc in find_room_cycles(edges):
            errors.append("循环依赖（硬红线禁止）：" + " → ".join(cyc))

    # 7. 对外接口指纹锁：仅接口签名/连接变化时强制要求更新 docs/room.md（去空白防敷衍）
    old_lock = read_lock_baseline(root, policy)
    api_changed_rooms: list[str] = []
    api_changed_no_doc: list[str] = []
    if hard.get("require_api_doc_lock", True):
        if not old_lock:
            warnings.append("尚未建立对外接口指纹锁，请运行：python -B tools/health_check.py --lock --write-map")
        else:
            for r in rooms:
                rid, rname = r["id"], r["name"]
                prev = old_lock.get(rid)
                if not prev or not prev.get("api_sha256"):
                    warnings.append(f"[{rid} {rname}] 尚未登记接口指纹（运行 --lock 写入基线）")
                    continue
                api_changed = prev["api_sha256"] != r["api_sha256"]
                doc_changed = prev["doc_sha256"] != r["doc_sha256"]
                if api_changed:
                    api_changed_rooms.append(rid)
                    if not doc_changed:
                        api_changed_no_doc.append(rid)
                        errors.append(
                            f"[{rid} {rname}] 对外接口签名或连接已变更，但 docs/room.md 未实质更新"
                            f"（改完速读卡后运行 --lock；纯改私有实现不会触发此拦截）"
                        )
                    else:
                        warnings.append(f"[{rid} {rname}] 对外接口与 docs/room.md 均已更新，请运行 --lock 登记新指纹")
                elif doc_changed:
                    warnings.append(f"[{rid} {rname}] docs/room.md 已更新，可运行 --lock 同步基线")

    # 8. MAP.md 同步检查（--check-map 时启用硬红线，用于暂存区门禁）
    rendered_map = render_map_md(policy, rooms)
    if check_map:
        map_path = root / policy.get("map_file", "MAP.md")
        have_map = map_path.read_text(encoding="utf-8-sig").replace("\r\n", "\n") if map_path.is_file() else ""
        if have_map != rendered_map:
            errors.append(
                f"{policy.get('map_file', 'MAP.md')} 已过期：请先运行 python -B tools/health_check.py --write-map 并将其 git add"
            )

    # 9. 全模式密钥扫描
    if hard.get("scan_secrets", True):
        errors.extend(secrets_scan.scan_directory(root, use_git=use_git))

    total_lines = total_code_lines + total_ports_lines
    ports_ratio = (total_ports_lines / total_lines) if total_lines else 0.0
    if total_lines >= 300 and ports_ratio > max_ports_ratio:
        warnings.append(
            f"全仓门面占比 γ = {ports_ratio * 100:.1f}%（>{max_ports_ratio * 100:.0f}% 黄灯），新增功能请优先薄导出减少透传样板"
        )

    elapsed = round(time.perf_counter() - t0, 3)
    if elapsed > max_fast_sec:
        warnings.append(f"体检耗时 {elapsed}s（>{max_fast_sec}s 黄灯），请检查是否扫描了未忽略产物目录")

    return {
        "ok": len(errors) == 0,
        "errors": errors,
        "warnings": warnings,
        "rooms": rooms,
        "rendered_map": rendered_map,
        "api_changed_rooms": sorted(api_changed_rooms),
        "api_changed_no_doc": sorted(api_changed_no_doc),
        "policy": policy,
        "metrics": {
            "room_count": len(rooms),
            "code_lines": total_code_lines,
            "ports_lines": total_ports_lines,
            "total_lines": total_lines,
            "ports_ratio": round(ports_ratio, 4),
            "max_file_lines": max_file_lines_seen,
            "max_file_path": max_file_path_seen,
            "oversized_files": oversized_files,
            "elapsed_sec": elapsed,
        },
    }


def write_lock_baseline(root: Path, policy: dict[str, Any], rooms: list[dict[str, Any]], *, force: bool = False) -> list[str]:
    """登记对外接口与速读卡指纹；若接口变了但文档未实质改动（且未传 --force），拒绝登记。"""
    old_lock = read_lock_baseline(root, policy)
    refused: list[str] = []
    if old_lock and not force:
        for r in rooms:
            prev = old_lock.get(r["id"])
            if prev and prev.get("api_sha256") and prev["api_sha256"] != r["api_sha256"] and prev["doc_sha256"] == r["doc_sha256"]:
                refused.append(
                    f"[{r['id']} {r['name']}] 对外接口变了但 docs/room.md 没实质改动；请先更新速读卡（确不影响说明可加 --force）"
                )
    if refused:
        return refused
    snap = build_lock_snapshot(rooms)
    baseline_path = root / policy.get("baseline_file", BASELINE_REL.as_posix())
    baseline_path.parent.mkdir(parents=True, exist_ok=True)
    baseline_path.write_text(json.dumps(snap, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    return []


def run_check(
    root: Path,
    *,
    record_baseline: bool = False,
    force_lock: bool = False,
    write_map: bool = False,
    check_map: bool = False,
    use_git: bool = True,
    json_out: bool = False,
) -> int:
    rep = inspect_workspace(root, use_git=use_git, check_map=(check_map and not write_map))
    policy = rep["policy"]
    rooms = rep["rooms"]

    if record_baseline and rooms:
        refused = write_lock_baseline(root, policy, rooms, force=force_lock)
        if refused:
            for msg in refused:
                print(f"[拒绝登记] {msg}", file=sys.stderr)
            return 1
        # 重新检查一次，确保刚登记的新基线反映在本次报告中
        rep = inspect_workspace(root, use_git=use_git, check_map=(check_map and not write_map))
        if not json_out:
            print(f"已登记对外接口与速读卡指纹：{policy.get('baseline_file', BASELINE_REL.as_posix())}（共 {len(rooms)} 间房）")

    if write_map and rep["ok"]:
        map_path = root / policy.get("map_file", "MAP.md")
        map_path.write_text(rep["rendered_map"], encoding="utf-8", newline="\n")

    m = rep["metrics"]
    if json_out:
        print(
            json.dumps(
                {
                    "ok": rep["ok"],
                    "errors": rep["errors"],
                    "warnings": rep["warnings"],
                    "api_changed_rooms": rep["api_changed_rooms"],
                    "metrics": m,
                },
                ensure_ascii=False,
                indent=2,
            )
        )
    else:
        print(
            f"=== 施工体检报告（{m.get('room_count', 0)} 间房 · {m.get('total_lines', 0)} 行 · "
            f"γ={m.get('ports_ratio', 0.0) * 100:.1f}% · 最大单文件 {m.get('max_file_lines', 0)} 行 · {m.get('elapsed_sec', 0)}s） ==="
        )
        err_cnt = len(rep["errors"])
        gate_status = "通过" if rep["ok"] else f"发现 {err_cnt} 处阻断项"
        print(f"1. 硬红线门禁（三格/FBP/越界宏/0环/5层/接口锁/速读卡/密钥）：{gate_status}")
        for err in rep["errors"]:
            print(f"   [阻断] {err}")
        print(f"2. 黄灯区间与同步提示：{len(rep['warnings'])} 条")
        for warn in rep["warnings"]:
            print(f"   [提示] {warn}")
        if write_map and rep["ok"]:
            print(f"3. 已刷新稳定全景地图：{policy.get('map_file', 'MAP.md')}")
        print("体检结论：通过。" if rep["ok"] else "体检结论：未通过，请先修复阻断项。", file=sys.stdout if rep["ok"] else sys.stderr)
    return 0 if rep["ok"] else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="CF-Relay-Opt 房间式架构自动化体检工具")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="工程根目录")
    parser.add_argument("--lock", "--record-baseline", dest="record_baseline", action="store_true", help="登记对外接口与速读卡指纹基线")
    parser.add_argument("--force", action="store_true", help="配合 --lock 使用：允许对外接口变但速读卡未变时强制登记")
    parser.add_argument("--write-map", action="store_true", help="刷新根目录稳定 MAP.md 全景地图")
    parser.add_argument("--check-map", action="store_true", help="硬校验 MAP.md 是否最新（用于门禁）")
    parser.add_argument("--no-git", action="store_true", help="扫描目录时不调用 git ls-files（用于暂存区临时快照）")
    parser.add_argument("--json", action="store_true", help="以 JSON 格式输出体检结果")
    args = parser.parse_args(argv)
    return run_check(
        args.root.resolve(),
        record_baseline=args.record_baseline,
        force_lock=args.force,
        write_map=args.write_map,
        check_map=args.check_map,
        use_git=not args.no_git,
        json_out=args.json,
    )


if __name__ == "__main__":
    raise SystemExit(main())
