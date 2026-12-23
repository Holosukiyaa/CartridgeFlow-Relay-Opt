#!/usr/bin/env python3
"""可观测工程结构同步环线核心引擎（仅用标准库）。

落地用户已确认的结构标准（O-001 ~ O-012）：
1. 用户运行态硬隔离（O-010）：禁止演示产物 / *.env / runs_root / *-instances / 疑似 API Key 入库。
2. 零口子逐房说明同步门禁（O-007）：不设 wip 豁免；凡改动某间房的 `code/` 或 `ports/`，
   必须同步修改该房 `docs/room.md`，或在提交信息中写明 `<房间ID>: 说明未改理由：<具体理由>`。
3. 增删房间强制同步架构文档（O-010）：新增或删除任何 `ports/room.json` 时必须同步暂存 `ARCHITECTURE.md`。
4. 轻量全景地图随 Git 自动刷新入库：提交前自动跑 `tools/health_check.py --write-map --record-baseline`，
   并暂存 `MAP.md` 与 `tools/doc_baseline.json`；`viewer/project_data.js`（2.6 MB）改为按需手动生成、不再入库。
5. 单次增量核心单元测试门禁（O-011）：离线运行 `cargo test --offline --locked`（复用共享 target 缓存，
   绝不调外网付费 API）；通过 MCP deliver 提交时按 Git tree 哈希复用当次结果，避免重复跑。
"""
from __future__ import annotations

import argparse
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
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

import contextlib
import health_check  # noqa: E402
import build_viewer_data as browser_gen  # noqa: E402
import secrets_scan  # noqa: E402

AUTO_MANAGED_FILES = {
    "MAP.md",
    "tools/doc_baseline.json",
}

FORBIDDEN_DIR_PREFIXES = (
    "demo_artifacts/",
    "演示产物/",
    "runs_root/",
    "target/",
    "native-desktop/target/",
    "native-desktop/dist/",
    "workspace/",
)

FORBIDDEN_SEGMENT_SUFFIXES = (
    "-runs",
    "-instances",
    "-exports",
)

SECRET_KEY_RE = re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b")
SECRET_PLACEHOLDER_HINTS = (
    "sk-your",
    "sk-placeholder",
    "sk-example",
    "sk-dummy",
    "sk-test-placeholder",
    "sk-xxxxxxxx",
)

LOOPHOLE_LINE_RE = re.compile(
    r"^(?:\[?\s*(?:wip|tmp|temp|test|fix|update|save|checkpoint|draft)\s*\]?\s*[:：\-]?\s*$"
    r"|(?:wip|tmp|temp)\s*[:：]\s*"
    r"|\[wip\]"
    r"|(?:临时|测试|先提交|随便提交|占位)\s*[:：\-]?\s*)",
    re.IGNORECASE,
)

GENERIC_REASON_SET = {
    "无",
    "略",
    "同上",
    "不需要",
    "无需修改",
    "未改动",
    "不用改",
    "暂不改",
    "wip",
    "none",
    "n/a",
    "todo",
    "later",
}

RUST_TOOLCHAIN_SPEC = "+stable-x86_64-pc-windows-msvc"
CARGO_BIN_HINT = Path(r"C:\Users\Holo\.cargo\bin")
DEFAULT_TARGET_DIR = Path(tempfile.gettempdir()) / "cf-relay-opt-target-msvc"


def run_git(
    root: Path,
    args: list[str],
    *,
    env: dict[str, str] | None = None,
    check: bool = False,
) -> subprocess.CompletedProcess[bytes]:
    merged_env = os.environ.copy()
    if env:
        merged_env.update(env)
    proc = subprocess.run(
        ["git", "-c", "core.quotepath=false", *args],
        cwd=str(root),
        env=merged_env,
        capture_output=True,
        check=False,
    )
    if check and proc.returncode != 0:
        err = proc.stderr.decode("utf-8", errors="replace").strip()
        raise RuntimeError(f"git {' '.join(args)} 失败：{err}")
    return proc


def has_git_head(root: Path) -> bool:
    return run_git(root, ["rev-parse", "--verify", "HEAD"]).returncode == 0


def current_head_info(root: Path) -> dict[str, str | None]:
    branch_proc = run_git(root, ["symbolic-ref", "--short", "HEAD"])
    branch = branch_proc.stdout.decode("utf-8", errors="replace").strip() if branch_proc.returncode == 0 else None
    if not has_git_head(root):
        return {"branch": branch or "main", "head": None, "subject": None}
    rev = run_git(root, ["rev-parse", "--short", "HEAD"]).stdout.decode("utf-8", errors="replace").strip()
    subj = run_git(root, ["log", "-1", "--pretty=%s"]).stdout.decode("utf-8", errors="replace").strip()
    return {"branch": branch, "head": rev, "subject": subj}


def parse_name_status_z(raw: bytes) -> list[dict[str, str]]:
    """解析 git diff --name-status -z 输出，100% 兼容中文与空格路径。"""
    if not raw:
        return []
    tokens = [t.decode("utf-8", errors="replace") for t in raw.split(b"\0") if t]
    entries: list[dict[str, str]] = []
    idx = 0
    while idx < len(tokens):
        status = tokens[idx]
        idx += 1
        code = status[0]
        if code in ("R", "C"):
            if idx + 1 >= len(tokens):
                break
            old_path = tokens[idx].replace("\\", "/")
            new_path = tokens[idx + 1].replace("\\", "/")
            idx += 2
            entries.append({"status": code, "old_path": old_path, "path": new_path})
        else:
            if idx >= len(tokens):
                break
            path = tokens[idx].replace("\\", "/")
            idx += 1
            entries.append({"status": code, "path": path})
    return entries


