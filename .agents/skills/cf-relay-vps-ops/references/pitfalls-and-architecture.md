# CF-Relay-Opt 香港 VPS 生产拓扑与排坑参考

## 一、VPS 运行架构与关键路径

| 组件 | 宿主路径 / 配置 | 说明 |
|---|---|---|
| **宿主机系统** | CentOS 7（Linux 内核 `6.9.10`），4 vCPU / 7.8 GB RAM + 2 GB `/swapfile` | 宿主机 glibc 2.17 / Python 3.6 过旧，因此全部运行时隔离在 Debian 13 Docker 容器中 |
| **SSH 登录** | 本机 `~/.ssh/config` 别名 `cf-vps`（`PubkeyAuthentication yes`，已禁密码登录） | GitHub Actions 使用独立撤销密钥 `~/.ssh/id_ed25519_cf_gh_deploy` |
| **生产容器** | `cf-relay`（镜像 `cf-relay:latest`，`--restart unless-stopped --shm-size=1g`） | 仅映射 `127.0.0.1:18420->18420/tcp`，挂卷 `-v /srv/cf-relay:/srv/cf-relay`，容器内用户 `relay (uid=1000, gid=1000)` |
| **增量编译缓存** | Docker 镜像 `cf-relay-builder:latest`（基于 `rust:1-trixie`） | 保存 `/src/target/release` 依赖缓存，每次 `--backend` 构建后自动 `docker commit` 刷新 |
| **容器内运行时** | `/usr/local/bin/cartridgeflow-relay`、`/opt/cf-venv`（Python 3.13 + `mcp<2`）、`/usr/bin/chromium`、`/usr/bin/ffmpeg`、`tini` | `tini` 防止僵尸进程堆积；Chromium 实拍需 `--no-sandbox` 与 `--shm-size=1g` |
| **当前生效配置** | `/srv/cf-relay/current` → 软链 `/srv/cf-relay/prepared/news-harvester-v1` | **必须是软链**，不能是实目录；含 `runtime.json`、`bindings.json`、`cards/<card_id>/`、`runtime-runs*` |
| **新版 UI 静态目录** | `/srv/cf-relay/web-dist`（由 `local.env` 中 `CF_WEB_DIST_DIR` 指向） | 托管 `desktop/web/dist/runtime.html` + `assets/*`；旧版 R5 保留在 `/legacy` |
| **持久化数据** | `/srv/cf-relay/data/`（`news.db`、`evidence/`、`media/`、`diag.jsonl`） | 容器重建与卡带回滚均不触碰该目录；`chown -R 1000:1000` |
| **机密配置** | `/srv/cf-relay/config/local.env`（`chmod 600`, `1000:1000`） | 容器启动与 `cf-ctl` 执行时自动 `source`；含 `CF_PUBLIC_URL`、`CF_WEB_DIST_DIR`、`CF_NEWS_DB`、`CF_LLM_*`、`CF_SMTP_*` |
| **公网隧道** | `cloudflared.service`（`/etc/cloudflared/config.yml`） | 隧道 `cf-relay-hk`，4 条 QUIC 链路直连香港边缘节点，反代 `https://relay.holosukiya.top` → `http://127.0.0.1:18420` |
| **宿主机短命令** | `/usr/local/bin/cf-ctl` | 封装 `docker exec cf-relay ... cartridgeflow-relay ctl --url http://127.0.0.1:18420 "$@"`（注意**不带 `-i`**，避免吞管道 stdin） |
| **共居服务（勿动）** | `/opt/cf-viral-probe`（`127.0.0.1:18787`） | 宿主机原有 uvicorn 服务，运维时务必避开 |

---

## 二、已验证并根治的 7 个真机排坑点（切勿复发）

1. **Linux `cap_std::fs::Dir` 的 `O_PATH` + `fsync` 陷阱（已修：`fa738ea`）**
   - Linux 上 `cap_std::fs::Dir` 默认使用 `O_PATH` 打开，直接 `into_std_file().sync_all()` 会返回 `EBADF (os error 9)`。
   - `platform/safe_fs/code/impl.rs` 的 `sync_dir` 在 `#[cfg(not(windows))]` 分支必须先 `dir.open(".")`（`O_RDONLY`）再 `sync_all()`。
2. **PyPI `mcp 2.x` 移除 `FastMCP` 陷阱（已修：`56b90e1`）**
   - `news-harvester` 等卡带基于 `from mcp.server.fastmcp import FastMCP`。
   - 任何重建 Python venv 或 Dockerfile 时，必须锁死 `"mcp>=1.25,<2"`（实装 `mcp 1.30.0`），严禁裸装 `pip install mcp`。
