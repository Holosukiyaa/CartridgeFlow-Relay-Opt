#!/usr/bin/env python3
"""通用房间式工程浏览数据生成器（仅用标准库）。

读取根目录 `project.config.json`，扫描配置中声明的顶层模块及其任意层子房间，
连同 `traces/*/trace.json` 一起打包成离线可直接打开的 `viewer/project_data.js`。
"""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from typing import Any

STATUSES = ("骨架", "已填示例", "组合")
CONTENT_DIRS = {"connections": "ports", "code": "code", "docs": "docs"}
RESERVED_DIRS = set(CONTENT_DIRS.values()) | {"__pycache__", ".git", ".pytest_cache", "node_modules"}
CODE_SUFFIXES = (".py", ".js", ".mjs", ".ts", ".tsx", ".jsx", ".go", ".rs", ".java", ".c", ".cpp", ".h", ".html", ".css")


class ProjectError(Exception):
    """工程配置或元数据有误，不会覆盖旧的浏览数据。"""


def relative(path: Path, root: Path) -> str:
    return path.relative_to(root).as_posix()


def read_text(path: Path) -> str:
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return stream.read()


def load_config(root: Path) -> dict[str, Any]:
    cfg_path = root / "project.config.json"
    if not cfg_path.is_file():
        raise ProjectError(f"缺少项目配置文件：{cfg_path}")
    try:
        cfg = json.loads(read_text(cfg_path))
    except (OSError, ValueError) as exc:
        raise ProjectError(f"project.config.json 读取失败：{exc}") from exc
    if not isinstance(cfg, dict) or not isinstance(cfg.get("roots"), list) or not cfg["roots"]:
        raise ProjectError("project.config.json 必须包含非空的 roots 字符串数组")
    return cfg


def require_text(value: Any, label: str, errors: list[str], *, allow_empty: bool = False) -> None:
    if not isinstance(value, str) or (not allow_empty and not value.strip()):
        errors.append(f"{label} 必须是{'可为空的' if allow_empty else '非空'}字符串")


def validate_metadata(raw: Any, label: str, errors: list[str]) -> bool:
    before = len(errors)
    if not isinstance(raw, dict):
        errors.append(f"{label} 顶层必须为 JSON 对象")
        return False
    for key in ("id", "name", "summary"):
        require_text(raw.get(key), f"{label}.{key}", errors)
    if raw.get("status") not in STATUSES:
        errors.append(f"{label}.status 必须是：{' / '.join(STATUSES)}")
    for key in ("inputs", "outputs"):
        items = raw.get(key)
        if not isinstance(items, list):
            errors.append(f"{label}.{key} 必须是字符串数组")
        else:
            for index, value in enumerate(items):
                require_text(value, f"{label}.{key}[{index}]", errors)
    for key, fields in (("connections", ("to", "what", "when")), ("sources", ("path", "symbol", "meaning"))):
        items = raw.get(key, [] if key == "sources" else None)
        if not isinstance(items, list):
            errors.append(f"{label}.{key} 必须是对象数组")
            continue
        for index, item in enumerate(items):
            prefix = f"{label}.{key}[{index}]"
            if not isinstance(item, dict):
                errors.append(f"{prefix} 必须是对象")
                continue
            for field in fields:
                require_text(item.get(field), f"{prefix}.{field}", errors,
                             allow_empty=(key == "sources" and field == "symbol"))
            if key == "connections" and "kind" in item and item["kind"] not in ("call", "data"):
                errors.append(f"{prefix}.kind 只允许 call / data")
    if "division" in raw and not isinstance(raw["division"], dict):
        errors.append(f"{label}.division 必须是对象")
    return len(errors) == before


def file_priority(file: dict[str, str], kind: str) -> tuple:
    name = Path(file["name"]).name
    empty = not file["text"].strip()
    is_init = name == "__init__.py"
    preferred = (
        (kind == "docs" and name == "room.md")
        or (kind == "code" and name.startswith("impl."))
        or (kind == "connections" and name.startswith("entry."))
    )
    readable = (kind == "docs" and name.endswith(".md")) or (kind in ("code", "connections") and name.endswith(CODE_SUFFIXES))
    return empty, is_init, not preferred, not readable, file["name"]


