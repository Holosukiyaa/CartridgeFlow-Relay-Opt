"""香港 VPS 探针与 Vertex AI 网关自愈加密隧道桥接器（免弹窗自动保活 127.0.0.1:18787）。"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import time
from pathlib import Path
from typing import Any

import requests

ROOT_DIR = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT_DIR / "data"
SOURCES_CFG_PATH = ROOT_DIR / "config" / "sources" / "viral_sources.json"
TOKEN_PATH = DATA_DIR / "probe_token.txt"


def _no_proxy_session() -> requests.Session:
    s = requests.Session()
    s.trust_env = False
    return s


def _read_probe_token() -> str:
    env_tok = (os.environ.get("CF_PROBE_TOKEN") or "").strip()
    if env_tok:
        return env_tok
    if TOKEN_PATH.is_file():
        return TOKEN_PATH.read_text(encoding="utf-8-sig").strip()
    return ""


def ensure_vps_tunnel() -> tuple[bool, str, str]:
    """确保通往 VPS `cf-viral-probe` 的本地 SSH 免密加密隧道在线；返回 (ok, base_url, token)。"""
    base_url = (os.environ.get("CF_PROBE_URL") or "http://127.0.0.1:18787").strip()
    ssh_host = (os.environ.get("CF_VPS_HOST") or "").strip()
    ssh_port = int(os.environ.get("CF_VPS_PORT") or 22)
    ssh_user = (os.environ.get("CF_VPS_USER") or "root").strip()
    key_rel = "data/vps_probe_ed25519"

    for cfg_path in (SOURCES_CFG_PATH, DATA_DIR / "vps_probe.local.json"):
        if cfg_path.is_file():
            try:
                raw = json.loads(cfg_path.read_text(encoding="utf-8")) or {}
                cfg = raw.get("vps_probe") if isinstance(raw.get("vps_probe"), dict) else raw
                if cfg.get("local_tunnel_url"):
                    base_url = str(cfg["local_tunnel_url"]).rstrip("/")
                if cfg.get("ssh_host"):
                    ssh_host = str(cfg["ssh_host"]).strip()
                if cfg.get("ssh_port"):
                    ssh_port = int(cfg["ssh_port"])
                if cfg.get("ssh_user"):
                    ssh_user = str(cfg["ssh_user"]).strip()
                if cfg.get("ssh_key_relpath"):
                    key_rel = str(cfg["ssh_key_relpath"]).strip()
            except Exception:
                pass

    tok = _read_probe_token()
    sess = _no_proxy_session()

    try:
        r = sess.get(f"{base_url}/health", timeout=1.5)
        if r.status_code == 200 and (r.json() or {}).get("ok"):
            return (True, base_url, tok)
    except Exception:
        pass

    key_path = ROOT_DIR / key_rel
    ssh_bin = shutil.which("ssh") or r"C:\Windows\System32\OpenSSH\ssh.exe"
    if not ssh_host or not key_path.is_file() or not os.path.isfile(ssh_bin):
        return (False, base_url, tok)

    if os.name == "nt":
        user = os.environ.get("USERNAME") or Path(os.environ.get("USERPROFILE") or str(Path.home())).name
        icacls_bin = shutil.which("icacls") or r"C:\Windows\System32\icacls.exe"
        if user and os.path.isfile(icacls_bin):
            subprocess.run(
                [icacls_bin, str(key_path), "/inheritance:r", "/grant:r", f"{user}:R"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=0x08000000,
            )

    local_port = base_url.rsplit(":", 1)[-1] if ":" in base_url else "18787"
    try:
        subprocess.Popen(
            [
                ssh_bin,
                "-F",
                "NUL" if os.name == "nt" else "/dev/null",
                "-N",
                "-L",
                f"127.0.0.1:{local_port}:127.0.0.1:18787",
                "-p",
                str(ssh_port),
                "-i",
                str(key_path),
                "-o",
                "StrictHostKeyChecking=no",
                "-o",
                f"UserKnownHostsFile={'NUL' if os.name == 'nt' else '/dev/null'}",
                "-o",
                "ServerAliveInterval=30",
                "-o",
                "ExitOnForwardFailure=yes",
                f"{ssh_user}@{ssh_host}",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=0x08000000 if os.name == "nt" else 0,
        )
        deadline = time.time() + 5.5
        while time.time() < deadline:
            time.sleep(0.35)
            try:
                r2 = sess.get(f"{base_url}/health", timeout=1.5)
                if r2.status_code == 200 and (r2.json() or {}).get("ok"):
                    return (True, base_url, tok)
            except Exception:
                continue
    except Exception:
        pass
    return (False, base_url, tok)


def probe_post(path: str, payload: dict[str, Any], timeout: int = 28) -> dict[str, Any] | None:
    ok, base_url, tok = ensure_vps_tunnel()
    if not ok:
        return None
    sess = _no_proxy_session()
    headers = {"Content-Type": "application/json"}
    if tok:
        headers["Authorization"] = f"Bearer {tok}"
    try:
        r = sess.post(f"{base_url}{path}", headers=headers, json=payload, timeout=timeout)
        if r.status_code == 200:
            return r.json()
    except Exception:
        return None
    return None
