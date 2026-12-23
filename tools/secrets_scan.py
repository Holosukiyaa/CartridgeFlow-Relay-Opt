#!/usr/bin/env python3
"""全模式密钥与敏感文件扫描器（零外部依赖，复刻 ai-room-starter v2 规则集）。

拦截：
- 疑似真实 Key：sk-、ghp_/gho_/ghu_/ghs_/ghr_、github_pat_、AKIA、AIza、xoxb-/xoxp-/xoxa-、私钥头；
- 禁止入库的密钥/环境文件名：.env / *.env（排除 .env.example/.sample/.template）、*.pem/*.key/*.p12/*.pfx、id_*。
"""
from __future__ import annotations

from pathlib import Path
import re
import subprocess

_B = r"(?<![A-Za-z0-9_-])"
SECRET_RULES: list[tuple[str, re.Pattern[str]]] = [
    ("sk- 开头的 API Key（OpenAI / Anthropic / DeepSeek 等）", re.compile(_B + r"sk-[A-Za-z0-9_-]{20,}")),
    ("GitHub Token", re.compile(_B + r"gh[pousr]_[A-Za-z0-9]{36}(?![A-Za-z0-9])")),
    ("GitHub 细粒度 Token", re.compile(_B + r"github_pat_[A-Za-z0-9_]{22,}")),
    ("AWS Access Key", re.compile(_B + r"AKIA[0-9A-Z]{16}(?![0-9A-Z])")),
    ("Google API Key", re.compile(_B + r"AIza[0-9A-Za-z_-]{35}(?![0-9A-Za-z_-])")),
    ("Slack Token", re.compile(_B + r"xox[bpa]-[A-Za-z0-9-]{10,}")),
]

PK_HEAD = "-" * 5 + "BEGIN"
PK_TAIL = "PRIVATE KEY" + "-" * 5

PLACEHOLDERS = (
    "your",
    "example",
    "placeholder",
    "dummy",
    "xxxx",
    "fake",
    "redacted",
    "sample",
    "changeme",
    "test-key",
    "test_key",
)

SKIP_DIRS = {
    ".git",
    "target",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    "dist",
    "build",
    "demo_artifacts",
    "演示产物",
    "runs_root",
    "workspace",
}

SKIP_FILES = {
    "Cargo.lock",
    "package-lock.json",
    "viewer/project_data.js",
}


_FAST_HINT_RE = re.compile(r"(?:sk-|gh[pousr]_|github_pat_|AKIA|AIza|xox[bpa]-|-----BEGIN)")

BINARY_EXTS = {
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".bmp",
    ".mp4", ".webm", ".mov", ".mp3", ".wav", ".ogg", ".flac",
    ".woff", ".woff2", ".ttf", ".otf", ".zip", ".gz", ".tar",
    ".exe", ".dll", ".pdb", ".rlib", ".so", ".dylib", ".db", ".sqlite",
}


def find_secrets(text: str) -> list[tuple[str, str]]:
    if not _FAST_HINT_RE.search(text):
        return []
    out: list[tuple[str, str]] = []
    for label, rx in SECRET_RULES:
        for m in rx.finditer(text):
            tok = m.group(0)
            if not any(p in tok.lower() for p in PLACEHOLDERS):
                out.append((label, tok[:8] + "…"))
                break
    if any(PK_HEAD in line and PK_TAIL in line for line in text.splitlines()):
        out.append(("私钥", "BEGIN … PRIVATE KEY"))
    return out


def forbidden_name(rel_path: str) -> bool:
    norm = rel_path.replace("\\", "/")
    while norm.startswith("./"):
        norm = norm[2:]
    name = norm.rsplit("/", 1)[-1].lower()
    env_ok = {".env.example", ".env.sample", ".env.template", "local.env.example"}
    if name in env_ok:
        return False
    env_file = name == ".env" or name.startswith(".env.") or name.endswith(".env")
    return (
        env_file
        or name.endswith((".pem", ".key", ".p12", ".pfx", "_ed25519"))
        or name in {"id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"}
    )


def _git_tracked_and_unignored(root: Path) -> list[Path] | None:
    try:
        proc = subprocess.run(
            ["git", "-c", "core.quotepath=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            cwd=str(root),
            capture_output=True,
            check=False,
        )
    except OSError:
        return None
    if proc.returncode != 0:
        return None
    names = {n for n in proc.stdout.decode("utf-8", errors="replace").split("\0") if n}
    return sorted(p for p in (root / n for n in names) if p.is_file())


def scan_directory(root: Path, *, use_git: bool = True) -> list[str]:
    files = _git_tracked_and_unignored(root) if use_git else None
    if files is None:
        files = sorted(
            p
            for p in root.rglob("*")
            if p.is_file() and not SKIP_DIRS.intersection(p.relative_to(root).parts)
        )
    findings: list[str] = []
    for path in files:
        rel = path.relative_to(root).as_posix()
        if rel in SKIP_FILES or rel.endswith(("/Cargo.lock", "/package-lock.json")):
            continue
        if forbidden_name(rel):
            findings.append(f"{rel} 是密钥/环境文件，严禁入库（示例模板请命名为 *.env.example）")
            continue
        if path.suffix.lower() in BINARY_EXTS:
            continue
        try:
            if path.stat().st_size > 1024 * 1024:
                continue
            data = path.read_bytes()
        except OSError:
            continue
        if b"\0" in data:
            continue
        text = data.decode("utf-8", errors="replace")
        for label, shown in find_secrets(text):
            findings.append(f"{rel} 疑似包含真实{label}（{shown}），请移至仓外 local.env")
    return findings