def collect_files(room_dir: Path, root: Path, warnings: list[str]) -> dict[str, list[dict[str, str]]]:
    result: dict[str, list[dict[str, str]]] = {key: [] for key in CONTENT_DIRS}
    for key, dirname in CONTENT_DIRS.items():
        directory = room_dir / dirname
        if directory.is_symlink() or not directory.is_dir():
            continue
        for current, dirs, names in os.walk(directory, followlinks=False):
            current_path = Path(current)
            dirs[:] = sorted(name for name in dirs if not name.startswith(".")
                             and name not in RESERVED_DIRS and not (current_path / name).is_symlink())
            for name in sorted(names):
                path = current_path / name
                if path.is_symlink() or name.startswith(".") or name.endswith((".pyc", ".pyo")):
                    continue
                try:
                    content = read_text(path)
                except UnicodeDecodeError:
                    warnings.append(f"跳过非 UTF-8 文件：{relative(path, root)}")
                    continue
                except OSError as exc:
                    raise ProjectError(f"无法读取 {relative(path, root)}：{exc}") from exc
                if "\x00" in content:
                    warnings.append(f"跳过二进制文件：{relative(path, root)}")
                    continue
                result[key].append({"name": path.relative_to(directory).as_posix(),
                                    "path": relative(path, root), "text": content})
        result[key].sort(key=lambda file: file_priority(file, key))
    return result