def get_staged_changes(root: Path) -> list[dict[str, str]]:
    proc = run_git(root, ["diff", "--cached", "--name-status", "-z"], check=True)
    return parse_name_status_z(proc.stdout)


def get_working_tree_status(root: Path) -> list[dict[str, str]]:
    proc = run_git(root, ["status", "--porcelain=v1", "-z", "-uall"], check=True)
    raw = proc.stdout
    if not raw:
        return []
    tokens = raw.split(b"\0")
    entries: list[dict[str, str]] = []
    idx = 0
    while idx < len(tokens):
        item = tokens[idx]
        idx += 1
        if not item:
            continue
        text = item.decode("utf-8", errors="replace")
        if len(text) < 4:
            continue
        xy = text[:2]
        path = text[3:].replace("\\", "/")
        if xy[0] in ("R", "C") or xy[1] in ("R", "C"):
            if idx < len(tokens):
                old_path = tokens[idx].decode("utf-8", errors="replace").replace("\\", "/")
                idx += 1
                entries.append({"xy": xy, "path": path, "old_path": old_path})
                continue
        entries.append({"xy": xy, "path": path})
    return entries


def read_room_id_from_git(root: Path, rel_meta_path: str) -> str | None:
    """从 HEAD 读取被删除房间的 ID，避免删房时无法定位房间号。"""
    if not has_git_head(root):
        return None
    proc = run_git(root, ["show", f"HEAD:{rel_meta_path}"])
    if proc.returncode != 0:
        return None
    try:
        meta = json.loads(proc.stdout.decode("utf-8-sig"))
        rid = meta.get("id")
        return str(rid) if rid else None
    except ValueError:
        return None


def build_room_index(root: Path, extra_deleted_paths: list[str] | None = None) -> tuple[dict[str, dict[str, Any]], dict[str, str]]:
    root_names = health_check.load_roots(root)
    rooms = health_check.discover_rooms(root, root_names)
    by_id: dict[str, dict[str, Any]] = {}
    rel_to_id: dict[str, str] = {}
    for room in rooms:
        by_id[room["id"]] = room
        rel_to_id[room["rel"]] = room["id"]

    for rel in extra_deleted_paths or []:
        if rel.endswith("/ports/room.json"):
            room_rel = rel[: -len("/ports/room.json")]
            if room_rel not in rel_to_id:
                rid = read_room_id_from_git(root, rel) or room_rel
                rel_to_id[room_rel] = rid
                by_id.setdefault(rid, {"id": rid, "name": Path(room_rel).name, "rel": room_rel, "deleted": True})
    return by_id, rel_to_id


def locate_room_for_rel(rel_path: str, rel_to_id: dict[str, str]) -> tuple[str | None, str | None]:
    parts = rel_path.split("/")
    for i in range(len(parts), 0, -1):
        cand = "/".join(parts[:i])
        if cand in rel_to_id:
            sub = "/".join(parts[i:])
            return rel_to_id[cand], sub
    return None, None


def is_forbidden_runtime_path(rel_path: str) -> str | None:
    norm = rel_path.replace("\\", "/")
    while norm.startswith("./"):
        norm = norm[2:]
    if norm == "viewer/project_data.js":
        return "viewer/project_data.js（2.6 MB）改为本地按需生成，不再随 Git 入库（请改用轻量 MAP.md）"
    for prefix in FORBIDDEN_DIR_PREFIXES:
        if norm.startswith(prefix) or f"/{prefix}" in norm:
            return f"命中禁止入库的运行态/产物目录前缀（{prefix}）：{norm}"
    parts = norm.split("/")
    filename = parts[-1]
    lower_name = filename.lower()
    if lower_name == "local.env" or (lower_name.endswith(".env") and not lower_name.endswith(".env.example")):
        return f"禁止提交环境密钥文件：{norm}"
    for seg in parts[:-1]:
        if seg == "__pycache__":
            return f"禁止提交 Python 缓存：{norm}"
        for suf in FORBIDDEN_SEGMENT_SUFFIXES:
            if seg.endswith(suf):
                return f"命中运行态目录后缀（*{suf}）：{norm}"
    if lower_name.endswith((".pyc", ".pyo")):
        return f"禁止提交编译缓存：{norm}"
    return None


@contextlib.contextmanager
def staged_snapshot(root: Path):
    """导出 Git 暂存区到临时目录，确保 pre-commit 体检只看真正要提交的内容（支持 git add -p）。"""
    top_proc = run_git(root, ["rev-parse", "--show-toplevel"], check=True)
    prefix_proc = run_git(root, ["rev-parse", "--show-prefix"], check=True)
    top = Path(top_proc.stdout.decode("utf-8", errors="replace").strip())
    prefix = prefix_proc.stdout.decode("utf-8", errors="replace").strip()
    snap_dir = Path(tempfile.mkdtemp(prefix="cf-obs-staged-"))
    try:
        dest = snap_dir.as_posix().rstrip("/") + "/"
        run_git(top, ["checkout-index", "--all", "--force", f"--prefix={dest}"], check=True)
        project = snap_dir / prefix if prefix else snap_dir
        yield project
    finally:
        shutil.rmtree(snap_dir, ignore_errors=True)


