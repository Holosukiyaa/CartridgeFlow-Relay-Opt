#!/usr/bin/env python3
"""极简 3 工具可观测结构同步环线 MCP 服务端（stdio JSON-RPC 2.0，仅用标准库）。

只提供 3 个轻量工具（O-009，拒绝 AG 重型状态机与 ACL 冻仓副作用）：
1. obs_status    ：查看当前 Git 与逐房改动/说明同步状态
2. obs_preflight ：跑体检、全景校验、同步规则预检与可选离线单元测试
3. obs_commit    ：执行完整环线（零口子校验 -> 7 项体检 -> 自动刷新 MAP.md -> 增量单测 -> git commit）
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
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

import sync_loop  # noqa: E402

SERVER_NAME = "cf-relay-observable-loop"
SERVER_VERSION = "0.1.0"
SUPPORTED_PROTOCOLS = ("2025-11-25", "2024-11-05")

TOOLS_SPEC: list[dict[str, Any]] = [
    {
        "name": "obs_status",
        "description": "查看当前 Git 分支、已暂存与未暂存文件按房间归属后的状态，提示哪些房间需要同步 docs/room.md 或更新 ARCHITECTURE.md。",
        "inputSchema": {
            "type": "object",
            "properties": {},
            "additionalProperties": False,
        },
    },
    {
        "name": "obs_preflight",
        "description": "对当前暂存区做提交前完整预检（用户态隔离、施工体检、全景快照校验、可选提交信息校验与离线增量单元测试），不写 commit。",
        "inputSchema": {
            "type": "object",
            "properties": {
                "message": {
                    "type": "string",
                    "description": "可选：拟提交的 commit message，一并预检是否满足零口子房间说明同步规则。",
                },
                "run_tests": {
                    "type": "boolean",
                    "default": True,
                    "description": "是否运行离线增量核心单元测试（默认 true）。",
                },
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "obs_commit",
        "description": "通过可观测结构同步环线正式提交：校验对外接口变更的 docs/room.md 同步或未改理由、校验增删房间的 ARCHITECTURE.md、跑全量架构体检（0 环/5 层/越界宏/接口锁/密钥）、刷新并暂存稳定 MAP.md 与指纹基线、单次增量跑核心测试，全绿后完成 git commit。",
        "inputSchema": {
            "type": "object",
            "properties": {
                "message": {
                    "type": "string",
                    "description": "正式提交信息。若改动了某间房的 code/ 或 ports/ 但未改其 docs/room.md，必须写 `<房间ID>: 说明未改理由：<具体原因>`。",
                },
                "stage_all": {
                    "type": "boolean",
                    "default": False,
                    "description": "提交前是否自动执行 git add -A（默认 false，仅提交已暂存内容）。",
                },
                "dry_run": {
                    "type": "boolean",
                    "default": False,
                    "description": "仅试跑不写 commit（默认 false）。",
                },
            },
            "required": ["message"],
            "additionalProperties": False,
        },
    },
]


def handle_tool_call(root: Path, name: str, args: dict[str, Any]) -> dict[str, Any]:
    if name == "obs_status":
        data = sync_loop.status_report(root)
        return {"isError": False, "data": data}
    if name == "obs_preflight":
        data = sync_loop.preflight_report(
            root,
            message=args.get("message"),
            run_tests=bool(args.get("run_tests", True)),
        )
        return {"isError": not data["ok"], "data": data}
    if name == "obs_commit":
        msg = args.get("message")
        if not isinstance(msg, str):
            return {"isError": True, "data": {"ok": False, "errors": ["参数 message 必须为字符串"]}}
        data = sync_loop.deliver_commit(
            root,
            message=msg,
            stage_all=bool(args.get("stage_all", False)),
            dry_run=bool(args.get("dry_run", False)),
        )
        return {"isError": not data["ok"], "data": data}
    return {"isError": True, "data": {"ok": False, "errors": [f"未知工具：{name}"]}}


def write_message(payload: dict[str, Any]) -> None:
    line = json.dumps(payload, ensure_ascii=False)
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def serve_stdio(root: Path) -> int:
    for raw_line in sys.stdin:
        line = raw_line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError as exc:
            write_message({
                "jsonrpc": "2.0",
                "id": None,
                "error": {"code": -32700, "message": f"JSON 解析失败：{exc}"},
            })
            continue

        req_id = req.get("id")
        method = req.get("method", "")
        params = req.get("params") or {}

        # Notification（无 id）不回包
        if req_id is None and method.startswith("notifications/"):
            continue

        if method == "initialize":
            client_proto = params.get("protocolVersion")
            proto = client_proto if client_proto in SUPPORTED_PROTOCOLS else SUPPORTED_PROTOCOLS[0]
            write_message({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": proto,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
                },
            })
        elif method == "ping":
            write_message({"jsonrpc": "2.0", "id": req_id, "result": {}})
        elif method == "tools/list":
            write_message({"jsonrpc": "2.0", "id": req_id, "result": {"tools": TOOLS_SPEC}})
        elif method == "tools/call":
            tool_name = params.get("name", "")
            tool_args = params.get("arguments") or {}
            try:
                outcome = handle_tool_call(root, tool_name, tool_args)
            except Exception as exc:
                outcome = {"isError": True, "data": {"ok": False, "errors": [f"内部异常：{exc}"]}}
            write_message({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "isError": outcome["isError"],
                    "content": [
                        {
                            "type": "text",
                            "text": json.dumps(outcome["data"], ensure_ascii=False, indent=2),
                        }
                    ],
                    "structuredContent": outcome["data"],
                },
            })
        else:
            write_message({
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {"code": -32601, "message": f"不支持的方法：{method}"},
            })
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="CF-Relay 可观测结构同步环线 MCP 服务端")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1], help="工程根目录")
    args = parser.parse_args(argv)
    return serve_stdio(args.root.resolve())


if __name__ == "__main__":
    raise SystemExit(main())