def build_project(root: Path) -> dict[str, Any]:
    root = root.resolve()
    if not root.is_dir():
        raise ProjectError(f"工程目录不存在：{root}")
    cfg = load_config(root)
    root_names = [str(name) for name in cfg["roots"]]
    root_labels = cfg.get("root_labels") if isinstance(cfg.get("root_labels"), dict) else {}
    root_note_names = [str(name) for name in cfg.get("root_notes", ["ARCHITECTURE.md"])]

    errors: list[str] = []
    warnings: list[str] = []
    rooms: list[dict[str, Any]] = []
    seen: dict[str, str] = {}

    def visit(directory: Path, root_path: str, parent_room_id: str | None = None,
              *, is_root: bool = False) -> dict[str, Any]:
        path = relative(directory, root)
        display_name = str(root_labels.get(directory.name, directory.name)) if is_root else directory.name
        node: dict[str, Any] = {"path": path, "name": display_name,
                                "type": "root" if is_root else "group", "room_id": None, "children": []}
        metadata = directory / "ports" / "room.json"
        active_parent = parent_room_id
        if metadata.is_file() and not metadata.is_symlink():
            label = relative(metadata, root)
            try:
                raw = json.loads(read_text(metadata))
            except (OSError, UnicodeError, ValueError) as exc:
                errors.append(f"{label} 读取失败：{exc}")
            else:
                if validate_metadata(raw, label, errors):
                    for dirname in CONTENT_DIRS.values():
                        partition = directory / dirname
                        if not partition.is_dir() or partition.is_symlink():
                            errors.append(f"{label}：缺少分区目录 {relative(partition, root)}")
                    room_id = raw["id"]
                    if room_id in seen:
                        errors.append(f"重复房间 ID {room_id}：{seen[room_id]} 与 {label}")
                    seen[room_id] = label
                    room = {
                        "id": raw["id"], "name": raw["name"], "status": raw["status"],
                        "summary": raw["summary"], "inputs": raw["inputs"], "outputs": raw["outputs"],
                        "connections": raw["connections"], "sources": raw.get("sources", []),
                    }
                    if "division" in raw:
                        room["division"] = raw["division"]
                    room.update({"path": path, "metadata_path": label, "root_path": root_path,
                                 "parent_room_id": parent_room_id,
                                 "files": collect_files(directory, root, warnings)})
                    rooms.append(room)
                    node.update({"name": raw["name"], "room_id": room_id, "type": "root" if is_root else "room"})
                    active_parent = room_id
        for child in sorted(directory.iterdir(), key=lambda item: item.name):
            if child.name in RESERVED_DIRS or child.name.startswith(".") or not child.is_dir() or child.is_symlink():
                continue
            node["children"].append(visit(child, root_path, active_parent))
        return node

    tree = []
    for name in root_names:
        directory = root / name
        if directory.is_dir() and not directory.is_symlink():
            tree.append(visit(directory, name, is_root=True))
        else:
            warnings.append(f"配置中的顶层目录尚不存在：{name}")

    root_notes = []
    for name in root_note_names:
        path = root / name
        if path.is_file() and not path.is_symlink():
            text = read_text(path)
            if "\x00" not in text:
                root_notes.append({"name": name, "path": name, "text": text})

    for room in rooms:
        for index, connection in enumerate(room["connections"]):
            if connection["to"] not in seen:
                errors.append(f"{room['metadata_path']}.connections[{index}]：连接目标不存在 {connection['to']}")

    if errors:
        raise ProjectError("校验失败，未写入浏览数据：\n- " + "\n- ".join(errors))

    demo_traces: dict[str, Any] = {}
    demo_dir = root / "traces"
    if demo_dir.is_dir() and not demo_dir.is_symlink():
        for case_dir in sorted(demo_dir.iterdir(), key=lambda item: item.name):
            trace_file = case_dir / "trace.json"
            if case_dir.is_dir() and not case_dir.is_symlink() and trace_file.is_file() and not trace_file.is_symlink():
                try:
                    demo_traces[case_dir.name] = json.loads(read_text(trace_file))
                except (OSError, UnicodeError, ValueError) as exc:
                    warnings.append(f"跳过演示轨迹 {relative(trace_file, root)}：{exc}")

    result: dict[str, Any] = {
        "schema_version": 2,
        "project_name": root.name,
        "config": cfg,
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "pending": False,
        "root_names": root_names,
        "tree": tree,
        "rooms": rooms,
        "rootNotes": root_notes,
        "warnings": warnings,
        "stats": {
            "roots": len(tree),
            "rooms": len(rooms),
            "files": sum(len(files) for room in rooms for files in room["files"].values()),
            "statuses": {status: sum(room["status"] == status for room in rooms) for status in STATUSES},
        },
    }
    if demo_traces:
        result["demoTraces"] = demo_traces
    git_overlay = collect_git_overlay(root, rooms)
    if git_overlay:
        result["gitOverlay"] = git_overlay
    return result