def scan_staged_secrets(root: Path, staged: list[dict[str, str]]) -> list[str]:
    """用单次 git cat-file --batch 批量扫描暂存区（复用全模式 secrets_scan 规则集）。"""
    targets = [
        entry["path"]
        for entry in staged
        if entry["status"] != "D"
        and entry["path"] not in AUTO_MANAGED_FILES
        and not entry["path"].endswith(("Cargo.lock", "package-lock.json"))
    ]
    if not targets:
        return []
    findings: list[str] = []
    content_targets: list[str] = []
    for rel in targets:
        if secrets_scan.forbidden_name(rel):
            findings.append(f"禁止提交密钥/环境文件：{rel}（示例模板请命名为 *.env.example）")
        else:
            content_targets.append(rel)
    if not content_targets:
        return findings
    batch_input = "".join(f":{rel}\n" for rel in content_targets).encode("utf-8")
    proc = subprocess.run(
        ["git", "-c", "core.quotepath=false", "cat-file", "--batch"],
        cwd=str(root),
        input=batch_input,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        return findings

    data = proc.stdout
    pos = 0
    for rel in content_targets:
        nl = data.find(b"\n", pos)
        if nl == -1:
            break
        header = data[pos:nl].decode("utf-8", errors="replace").strip()
        pos = nl + 1
        if header.endswith(" missing"):
            continue
        parts = header.rsplit(" ", 2)
        if len(parts) < 3:
            break
        try:
            size = int(parts[2])
        except ValueError:
            break
        blob = data[pos : pos + size]
        pos += size + 1  # trailing LF
        if size > 1024 * 1024 or b"\x00" in blob:
            continue
        text = blob.decode("utf-8", errors="ignore")
        for label, shown in secrets_scan.find_secrets(text):
            findings.append(f"暂存文件 {rel} 疑似包含真实{label}（{shown}），请移至仓外 local.env")
    return findings


def analyze_changes(root: Path, changes: list[dict[str, str]]) -> dict[str, Any]:
    deleted_paths = [c["path"] for c in changes if c.get("status") == "D"]
    by_id, rel_to_id = build_room_index(root, deleted_paths)

    forbidden_paths: list[str] = []
    rooms_touched: dict[str, dict[str, Any]] = {}
    added_rooms: list[str] = []
    deleted_rooms: list[str] = []
    division_doc_staged = False
    other_files: list[str] = []

    def ensure_bucket(rid: str) -> dict[str, Any]:
        if rid not in rooms_touched:
            info = by_id.get(rid, {"id": rid, "name": rid, "rel": ""})
            rooms_touched[rid] = {
                "id": rid,
                "name": info["name"],
                "rel": info.get("rel", ""),
                "code_files": [],
                "conn_files": [],
                "doc_files": [],
                "meta_status": None,
            }
        return rooms_touched[rid]

    for entry in changes:
        path = entry["path"]
        status = entry.get("status", "M")
        if path == "ARCHITECTURE.md":
            division_doc_staged = True

        bad = None if status == "D" else is_forbidden_runtime_path(path)
        if bad:
            forbidden_paths.append(bad)

        if path in AUTO_MANAGED_FILES:
            continue

        rid, sub = locate_room_for_rel(path, rel_to_id)
        if rid is None or sub is None:
            other_files.append(path)
            continue

        bucket = ensure_bucket(rid)
        if sub == "ports/room.json":
            bucket["meta_status"] = status
            bucket["conn_files"].append(path)
            if status == "A":
                added_rooms.append(rid)
            elif status == "D":
                deleted_rooms.append(rid)
        elif sub.startswith("code/"):
            bucket["code_files"].append(path)
        elif sub.startswith("ports/"):
            bucket["conn_files"].append(path)
        elif sub == "docs/room.md" or sub.startswith("docs/"):
            bucket["doc_files"].append(path)
        else:
            other_files.append(path)

        # 如果是重命名，也要把旧路径归属检查一下
        old_path = entry.get("old_path")
        if old_path:
            old_rid, old_sub = locate_room_for_rel(old_path, rel_to_id)
            if old_rid and old_sub and old_rid != rid:
                old_bucket = ensure_bucket(old_rid)
                if old_sub.startswith("code/"):
                    old_bucket["code_files"].append(f"{old_path} (renamed)")
                elif old_sub.startswith("ports/"):
                    old_bucket["conn_files"].append(f"{old_path} (renamed)")

    rooms_need_doc_or_reason: list[str] = []
    rooms_with_doc_sync: list[str] = []
    for rid, info in sorted(rooms_touched.items()):
        has_impl_change = bool(info["code_files"] or info["conn_files"])
        has_doc_sync = any(p.endswith("/docs/room.md") for p in info["doc_files"])
        if has_impl_change:
            if has_doc_sync or rid in deleted_rooms:
                rooms_with_doc_sync.append(rid)
            else:
                rooms_need_doc_or_reason.append(rid)

    return {
        "total_changes": len(changes),
        "forbidden_paths": forbidden_paths,
        "rooms_touched": rooms_touched,
        "rooms_need_doc_or_reason": rooms_need_doc_or_reason,
        "rooms_with_doc_sync": rooms_with_doc_sync,
        "added_rooms": sorted(set(added_rooms)),
        "deleted_rooms": sorted(set(deleted_rooms)),
        "division_doc_staged": division_doc_staged,
        "division_doc_required": bool(added_rooms or deleted_rooms),
        "other_files": other_files,
    }


def strip_commit_comments(message: str) -> str:
    lines = [line for line in message.splitlines() if not line.lstrip().startswith("#")]
    return "\n".join(lines).strip()


def validate_commit_message(message: str, analysis: dict[str, Any]) -> list[str]:
    """O-007 & O-010：零口子提交说明校验。"""
    errors: list[str] = []
    cleaned = strip_commit_comments(message)
    if not cleaned:
        errors.append("提交信息不能为空（O-007：零口子硬门禁）。")
        return errors

    first_line = cleaned.splitlines()[0].strip()
    non_ws_len = len(re.sub(r"\s+", "", cleaned))
    if non_ws_len < 8:
        errors.append("提交信息过短（至少 8 个非空白字符），请写清本次结构/业务变更内容。")
    if LOOPHOLE_LINE_RE.match(first_line):
        errors.append(
            f"检测到禁止的临时/豁免前缀（\"{first_line}\"）。按 O-007 铁律不设 wip 豁免口子，请写明真实变更与房间同步说明。"
        )

    # 1. 增删房间强制检查 ARCHITECTURE.md（O-010）
    if analysis["division_doc_required"] and not analysis["division_doc_staged"]:
        added = ", ".join(analysis["added_rooms"]) or "无"
        deleted = ", ".join(analysis["deleted_rooms"]) or "无"
        errors.append(
            f"本次增删了房间（新增：{added}；删除：{deleted}），但未同步修改并暂存根目录 `ARCHITECTURE.md`（O-010 硬门禁）。"
        )

    # 2. 对外接口变了但 docs/room.md 未实质更新 -> 必须逐房写明 `<ID>: 说明未改理由：<具体理由>`
    #    纯改内部实现（对外 API 指纹未变）不再强逼改文档，避免诱发敷衍
    for rid in analysis.get("api_changed_need_reason", analysis["rooms_need_doc_or_reason"]):
        pattern = re.compile(
            rf"(?<![A-Za-z0-9_]){re.escape(rid)}(?![A-Za-z0-9_])\s*[:：]\s*说明未改理由\s*[:：]\s*([^\r\n]+)",
            re.IGNORECASE,
        )
        m = pattern.search(cleaned)
        rname = analysis["rooms_touched"][rid]["name"]
        if not m:
            errors.append(
                f"房间 [{rid} {rname}] 对外接口或连接已变更，但未实质修改 docs/room.md，"
                f"请在提交信息中写明 `{rid}: 说明未改理由：<具体原因>`（或更新速读卡后运行 --lock）。"
            )
            continue
        reason = m.group(1).strip()
        reason_compact = re.sub(r"\s+", "", reason)
        if len(reason_compact) < 6 or reason_compact.lower() in GENERIC_REASON_SET:
            errors.append(
                f"房间 [{rid} {rname}] 的 `说明未改理由` 过于敷衍（\"{reason}\"），请至少写出 6 字以上具体理由。"
            )

    # 3. 当次改了 1~5 间房且已同步房间说明时，要求提交信息中提到对应房间 ID 以便 git log 检索
    synced = analysis["rooms_with_doc_sync"]
    if 1 <= len(synced) <= 5:
        for rid in synced:
            if not re.search(rf"(?<![A-Za-z0-9_]){re.escape(rid)}(?![A-Za-z0-9_])", cleaned):
                rname = analysis["rooms_touched"][rid]["name"]
                errors.append(
                    f"房间 [{rid} {rname}] 已同步修改，但提交信息中未提及房间编号 `{rid}`，请写明涉及的房间号便于回溯。"
                )

    return errors


def run_health_check_captured(
    root: Path,
    *,
    record_baseline: bool = False,
    force_lock: bool = False,
    write_map: bool = False,
    check_map: bool = False,
    use_git: bool = True,
) -> dict[str, Any]:
    buf_out = io.StringIO()
    buf_err = io.StringIO()
    t0 = time.perf_counter()
    old_out, old_err = sys.stdout, sys.stderr
    try:
        sys.stdout, sys.stderr = buf_out, buf_err
        code = health_check.run_check(
            root,
            record_baseline=record_baseline,
            force_lock=force_lock,
            write_map=write_map,
            check_map=check_map,
            use_git=use_git,
        )
    finally:
        sys.stdout, sys.stderr = old_out, old_err
    elapsed = round(time.perf_counter() - t0, 3)
    return {
        "ok": code == 0,
        "returncode": code,
        "elapsed_sec": elapsed,
        "stdout": buf_out.getvalue().strip(),
        "stderr": buf_err.getvalue().strip(),
    }


def run_browser_gen_captured(root: Path, *, check_only: bool = False) -> dict[str, Any]:
    t0 = time.perf_counter()
    try:
        data = browser_gen.build_project(root)
        output = None if check_only else str(browser_gen.write_project(root, data))
        elapsed = round(time.perf_counter() - t0, 3)
        return {
            "ok": True,
            "elapsed_sec": elapsed,
            "stats": data["stats"],
            "warnings": data["warnings"],
            "output": output,
        }
    except (browser_gen.ProjectError, OSError) as exc:
        elapsed = round(time.perf_counter() - t0, 3)
        return {
            "ok": False,
            "elapsed_sec": elapsed,
            "error": str(exc),
        }


def load_sync_config(root: Path) -> dict[str, Any]:
    cfg_path = root / "project.config.json"
    if not cfg_path.is_file():
        return {}
    try:
        cfg = json.loads(cfg_path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        return {}
    sync_cfg = cfg.get("sync_loop")
    return sync_cfg if isinstance(sync_cfg, dict) else {}


def resolve_test_command(root: Path) -> tuple[list[str] | None, dict[str, str]]:
    """按 `project.config.json` 的 `sync_loop.test_command` 解析测试命令，兼容 Python / Node / Rust 任意工程。"""
    env = os.environ.copy()
    if CARGO_BIN_HINT.is_dir():
        env["PATH"] = f"{CARGO_BIN_HINT};{env.get('PATH', '')}"
    sync_cfg = load_sync_config(root)

    extra_env = sync_cfg.get("test_env")
    if isinstance(extra_env, dict):
        for k, v in extra_env.items():
            env[str(k)] = str(v)

    raw_cmd = sync_cfg.get("test_command")
    if raw_cmd is False:
        return None, env
    if isinstance(raw_cmd, list) and raw_cmd:
        cmd = [str(x) for x in raw_cmd]
        if cmd[0] in ("python", "python3"):
            cmd[0] = sys.executable
        elif cmd[0] == "cargo":
            cmd[0] = shutil.which("cargo", path=env.get("PATH", "")) or str(CARGO_BIN_HINT / "cargo.exe")
            env.setdefault("CARGO_TARGET_DIR", str(DEFAULT_TARGET_DIR))
        return cmd, env

    # 自动识别常见工程类型（未显式配置时的通用兜底）
    if (root / "Cargo.toml").is_file():
        env.setdefault("CARGO_TARGET_DIR", str(DEFAULT_TARGET_DIR))
        cargo_exe = shutil.which("cargo", path=env.get("PATH", "")) or str(CARGO_BIN_HINT / "cargo.exe")
        return [cargo_exe, RUST_TOOLCHAIN_SPEC, "test", "--offline", "--locked"], env
    if (root / "tests").is_dir() and any((root / "tests").glob("test_*.py")):
        return [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests", "-v"], env
    return None, env


def run_cargo_tests(root: Path) -> dict[str, Any]:
    """O-011：离线增量运行核心单元测试（按 `project.config.json` 自动适配 Rust / Python / Node）。"""
    cmd, env = resolve_test_command(root)
    if not cmd:
        return {
            "ok": True,
            "returncode": 0,
            "elapsed_sec": 0.0,
            "command": "(未配置测试命令，跳过)",
            "summaries": ["未配置测试命令"],
            "tail": "",
        }
    t0 = time.perf_counter()
    proc = subprocess.run(
        cmd,
        cwd=str(root),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    elapsed = round(time.perf_counter() - t0, 3)
    combined = (proc.stdout + "\n" + proc.stderr).strip()
    summary_lines = [
        line.strip()
        for line in combined.splitlines()
        if line.strip().startswith(("test result:", "Ran ", "OK", "FAILED"))
    ]
    return {
        "ok": proc.returncode == 0,
        "returncode": proc.returncode,
        "elapsed_sec": elapsed,
        "command": " ".join(cmd),
        "target_dir": env.get("CARGO_TARGET_DIR"),
        "summaries": summary_lines[-6:],
        "tail": "\n".join(combined.splitlines()[-30:]) if proc.returncode != 0 else "\n".join(summary_lines[-6:]),
    }


def write_tree_hash(root: Path) -> str:
    return run_git(root, ["write-tree"], check=True).stdout.decode("utf-8").strip()


def status_report(root: Path) -> dict[str, Any]:
    head = current_head_info(root)
    staged = get_staged_changes(root)
    wt = get_working_tree_status(root)
    staged_analysis = analyze_changes(root, staged)

    # 也预览工作区尚未暂存的改动（把 porcelain 状态转成统一视图）
    combined_changes: dict[str, dict[str, str]] = {c["path"]: dict(c) for c in staged}
    unstaged_files: list[dict[str, str]] = []
    for item in wt:
        xy = item["xy"]
        path = item["path"]
        if xy[1] != " " or xy == "??":
            unstaged_files.append(item)
            st = "A" if xy == "??" else ("D" if xy[1] == "D" else "M")
            combined_changes.setdefault(path, {"status": st, "path": path})

    working_analysis = analyze_changes(root, list(combined_changes.values()))
    return {
        "root": str(root),
        "git": head,
        "staged_count": len(staged),
        "unstaged_count": len(unstaged_files),
        "staged": staged_analysis,
        "working_preview": {
            "rooms_need_doc_or_reason": working_analysis["rooms_need_doc_or_reason"],
            "rooms_with_doc_sync": working_analysis["rooms_with_doc_sync"],
            "added_rooms": working_analysis["added_rooms"],
            "deleted_rooms": working_analysis["deleted_rooms"],
            "division_doc_required": working_analysis["division_doc_required"],
            "division_doc_staged": working_analysis["division_doc_staged"],
            "forbidden_paths": working_analysis["forbidden_paths"],
        },
        "unstaged_files": unstaged_files[:50],
    }


def preflight_report(
    root: Path,
    *,
    message: str | None = None,
    run_tests: bool = True,
) -> dict[str, Any]:
    t_total = time.perf_counter()
    staged = get_staged_changes(root)
    analysis = analyze_changes(root, staged)
    blockers: list[str] = []

    if not staged:
        blockers.append("暂存区为空（请先 git add 或在 obs_commit 中传 stage_all=true）。")

    blockers.extend(analysis["forbidden_paths"])
    blockers.extend(scan_staged_secrets(root, staged))

    if analysis["division_doc_required"] and not analysis["division_doc_staged"]:
        blockers.append(
            f"增删房间（+{analysis['added_rooms']} / -{analysis['deleted_rooms']}）必须同步暂存 `ARCHITECTURE.md`。"
        )

    if staged:
        with staged_snapshot(root) as snap_root:
            rep = health_check.inspect_workspace(snap_root, use_git=False, check_map=True)
            analysis["api_changed_need_reason"] = [
                rid for rid in rep.get("api_changed_no_doc", []) if rid in analysis["rooms_touched"]
            ]
            if message is not None:
                blockers.extend(validate_commit_message(message, analysis))
            health = run_health_check_captured(snap_root, record_baseline=False, check_map=True, use_git=False)
            if not health["ok"]:
                blockers.append("暂存区施工体检未通过：\n" + health["stdout"] + ("\n" + health["stderr"] if health["stderr"] else ""))
            browser = run_browser_gen_captured(snap_root, check_only=True)
            if not browser["ok"]:
                blockers.append("暂存区全景元数据校验失败：" + browser.get("error", ""))
    else:
        health = {"ok": False, "elapsed_sec": 0.0, "stdout": ""}
        browser = {"ok": False, "elapsed_sec": 0.0}

    tests: dict[str, Any] | None = None
    if run_tests and not blockers:
        tests = run_cargo_tests(root)
        if not tests["ok"]:
            blockers.append("核心单元测试未通过：\n" + tests["tail"])

    return {
        "ok": len(blockers) == 0,
        "elapsed_sec": round(time.perf_counter() - t_total, 3),
        "blockers": blockers,
        "analysis": {
            "staged_count": len(staged),
            "rooms_need_doc_or_reason": analysis["rooms_need_doc_or_reason"],
            "rooms_with_doc_sync": analysis["rooms_with_doc_sync"],
            "added_rooms": analysis["added_rooms"],
            "deleted_rooms": analysis["deleted_rooms"],
            "division_doc_required": analysis["division_doc_required"],
            "division_doc_staged": analysis["division_doc_staged"],
        },
        "health": {
            "ok": health["ok"],
            "elapsed_sec": health["elapsed_sec"],
            "stdout": health["stdout"],
        },
        "browser": browser,
        "tests": tests,
    }


def deliver_commit(
    root: Path,
    *,
    message: str,
    stage_all: bool = False,
    dry_run: bool = False,
) -> dict[str, Any]:
    """一步完成：可选暂存 -> 快速规则拦截 -> 施工体检 -> 刷新快照与基线 -> 增量核心测试 -> Git 提交。"""
    t_total = time.perf_counter()

    if stage_all:
        run_git(root, ["add", "-A"], check=True)

    staged = get_staged_changes(root)
    if not staged:
        return {
            "ok": False,
            "stage": "staged_check",
            "elapsed_sec": round(time.perf_counter() - t_total, 3),
            "errors": ["暂存区为空，没有任何可提交的改动。"],
        }

    # 1. Fail-fast：隔离规则 + 密钥扫描 + 对外接口变更与提交信息核验
    analysis = analyze_changes(root, staged)
    rep_work = health_check.inspect_workspace(root, use_git=True, check_map=False)
    analysis["api_changed_need_reason"] = [
        rid for rid in rep_work.get("api_changed_no_doc", []) if rid in analysis["rooms_touched"]
    ]
    fast_errors: list[str] = []
    fast_errors.extend(analysis["forbidden_paths"])
    fast_errors.extend(scan_staged_secrets(root, staged))
    fast_errors.extend(validate_commit_message(message, analysis))
    if fast_errors:
        return {
            "ok": False,
            "stage": "policy_gate",
            "elapsed_sec": round(time.perf_counter() - t_total, 3),
            "errors": fast_errors,
            "rooms_need_doc_or_reason": analysis["api_changed_need_reason"],
            "rooms_with_doc_sync": analysis["rooms_with_doc_sync"],
        }

    # 2. 刷新轻量 MAP.md 与接口指纹锁，并在暂存区快照跑施工体检（0 阻断）
    os.environ["CF_OBS_COMMIT_SUBJECT"] = message.strip().splitlines()[0].strip()
    if not dry_run:
        has_api_reason = bool(analysis["api_changed_need_reason"])
        lock_res = run_health_check_captured(root, record_baseline=True, force_lock=has_api_reason, write_map=True)
        if not lock_res["ok"]:
            return {
                "ok": False,
                "stage": "health_check",
                "elapsed_sec": round(time.perf_counter() - t_total, 3),
                "errors": [lock_res["stdout"] or lock_res["stderr"] or "施工体检失败"],
                "health": lock_res,
            }
        run_git(root, ["add", "MAP.md", "tools/doc_baseline.json"], check=True)

    with staged_snapshot(root) as snap_root:
        health = run_health_check_captured(snap_root, record_baseline=False, check_map=not dry_run, use_git=False)
        if not health["ok"]:
            return {
                "ok": False,
                "stage": "health_check",
                "elapsed_sec": round(time.perf_counter() - t_total, 3),
                "errors": [health["stdout"] or health["stderr"] or "暂存区施工体检失败"],
                "health": health,
            }
        browser = run_browser_gen_captured(snap_root, check_only=True)
        if not browser["ok"]:
            return {
                "ok": False,
                "stage": "browser_snapshot",
                "elapsed_sec": round(time.perf_counter() - t_total, 3),
                "errors": [browser.get("error", "暂存区全景元数据校验失败")],
            }

    # 4. 单次增量核心测试（O-011）
    tests = run_cargo_tests(root)
    if not tests["ok"]:
        return {
            "ok": False,
            "stage": "cargo_test",
            "elapsed_sec": round(time.perf_counter() - t_total, 3),
            "errors": ["核心单元测试未通过：\n" + tests["tail"]],
            "tests": tests,
        }

    if dry_run:
        return {
            "ok": True,
            "dry_run": True,
            "elapsed_sec": round(time.perf_counter() - t_total, 3),
            "rooms_with_doc_sync": analysis["rooms_with_doc_sync"],
            "rooms_need_doc_or_reason": analysis["rooms_need_doc_or_reason"],
            "health_elapsed_sec": health["elapsed_sec"],
            "browser_elapsed_sec": browser["elapsed_sec"],
            "test_elapsed_sec": tests["elapsed_sec"],
            "test_summaries": tests["summaries"],
        }

    # 5. 正式 git commit（携带同 tree 哈希令牌避免 pre-commit 重复跑测试；commit-msg 仍照常二次复核）
    tree_hash = write_tree_hash(root)
    hook_env = {
        "CF_OBS_VERIFIED_TREE": tree_hash,
        "CF_OBS_VERIFIED_AT": str(int(time.time())),
    }
    with tempfile.NamedTemporaryFile(
        mode="w", encoding="utf-8", newline="\n", prefix="cf-obs-msg-", suffix=".txt", delete=False
    ) as f:
        f.write(message.strip() + "\n")
        msg_file = f.name

    try:
        commit_proc = run_git(root, ["commit", "-F", msg_file], env=hook_env)
    finally:
        try:
            Path(msg_file).unlink(missing_ok=True)
        except OSError:
            pass

    if commit_proc.returncode != 0:
        err_text = (
            commit_proc.stderr.decode("utf-8", errors="replace").strip()
            or commit_proc.stdout.decode("utf-8", errors="replace").strip()
        )
        return {
            "ok": False,
            "stage": "git_commit",
            "elapsed_sec": round(time.perf_counter() - t_total, 3),
            "errors": [err_text],
        }

    head = current_head_info(root)
    return {
        "ok": True,
        "commit": head["head"],
        "branch": head["branch"],
        "subject": head["subject"],
        "elapsed_sec": round(time.perf_counter() - t_total, 3),
        "timings": {
            "health_sec": health["elapsed_sec"],
            "browser_sec": browser["elapsed_sec"],
            "test_sec": tests["elapsed_sec"],
        },
        "browser_stats": browser.get("stats"),
        "test_summaries": tests["summaries"],
        "rooms_with_doc_sync": analysis["rooms_with_doc_sync"],
        "rooms_with_reason": analysis["rooms_need_doc_or_reason"],
        "added_rooms": analysis["added_rooms"],
        "deleted_rooms": analysis["deleted_rooms"],
    }


def hook_pre_commit(root: Path, *, run_tests: bool = True) -> int:
    """Git pre-commit 钩子：基于暂存区临时快照校验（绝不偷改工作区、绝不自动 git add，完美兼容 git add -p）。"""
    t0 = time.perf_counter()
    staged = get_staged_changes(root)
    if not staged:
        return 0

    analysis = analyze_changes(root, staged)
    errors: list[str] = []
    errors.extend(analysis["forbidden_paths"])
    errors.extend(scan_staged_secrets(root, staged))
    if analysis["division_doc_required"] and not analysis["division_doc_staged"]:
        errors.append(
            f"增删房间（新增：{analysis['added_rooms']}；删除：{analysis['deleted_rooms']}）必须同步修改并暂存 `ARCHITECTURE.md`（O-010）。"
        )
    if errors:
        print("[pre-commit 拦截]", file=sys.stderr)
        for e in errors:
            print(f"  - {e}", file=sys.stderr)
        return 1

    # 检查是否来自 obs_commit 的同树复核令牌（避免重复跑测试）
    verified_tree = os.environ.get("CF_OBS_VERIFIED_TREE", "").strip()
    verified_at_raw = os.environ.get("CF_OBS_VERIFIED_AT", "0").strip()
    try:
        verified_at = int(verified_at_raw)
    except ValueError:
        verified_at = 0
    if verified_tree and abs(int(time.time()) - verified_at) <= 180 and write_tree_hash(root) == verified_tree:
        print("[pre-commit] 已校验同树快照（体检 + 地图 + 离线测试已由环线单次完成，零重复跑）。")
        return 0

    # 在隔离的暂存区快照里跑体检、MAP.md 一致性、密钥扫描与全景元数据校验
    with staged_snapshot(root) as snap_root:
        health = run_health_check_captured(
            snap_root,
            record_baseline=False,
            write_map=False,
            check_map=True,
            use_git=False,
        )
        if not health["ok"]:
            print("[pre-commit 拦截] 暂存区施工体检未通过：", file=sys.stderr)
            print(health["stdout"], file=sys.stderr)
            if health["stderr"]:
                print(health["stderr"], file=sys.stderr)
            return 1

        browser = run_browser_gen_captured(snap_root, check_only=True)
        if not browser["ok"]:
            print(f"[pre-commit 拦截] 暂存区全景元数据校验失败：{browser.get('error')}", file=sys.stderr)
            return 1

    test_sec = 0.0
    if run_tests:
        tests = run_cargo_tests(root)
        test_sec = tests["elapsed_sec"]
        if not tests["ok"]:
            print("[pre-commit 拦截] 离线核心测试未通过：", file=sys.stderr)
            print(tests["tail"], file=sys.stderr)
            return 1

    elapsed = round(time.perf_counter() - t0, 3)
    print(f"[pre-commit] 暂存区快照通过（体检 {health['elapsed_sec']}s / 元数据 {browser['elapsed_sec']}s / 测试 {test_sec}s / 总计 {elapsed}s）。")
    return 0


def hook_commit_msg(root: Path, msg_file: Path) -> int:
    """Git commit-msg 钩子：零口子校验提交信息与对外接口变更文档同步证据。"""
    message = msg_file.read_text(encoding="utf-8-sig")
    staged = get_staged_changes(root)
    analysis = analyze_changes(root, staged)
    # 只对真正发生对外接口/连接变更且未实质改文档的房间要求写明未改理由；纯内部 code/ 重构不强逼写理由
    api_need: list[str] = []
    if staged:
        try:
            with staged_snapshot(root) as snap_root:
                rep = health_check.inspect_workspace(snap_root, use_git=False, check_map=False)
                api_need = [rid for rid in rep.get("api_changed_no_doc", []) if rid in analysis["rooms_touched"]]
        except Exception:
            api_need = analysis["rooms_need_doc_or_reason"]
    analysis["api_changed_need_reason"] = api_need
    errors = validate_commit_message(message, analysis)
    if errors:
        print("[commit-msg 拦截] 提交信息未满足可观测同步门禁：", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1
    print("[commit-msg] 同步证据核验通过。")
    return 0


def install_hooks(root: Path) -> int:
    hooks_dir = root / ".githooks"
    hooks_dir.mkdir(parents=True, exist_ok=True)
    pre_commit = hooks_dir / "pre-commit"
    commit_msg = hooks_dir / "commit-msg"
    pre_commit.write_text(
        "#!/bin/sh\n"
        "set -e\n"
        "PYTHONUTF8=1 python -B tools/sync_loop.py hook-pre-commit\n",
        encoding="utf-8",
        newline="\n",
    )
    commit_msg.write_text(
        "#!/bin/sh\n"
        "set -e\n"
        'PYTHONUTF8=1 python -B tools/sync_loop.py hook-commit-msg "$1"\n',
        encoding="utf-8",
        newline="\n",
    )
    run_git(root, ["config", "core.hooksPath", ".githooks"], check=True)
    run_git(root, ["config", "core.quotepath", "false"], check=True)
    print(f"已启用仓库 Git Hooks：{hooks_dir}（core.hooksPath = .githooks，core.quotepath = false）")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="CF-Relay 可观测工程结构同步环线 CLI")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="工程根目录")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sub.add_parser("status", help="查看当前工作区与各房间同步状态")

    p_pre = sub.add_parser("preflight", help="预检暂存区（不提交）")
    p_pre.add_argument("--message", default=None, help="可选：同时预检拟使用的提交信息")
    p_pre.add_argument("--no-tests", action="store_true", help="仅静态预检，暂不跑单元测试")

    p_del = sub.add_parser("deliver", help="执行完整环线并正式提交")
    p_del.add_argument("-m", "--message", required=True, help="提交信息")
    p_del.add_argument("--stage-all", action="store_true", help="提交前执行 git add -A")
    p_del.add_argument("--dry-run", action="store_true", help="试跑全流程但不写 commit")

    sub.add_parser("hook-pre-commit", help="Git pre-commit 钩子入口")

    p_cm = sub.add_parser("hook-commit-msg", help="Git commit-msg 钩子入口")
    p_cm.add_argument("msg_file", type=Path, help="Git 传入的提交信息文件路径")

    sub.add_parser("install-hooks", help="安装并启用 .githooks")

    args = parser.parse_args(argv)
    root = args.root.resolve()

    if args.cmd == "status":
        print(json.dumps(status_report(root), ensure_ascii=False, indent=2))
        return 0
    if args.cmd == "preflight":
        rep = preflight_report(root, message=args.message, run_tests=not args.no_tests)
        print(json.dumps(rep, ensure_ascii=False, indent=2))
        return 0 if rep["ok"] else 1
    if args.cmd == "deliver":
        rep = deliver_commit(root, message=args.message, stage_all=args.stage_all, dry_run=args.dry_run)
        print(json.dumps(rep, ensure_ascii=False, indent=2))
        return 0 if rep["ok"] else 1
    if args.cmd == "hook-pre-commit":
        return hook_pre_commit(root)
    if args.cmd == "hook-commit-msg":
        return hook_commit_msg(root, args.msg_file)
    if args.cmd == "install-hooks":
        return install_hooks(root)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
