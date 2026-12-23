#!/usr/bin/env python3
"""CF-Relay-Opt 一键新建标准三格房间脚手架（支持 rs / py / js / ts，仅用标准库）。"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))
for _stream in (sys.stdin, sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        try:
            _stream.reconfigure(encoding="utf-8")
        except Exception:
            pass

import health_check  # noqa: E402

SAFE_SEG_RE = re.compile(r"^[a-z][a-z0-9_]{1,40}$")
SAFE_ID_RE = re.compile(r"^[A-Z][A-Za-z0-9]{1,8}$")

TEMPLATES: dict[str, dict[str, str]] = {
    "rs": {
        "ext": "rs",
        "port": '//! {id} {title} · 薄导出门面（在 src/lib.rs 中以 #[path] 挂载）。\n\n#[path = "../code/impl.rs"]\nmod actual;\n\npub use actual::placeholder;\n',
        "impl": '//! {id} {title} · 纯内部实现（严禁 use crate::... 跨房引用）。\n\npub fn placeholder() -> Result<(), String> {{\n    Err("TODO: 实现 {id} {title}".into())\n}}\n',
    },
    "py": {
        "ext": "py",
        "port": '"""{id} {title} · 薄导出门面。"""\nfrom ..code.impl import run\n\n__all__ = ["run"]\n',
        "impl": '"""{id} {title} · 纯内部实现（严禁跨房 import）。"""\nfrom __future__ import annotations\n\n\ndef run() -> str:\n    raise NotImplementedError("TODO: 实现 {id} {title}")\n',
    },
    "js": {
        "ext": "js",
        "port": '/* {id} {title} · 薄导出门面 */\nexport {{ run }} from "../code/impl.js";\n',
        "impl": '/* {id} {title} · 纯内部实现（严禁跨房 import） */\nexport function run() {{\n  throw new Error("TODO: 实现 {id} {title}");\n}}\n',
    },
    "ts": {
        "ext": "ts",
        "port": '// {id} {title} · 薄导出门面\nexport {{ run }} from "../code/impl";\n',
        "impl": '// {id} {title} · 纯内部实现（严禁跨房 import）\nexport function run(): string {{\n  throw new Error("TODO: 实现 {id} {title}");\n}}\n',
    },
}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="一键创建标准三格房间（ports/ + code/ + docs/）")
    parser.add_argument("--project-root", type=Path, default=Path(__file__).resolve().parents[1], help="仓库根目录")
    parser.add_argument("--root", required=True, help="顶层域（platform / studio / runtime）")
    parser.add_argument("--name", required=True, help="房间相对路径（如 my_room 或 desktop_host/my_sub）")
    parser.add_argument("--id", required=True, help="唯一房间编号（如 R6 / C4）")
    parser.add_argument("--title", required=True, help="房间中文名")
    parser.add_argument("--summary", default="待补充：一句话说明本房职责与输入输出。", help="一句话职责")
    parser.add_argument("--lang", choices=("rs", "py", "js", "ts"), default="rs", help="目标语言（默认 rs）")
    args = parser.parse_args(argv)

    root = args.project_root.resolve()
    roots = health_check.load_roots(root)
    if args.root not in roots:
        print(f"错误：顶层域 `{args.root}` 不在 {roots} 中。", file=sys.stderr)
        return 1
    segs = [s for s in args.name.replace("\\", "/").split("/") if s]
    if not segs or len(segs) > 2 or not all(SAFE_SEG_RE.match(s) for s in segs):
        print("错误：--name 需为 1~2 层小写下划线目录名（保证总深度 <= 3）。", file=sys.stderr)
        return 1
    if not SAFE_ID_RE.match(args.id):
        print(f"错误：房间编号 `{args.id}` 不合法。", file=sys.stderr)
        return 1

    existing = health_check.discover_rooms(root, roots)
    if any(r["id"] == args.id for r in existing):
        print(f"错误：房间编号 `{args.id}` 已存在。", file=sys.stderr)
        return 1

    room_dir = root.joinpath(args.root, *segs)
    if room_dir.exists():
        print(f"错误：目录已存在：{room_dir}", file=sys.stderr)
        return 1

    tpl = TEMPLATES[args.lang]
    ext = tpl["ext"]
    for sub in ("ports", "code", "docs"):
        (room_dir / sub).mkdir(parents=True, exist_ok=True)

    meta = {
        "id": args.id,
        "name": args.title,
        "status": "骨架",
        "summary": args.summary,
        "inputs": ["待补充：输入"],
        "outputs": ["待补充：输出"],
        "connections": [],
        "division": {
            "为什么要单独拆一间": "独立职责边界与变化原因，缩小 AI 修改半径。",
            "这间房负责什么": args.summary,
            "相邻房间负责什么": "由调用方通过本房 ports/ 接入。",
        },
    }
    (room_dir / "ports" / "room.json").write_text(
        json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    (room_dir / "ports" / f"entry.{ext}").write_text(
        tpl["port"].format(id=args.id, title=args.title), encoding="utf-8", newline="\n"
    )
    (room_dir / "code" / f"impl.{ext}").write_text(
        tpl["impl"].format(id=args.id, title=args.title), encoding="utf-8", newline="\n"
    )
    (room_dir / "docs" / "room.md").write_text(
        f"# {args.title}（{args.id}）\n\n"
        f"{args.summary}\n\n"
        f"- **对外入口**：`ports/entry.{ext}`\n"
        f"- **边界雷区**：待补充（硬上限 ≤ 600 字 / 2 KB）。\n",
        encoding="utf-8",
        newline="\n",
    )

    rel = room_dir.relative_to(root).as_posix()
    print(f"已创建房间 [{args.id} {args.title}]：{rel}")
    if args.lang == "rs":
        print(f'提示：请在 src/lib.rs 中挂载：#[path = "../{rel}/ports/entry.rs"] pub mod {segs[-1]};')
    print("提示：请在 arch.policy.json 的 room_layers 中登记所属分层，并同步更新 ARCHITECTURE.md。")
    print("提示：写完 docs/room.md 后运行 python -B tools/health_check.py --lock --write-map。")
    return health_check.run_check(root, write_map=True)


if __name__ == "__main__":
    raise SystemExit(main())