def collect_git_overlay(root: Path, rooms: list[dict[str, Any]]) -> dict[str, Any] | None:
    """采集最近一次 Git 提交（及工作区未提交改动）涉及的房间，用于全景图变更叠加视图。"""
    if not (root / ".git").exists():
        return None
    try:
        head = subprocess.run(
            ["git", "-c", "core.quotepath=false", "log", "-1", "--pretty=format:%h\x1f%s\x1f%ci"],
            cwd=str(root), capture_output=True, text=True, encoding="utf-8", errors="replace", check=False,
        )
        staged = subprocess.run(
            ["git", "-c", "core.quotepath=false", "diff", "--cached", "--name-status", "-z"],
            cwd=str(root), capture_output=True, check=False,
        )
        use_staged = staged.returncode == 0 and bool(staged.stdout)
        if use_staged:
            diff_bytes = staged.stdout
            sha = "HEAD"
            subject = os.environ.get("CF_OBS_COMMIT_SUBJECT", "").strip() or "本次提交变更（同步环线自动叠加）"
            committed_at = datetime.now(timezone.utc).isoformat(timespec="seconds")
        else:
            if head.returncode != 0 or not head.stdout.strip():
                return None
            sha, subject, committed_at = (head.stdout.strip().split("\x1f") + ["", "", ""])[:3]
            diff = subprocess.run(
                ["git", "-c", "core.quotepath=false", "diff-tree", "--no-commit-id", "--name-status", "-r", "-z", "--root", "HEAD"],
                cwd=str(root), capture_output=True, check=False,
            )
            if diff.returncode != 0:
                return None
            diff_bytes = diff.stdout
        tokens = [t.decode("utf-8", errors="replace") for t in diff_bytes.split(b"\0") if t]
        rel_to_id = {r["path"]: r["id"] for r in rooms}
        room_changes: dict[str, dict[str, Any]] = {}
        idx = 0
        while idx < len(tokens):
            st = tokens[idx][0]
            idx += 1
            if st in ("R", "C"):
                if idx + 1 >= len(tokens):
                    break
                path = tokens[idx + 1].replace("\\", "/")
                idx += 2
            else:
                if idx >= len(tokens):
                    break
                path = tokens[idx].replace("\\", "/")
                idx += 1
            parts = path.split("/")
            rid = None
            sub = ""
            for i in range(len(parts), 0, -1):
                cand = "/".join(parts[:i])
                if cand in rel_to_id:
                    rid = rel_to_id[cand]
                    sub = "/".join(parts[i:])
                    break
            if not rid:
                continue
            bucket = room_changes.setdefault(rid, {"added": False, "code": False, "doc": False, "files": []})
            bucket["files"].append(f"{st} {sub}")
            if sub == "ports/room.json" and st == "A":
                bucket["added"] = True
            elif sub.startswith(("code/", "ports/")):
                bucket["code"] = True
            elif sub.startswith("docs/"):
                bucket["doc"] = True
        summary: dict[str, Any] = {}
        for rid, b in room_changes.items():
            if b["added"]:
                kind = "added"
                label = "+ 新增房间"
            elif b["code"] and b["doc"]:
                kind = "code_and_doc"
                label = "改码+文档"
            elif b["code"]:
                kind = "code_only"
                label = "仅改代码"
            else:
                kind = "doc_only"
                label = "更新文档"
            summary[rid] = {"kind": kind, "label": label, "files": b["files"]}
        return {"commit": sha, "subject": subject, "date": committed_at, "rooms": summary}
    except OSError:
        return None


def serialize_script(data: dict[str, Any]) -> str:
    encoded = json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)
    for char, replacement in (("<", "\\u003c"), (">", "\\u003e"), ("&", "\\u0026"),
                              ("\u2028", "\\u2028"), ("\u2029", "\\u2029")):
        encoded = encoded.replace(char, replacement)
    return (
        "// 自动生成，请运行 python -B tools/build_viewer_data.py 刷新。\n"
        "window.ROOM_PROJECT_DATA = " + encoded + ";\n"
        "window.CF_PROJECT_DATA = window.ROOM_PROJECT_DATA;\n"
    )


def write_project(root: Path, data: dict[str, Any]) -> Path:
    directory = root.resolve() / "viewer"
    directory.mkdir(parents=True, exist_ok=True)
    target = directory / "project_data.js"
    temporary: str | None = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", newline="\n",
                                         dir=directory, prefix=".project_data-", suffix=".tmp", delete=False) as stream:
            temporary = stream.name
            stream.write(serialize_script(data))
        os.replace(temporary, target)
    finally:
        if temporary and Path(temporary).exists():
            Path(temporary).unlink()
    return target


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="通用房间式工程浏览数据生成器")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="工程根目录")
    parser.add_argument("--check", action="store_true", help="仅校验不写入")
    args = parser.parse_args(argv)
    try:
        data = build_project(args.root)
        output = None if args.check else write_project(args.root, data)
    except (ProjectError, OSError) as exc:
        print(str(exc), file=sys.stderr)
        return 1
    stats = data["stats"]
    print(f"校验通过：{stats['roots']} 大模块 / {stats['rooms']} 间房 / {stats['files']} 个文件")
    for warning in data["warnings"]:
        print(f"提示：{warning}")
    print("仅校验，未写入文件。" if output is None else f"已生成：{output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