3. **Docker `WORKDIR /srv/cf-relay/current` 自动建目录陷阱**
   - 若挂载 `-v /srv/cf-relay:/srv/cf-relay` 运行容器时 `/srv/cf-relay/current` 尚不存在，Docker 会自动建一个空**实目录**，导致后续 `ln -sfn` 把软链建进子目录里。
   - 必须先确认 `test -L /srv/cf-relay/current`；若误建为目录，需先停止容器 `rm -rf /srv/cf-relay/current && ln -s <prepared_dir> /srv/cf-relay/current && chown -h 1000:1000 /srv/cf-relay/current`。
4. **版本槽多卡带目录约定（`cards/<card_id>/`）**
   - `POST /api/deploy-release` 激活版本时固定写入 `cards_root/<card_id>/`。
   - 因此生产 `runtime.json` 必须使用 `"cards_root": ".../cards"`、`"path": "<card_id>/card.json"`，且 `bindings.json` 中脚本路径指向 `.../cards/<card_id>/server.py`。不要退回单卡平铺 `payload/` 结构。
5. **Calm Studio `news.db` 路径解析（已修：`734e33b`）**
   - 卡带 `slots.json` 声明相对路径 `../../news-data/news.db`，而 VPS 数据在 `CF_NEWS_DB=/srv/cf-relay/data/news.db`。
   - `runtime/client_desk/code/vault.rs` 的 `resolve_datastore_db_path` 会优先识别 `CF_NEWS_DB`，使 Calm Studio 网页里的「证据素材仓」直接可查可挑片。
6. **`/cfmedia/file` 鉴权与敏感文件拦截（已修：`734e33b`）**
   - `platform/headless_daemon/ports/http_handler.rs` 静态资源分支必须排除 `/cfmedia/`，确保其经过 `check_web_token` 与 `resolve_safe_by_path_media`（拦截 `local.env`、`runtime.json`、`bindings.json`、`*.py`、`*.key`、`*.pem` 等）。
7. **容器内 `relay` 用户 UID/GID 与宿主机权限**
   - 容器内 `relay` 固定为 `1000:1000`（CentOS 7 宿主机上 `ls -la` 显示为 `centos:centos`，属正常 UID 映射）。任何宿主机新建到 `/srv/cf-relay/{config,data,prepared,web-dist}` 的文件都必须 `chown -R 1000:1000`。

---

## 三、如何上线第二张新卡带（多卡带标准流程）

当需要给这台 VPS 新增一张卡带（例如 `ai-daily-broadcast` 或自定义业务卡带）时：

1. **确认 Python/系统依赖**：若新卡带需要额外 Python 包，用极薄 Dockerfile 在 `cf-relay:latest` 上追加 `/opt/cf-venv/bin/pip install ...`（注意仍保持 `mcp<2`）。
2. **拷贝卡带目录到多卡根**：把新卡带放到 `/srv/cf-relay/current/cards/<new_card_id>/`（`chown -R 1000:1000`）。
3. **补充授权与注册**：
   - 在 `/srv/cf-relay/current/bindings.json` 的 `roles` 中登记新卡带所需角色命令（`/opt/cf-venv/bin/python`、`-B`、`/srv/cf-relay/current/cards/<new_card_id>/server.py`、允许的工具白名单与 `pass_env`）。
   - 在 `/srv/cf-relay/current/runtime.json` 的 `cards` 数组中登记新卡带的 `id`、`path`（`"<new_card_id>/card.json"`）、`digest`（用 `cartridgeflow-relay validate` 计算）、`inputs`/`outputs`。
   - 执行 `cf-ctl reload`（或 `docker restart cf-relay`）加载新卡带，验证 `POST /api/desktop_request {"op":"catalog"}` 可见。
4. **后续更新即可全自动 0 停机热部署**：注册完成后，以后该卡带改动直接跑 `.\deploy\linux\sync_vps.ps1 -Card <new_card_id>` 或 `git push origin main` 自动走版本槽热切。

---

## 四、灾难恢复（VPS 重装/迁移清单）

如需在新 Linux 服务器重建，仅需备份宿主机两个目录：
- `/srv/cf-relay/data/`（全部 SQLite 库、证据截图、媒体成片）
- `/srv/cf-relay/config/local.env` 与 `/etc/cloudflared/`（环境变量与 Cloudflare 隧道凭证）

源码与部署脚本均在 `https://github.com/Holosukiyaa/CartridgeFlow-Relay-Opt.git` 的 `main` 分支中可完全复现。
