#!/usr/bin/env python3
"""CF-Relay-Opt 架构门禁负向回归测试套件（仅用 Python 标准库）。

覆盖 6 大核心机制（每条对应一个真实绕过场景）：
1. 词法级越界扫描：#[ path = ... ]、#[cfg_attr(..., path = ...)]、跨房 include!/include_str!（含嵌套宏），且注释/字符串零误报；
2. 房间级循环依赖（A -> B -> A）与 5 层严格单向依赖（反向依赖阻断）；
3. 对外接口指纹锁：改函数体/私有代码/注释/未导出辅助函数不触发；改 pub 签名/公开字段/连接必拦；
   末尾加空格/空行无法绕过 docs/room.md 去空白哈希；
4. 全模式密钥扫描（sk- / ghp_ / AKIA / AIza / 私钥 / .env），占位符与被 .gitignore 忽略的本地文件放行；
5. Git 暂存区快照门禁（hook_pre_commit）：未暂存的违规不影响本次提交，暂存后立刻拦；MAP.md 过期直接拦且绝不偷偷 git add；
6. 真实 CF-Relay-Opt 37 间房全量通过体检与 --check-map。

运行：python -B -m unittest tools/test_arch_gates.py -v
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOLS_DIR = REPO_ROOT / "tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import health_check  # noqa: E402
import rust_surface  # noqa: E402
import secrets_scan  # noqa: E402
import sync_loop  # noqa: E402


def make_mini_repo(base: Path) -> Path:
    """构造一个极简 3 房间（app A1 -> runtime R1 -> foundation B4）沙箱，秒级验证全部真实门禁。"""
    root = base / "mini"
    root.mkdir(parents=True)
    (root / "project.config.json").write_text(
        json.dumps({"roots": ["platform", "runtime"]}, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    (root / "arch.policy.json").write_text(
        json.dumps(
            {
                "project_name": "mini-cf",
                "roots": ["platform", "runtime"],
                "layers": ["app", "runtime", "foundation"],
                "room_layers": {"A1": "app", "R1": "runtime", "B4": "foundation"},
                "map_file": "MAP.md",
                "baseline_file": "tools/doc_baseline.json",
                "hard_gates": {
                    "max_doc_bytes": 2048,
                    "max_doc_chars": 600,
                    "forbid_cycles": True,
                    "enforce_layers": True,
                    "forbid_escape_macros": True,
                    "require_api_doc_lock": True,
                    "scan_secrets": True,
                },
                "soft_gates": {"max_file_lines_warn": 1000, "max_depth": 3, "max_ports_ratio_warn": 0.9, "max_fast_gate_seconds": 10.0},
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    (root / "ARCHITECTURE.md").write_text("# 架构说明\n", encoding="utf-8")
    (root / ".gitignore").write_text(".env\nlocal.env\n", encoding="utf-8")
    (root / "src").mkdir()
    (root / "src" / "lib.rs").write_text(
        '#[path = "../platform/safe_fs/ports/entry.rs"]\npub mod safe_fs;\n'
        '#[path = "../runtime/engine/ports/entry.rs"]\npub mod engine;\n'
        '#[path = "../platform/cli/ports/entry.rs"]\npub mod cli;\n',
        encoding="utf-8",
    )

    def write_room(rel: str, meta: dict, port_rs: str, impl_rs: str, doc_md: str) -> None:
        rdir = root / rel
        for sub in ("ports", "code", "docs"):
            (rdir / sub).mkdir(parents=True, exist_ok=True)
        (rdir / "ports" / "room.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        (rdir / "ports" / "entry.rs").write_text(port_rs, encoding="utf-8")
        (rdir / "code" / "impl.rs").write_text(impl_rs, encoding="utf-8")
        (rdir / "docs" / "room.md").write_text(doc_md, encoding="utf-8")

    div = {"为什么要单独拆一间": "职责独立", "这间房负责什么": "核心逻辑", "相邻房间负责什么": "其余逻辑"}
    write_room(
        "platform/safe_fs",
        {"id": "B4", "name": "安全路径", "status": "已填示例", "summary": "路径安全原语", "inputs": ["路径"], "outputs": ["布尔"], "connections": [], "division": div},
        '#[path = "../code/impl.rs"]\nmod actual;\npub use actual::{SafePath, is_safe};\n',
        'pub struct SafePath { pub raw: String, secret: usize }\n'
        'impl SafePath { pub fn len(&self) -> usize { self.raw.len() } fn internal(&self) -> usize { self.secret } }\n'
        'pub fn is_safe(p: &str) -> bool { !p.contains("..") }\n'
        'pub fn unexported_helper(x: u8) -> u8 { x + 1 }\n',
        "# 安全路径（B4）\n\n提供路径校验与 `SafePath`。\n",
    )
    write_room(
        "runtime/engine",
        {
            "id": "R1",
            "name": "执行引擎",
            "status": "已填示例",
            "summary": "调用 B4 执行任务",
            "inputs": ["任务"],
            "outputs": ["结果"],
            "connections": [{"to": "B4", "kind": "call", "what": "校验路径", "when": "启动时"}],
            "division": div,
        },
        '#[path = "../code/impl.rs"]\nmod actual;\nuse crate::safe_fs;\npub fn run_job(p: &str) -> bool { safe_fs::is_safe(p) && actual::ok() }\n',
        'pub fn ok() -> bool { true }\n',
        "# 执行引擎（R1）\n\n调用 B4 校验后执行。\n",
    )
    write_room(
        "platform/cli",
        {
            "id": "A1",
            "name": "命令行入口",
            "status": "已填示例",
            "summary": "解析命令并调用 R1",
            "inputs": ["argv"],
            "outputs": ["退出码"],
            "connections": [{"to": "R1", "kind": "call", "what": "触发运行", "when": "收到命令"}],
            "division": div,
        },
        '#[path = "../code/impl.rs"]\nmod actual;\nuse crate::engine;\npub fn main_cli(arg: &str) -> bool { engine::run_job(arg) && actual::banner() }\n',
        'pub fn banner() -> bool { true }\n',
        "# 命令行入口（A1）\n\n分发命令给 R1。\n",
    )

    rc = health_check.run_check(root, record_baseline=True, write_map=True, use_git=False)
    assert rc == 0, "mini repo baseline setup failed"
    return root


class RustSurfaceUnitTests(unittest.TestCase):
    def test_api_fingerprint_ignores_body_comments_private_and_unexported(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = make_mini_repo(Path(td))
            b4 = root / "platform" / "safe_fs"
            meta = json.loads((b4 / "ports" / "room.json").read_text("utf-8"))
            _, fp1 = rust_surface.compute_room_surface(b4, meta)

            # 改函数体、改文档注释、改私有字段、改私有方法、改未导出的 pub helper -> 指纹必须不变！
            (b4 / "code" / "impl.rs").write_text(
                '/// 新注释\npub struct SafePath { pub raw: String, renamed_private: u64 }\n'
                'impl SafePath { pub fn len(&self) -> usize { self.raw.len() + 0 } fn other_priv(&self) {} }\n'
                'pub fn is_safe(p: &str) -> bool { !p.is_empty() && !p.contains("..") }\n'
                'pub fn unexported_helper(x: String, y: bool) -> usize { x.len() + usize::from(y) }\n'
                '#[cfg(test)]\nimpl SafePath { pub fn test_only_mock() {} }\n',
                encoding="utf-8",
            )
            _, fp2 = rust_surface.compute_room_surface(b4, meta)
            self.assertEqual(fp1, fp2)

            # 改导出函数签名 -> 指纹必须变化！
            (b4 / "code" / "impl.rs").write_text(
                'pub struct SafePath { pub raw: String, secret: usize }\n'
                'impl SafePath { pub fn len(&self) -> usize { self.raw.len() } }\n'
                'pub fn is_safe(p: &str, strict: bool) -> bool { strict && !p.contains("..") }\n',
                encoding="utf-8",
            )
            _, fp3 = rust_surface.compute_room_surface(b4, meta)
            self.assertNotEqual(fp1, fp3)

    def test_token_boundary_catches_spaced_path_cfg_attr_and_include_without_comment_fp(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = make_mini_repo(Path(td))
            cli_impl = root / "platform" / "cli" / "code" / "impl.rs"
            # 1. 注释和字符串里出现 #[path] 和 include! 绝不误报
            cli_impl.write_text(
                '/// 禁止使用 #[path = "../../x.rs"] 与 include!("../../y.rs")\n'
                'pub fn banner() -> bool { let _ = "#[path] include!(\\"../../x\\")"; true }\n',
                encoding="utf-8",
            )
            rep = health_check.inspect_workspace(root, use_git=False, check_map=True)
            self.assertTrue(rep["ok"], rep["errors"])

            # 2. 带空格的 #[ path = "..." ] 指向别的房间必须拦
            cli_impl.write_text(
                '#[ path = "../../../runtime/engine/code/impl.rs" ]\nmod stolen;\npub fn banner() -> bool { true }\n',
                encoding="utf-8",
            )
            rep = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep["ok"])
            self.assertTrue(any("越界 #[path" in e for e in rep["errors"]), rep["errors"])

            # 3. #[cfg_attr(test, path = "...")] 必须拦
            cli_impl.write_text(
                '#[cfg_attr(test, path = "../../../runtime/engine/code/impl.rs")]\nmod stolen;\npub fn banner() -> bool { true }\n',
                encoding="utf-8",
            )
            rep = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep["ok"])
            self.assertTrue(any("cfg_attr" in e for e in rep["errors"]), rep["errors"])

            # 4. 嵌套在宏里的跨房 include_str! 必须拦
            cli_impl.write_text(
                'pub fn banner() -> bool { println!("{}", include_str!("../../../runtime/engine/code/impl.rs")); true }\n',
                encoding="utf-8",
            )
            rep = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep["ok"])
            self.assertTrue(any("越界 include_str!" in e for e in rep["errors"]), rep["errors"])


class ArchitectureGateTests(unittest.TestCase):
    def test_cycle_and_reverse_layer_are_blocked(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = make_mini_repo(Path(td))
            # 让底层 B4 反向依赖上层 A1（同时形成 A1 -> R1 -> B4 -> A1 环！）
            b4_meta = root / "platform" / "safe_fs" / "ports" / "room.json"
            data = json.loads(b4_meta.read_text("utf-8"))
            data["connections"] = [{"to": "A1", "kind": "call", "what": "非法反向", "when": "测试"}]
            b4_meta.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")

            rep = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep["ok"])
            self.assertTrue(any("循环依赖" in e for e in rep["errors"]), rep["errors"])
            self.assertTrue(any("反向分层依赖" in e for e in rep["errors"]), rep["errors"])

    def test_api_change_blocks_and_trailing_spaces_cannot_bypass_doc_lock(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = make_mini_repo(Path(td))
            # 修改 R1 对外签名
            r1_port = root / "runtime" / "engine" / "ports" / "entry.rs"
            r1_port.write_text(
                '#[path = "../code/impl.rs"]\nmod actual;\nuse crate::safe_fs;\n'
                'pub fn run_job(p: &str, timeout_ms: u64) -> bool { timeout_ms > 0 && safe_fs::is_safe(p) && actual::ok() }\n',
                encoding="utf-8",
            )
            rep = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep["ok"])
            self.assertTrue(any("对外接口签名或连接已变更" in e for e in rep["errors"]), rep["errors"])

            # 在 docs/room.md 末尾加空格与空行 -> 依然必须阻断！
            r1_doc = root / "runtime" / "engine" / "docs" / "room.md"
            r1_doc.write_text(r1_doc.read_text("utf-8") + "   \n\n  \t \n", encoding="utf-8")
            rep2 = health_check.inspect_workspace(root, use_git=False)
            self.assertFalse(rep2["ok"])
            self.assertTrue(any("对外接口签名或连接已变更" in e for e in rep2["errors"]), rep2["errors"])

            # 真正更新 docs/room.md 后 --lock 通过！
            r1_doc.write_text("# 执行引擎（R1）\n\n调用 B4 校验后按 `timeout_ms` 超时执行。\n", encoding="utf-8")
            rc = health_check.run_check(root, record_baseline=True, write_map=True, use_git=False)
            self.assertEqual(rc, 0)

    def test_secrets_rules_and_placeholders(self) -> None:
        self.assertEqual(len(secrets_scan.find_secrets("OPENAI=sk-" + "Zq9Xw2Lm4Np6Rt8V" * 2)), 1)
        self.assertEqual(len(secrets_scan.find_secrets("GH=ghp_" + "a1B2c3D4e5F6" * 3)), 1)
        self.assertEqual(len(secrets_scan.find_secrets("AWS=AKIA" + "ABCD2345EFGH6789")), 1)
        self.assertEqual(len(secrets_scan.find_secrets("G=AIza" + "SyB1c2D3e4F5g6H7i8J9k0L1m2N3o4P5q6R")), 1)
        pk = "-----" + "BEGIN RSA PRIVATE KEY" + "-----"
        self.assertEqual(len(secrets_scan.find_secrets(pk)), 1)
        self.assertEqual(secrets_scan.find_secrets("OPENAI=sk-your-placeholder-key-000000"), [])
        self.assertEqual(secrets_scan.find_secrets("task-0123456789abcdefghijklmn"), [])
        self.assertTrue(secrets_scan.forbidden_name(".env"))
        self.assertTrue(secrets_scan.forbidden_name("deploy/prod.pem"))
        self.assertFalse(secrets_scan.forbidden_name(".env.example"))
        self.assertFalse(secrets_scan.forbidden_name("deploy/linux/local.env.example"))

    def test_pre_commit_checks_staged_snapshot_only_and_does_not_auto_stage_map(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = make_mini_repo(Path(td))
            def git(*args: str) -> subprocess.CompletedProcess[bytes]:
                return subprocess.run(
                    ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", *args],
                    cwd=str(root),
                    capture_output=True,
                    check=False,
                )
            self.assertEqual(git("init", "-q").returncode, 0)
            self.assertEqual(git("add", "-A").returncode, 0)
            self.assertEqual(git("commit", "-q", "-m", "init").returncode, 0)

            # 1. 工作区里偷偷写一个越界引用但不暂存；另外正常改一个无关文件并暂存 -> pre-commit 必须通过！
            (root / "platform" / "cli" / "code" / "impl.rs").write_text(
                'use crate::safe_fs;\npub fn banner() -> bool { safe_fs::is_safe("a") }\n',
                encoding="utf-8",
            )
            (root / "ARCHITECTURE.md").write_text("# 架构说明\n\n补充说明。\n", encoding="utf-8")
            self.assertEqual(git("add", "ARCHITECTURE.md").returncode, 0)
            self.assertEqual(sync_loop.hook_pre_commit(root, run_tests=False), 0)

            # 2. 把越界文件暂存后 -> pre-commit 必须拦截！
            self.assertEqual(git("add", "platform/cli/code/impl.rs").returncode, 0)
            self.assertNotEqual(sync_loop.hook_pre_commit(root, run_tests=False), 0)

            # 3. 还原越界，改动 summary 导致 MAP.md 过期但未重新生成 -> pre-commit 必须拦截，且绝不自动 git add MAP.md！
            self.assertEqual(git("reset", "--hard", "-q", "HEAD").returncode, 0)
            b4_meta = root / "platform" / "safe_fs" / "ports" / "room.json"
            b4_meta.write_text(b4_meta.read_text("utf-8").replace("路径安全原语", "路径安全核心原语"), encoding="utf-8")
            self.assertEqual(git("add", "platform/safe_fs/ports/room.json").returncode, 0)
            self.assertNotEqual(sync_loop.hook_pre_commit(root, run_tests=False), 0)
            staged_names = git("diff", "--cached", "--name-only").stdout.decode("utf-8")
            self.assertNotIn("MAP.md", staged_names)

            # 4. 暂存疑似真 API Key -> pre-commit 必须拦截！
            self.assertEqual(git("reset", "--hard", "-q", "HEAD").returncode, 0)
            (root / "leak.txt").write_text("KEY=sk-" + "Zq9Xw2Lm4Np6Rt8V" * 2 + "\n", encoding="utf-8")
            self.assertEqual(git("add", "leak.txt").returncode, 0)
            self.assertNotEqual(sync_loop.hook_pre_commit(root, run_tests=False), 0)

    def test_real_cf_relay_opt_passes_all_hard_gates(self) -> None:
        rep = health_check.inspect_workspace(REPO_ROOT, use_git=True, check_map=True)
        self.assertTrue(rep["ok"], rep["errors"])
        self.assertEqual(rep["metrics"]["room_count"], 37)
        self.assertEqual(rep["metrics"]["oversized_files"], 0)


if __name__ == "__main__":
    unittest.main()
