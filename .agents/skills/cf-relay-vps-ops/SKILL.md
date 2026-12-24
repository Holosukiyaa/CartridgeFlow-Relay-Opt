---
name: cf-relay-vps-ops
description: >-
  Operational runbook for maintaining, hot-deploying, troubleshooting, and scaling
  CartridgeFlow-Relay (CF-Relay-Opt) on the Hong Kong production VPS via Docker,
  Cloudflare Tunnel, Calm Studio Web UI, and release-slot cartridges. Use this skill
  whenever the user asks to check VPS status, deploy UI/cartridge/Rust backend updates,
  rollback a cartridge release, add a new 24h cartridge, configure DeepSeek/QQ SMTP in
  local.env, or debug headless Linux runtime issues.
---

# CartridgeFlow-Relay VPS 运维与热部署手册

本技能覆盖 `CF-Relay-Opt` 在香港生产 VPS（Docker + Debian 13 + `cloudflared` + Calm Studio Web UI + 24h 版本槽热部署）的全部标准运维流程。

详细拓扑、目录地图、新增卡带 SOP 与历次真机排坑记录见 [pitfalls-and-architecture.md](./references/pitfalls-and-architecture.md)。

---

## 一、铁律（操作前必读）

1. **严禁干扰宿主机共居服务**：宿主机同时运行 `/opt/cf-viral-probe`（监听 `127.0.0.1:18787`），严禁修改、重启或占用其端口。
2. **端口仅限回环**：`cf-relay` 容器必须严格绑定 `127.0.0.1:18420->18420/tcp`，绝不暴露 `0.0.0.0:18420` 到公网；公网流量一律走 `cloudflared.service`（HTTPS `https://relay.holosukiya.top`）。
3. **零密钥入仓**：SSH 私钥、DeepSeek API Key、QQ 邮箱授权码、Cloudflare 凭证仅存宿主机受限目录（`/srv/cf-relay/config/local.env` `chmod 600`、`/etc/cloudflared/`、`~/.ssh/`），绝不写入 Git 或对话回显。
4. **Windows PowerShell 5.1 管道防踩坑**：本机通过 `ssh -o BatchMode=yes cf-vps` 传远程 bash 脚本时，必须走 `tr -d '\r' | bash -s`；传含中文/二进制文件必须走 base64（绝不用无 `-Encoding UTF8` 的 `Get-Content` 直接管道）。

---

## 二、快速巡检（先看状态再动手）

从仓库根目录（`C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt`）执行：

```powershell
.\deploy\linux\sync_vps.ps1 -Status
```

或登录 VPS 使用内置短命令 `/usr/local/bin/cf-ctl`：

```bash
ssh -o BatchMode=yes cf-vps "cf-ctl health; cf-ctl ls; cf-ctl releases; cf-ctl usage"
```

健康验收标准：
- `docker ps`：`cf-relay` 为 `Up`，端口 `127.0.0.1:18420->18420/tcp`，闲时内存 `< 20 MiB`。
- `systemctl is-active docker cloudflared`：均为 `active`。
- `cf-ctl ls`：长期实例为 `active`，无未确认的 `needs_attention`。
- `curl -fsS https://relay.holosukiya.top/api/health`：返回 `ok: true`。

---

## 三、分层同步与零停机热部署（改哪层，推哪层）

所有同步动作优先使用仓库脚本 [sync_vps.ps1](../../../deploy/linux/sync_vps.ps1)（底层统一调用 VPS 上的 `/srv/cf-relay/bin/vps_apply_update.sh`）：

| 改动位置 | 执行命令 | 停机时间 | 原理 |
|---|---|---|---|
| **前端 UI**（`desktop/web/`） | `.\deploy\linux\sync_vps.ps1 -Ui` | **0 秒（不重启容器）** | 本地 `npm run build` → 原子切换 `/srv/cf-relay/web-dist`（`CF_WEB_DIST_DIR` 直读磁盘） |
| **卡带代码/信源**（`examples/packages/<id>/`） | `.\deploy\linux\sync_vps.ps1 -Card <id> -Note "变更说明"` | **0 秒（不重启容器）** | 打包提交 `POST /api/deploy-release` → 写入 `_releases/<id>/rev-*` → 内存热切 + 灰度监控 |
| **卡带回滚** | `.\deploy\linux\sync_vps.ps1 -Rollback <id>` | **0 秒（不重启容器）** | 调用 `cf-ctl rollback <id>` 秒切回 `previous_rev`，严格保留 `data/` 与 `news.db` |
| **Rust 底座**（`platform/`、`runtime/`、`src/`） | `.\deploy\linux\sync_vps.ps1 -Backend` | **约 2 秒** | 复用 VPS `cf-relay-builder:latest` 增量编译（~1 分钟）→ 覆盖二进制并平滑重建容器 |
| **全量（底座 + UI）** | `.\deploy\linux\sync_vps.ps1 -All` | **约 2 秒** | 先增量更新底座，再热替换 Calm Studio UI |

> 若仓库已配置 GitHub Secrets（`VPS_HOST` / `VPS_PORT` / `VPS_USER` / `VPS_SSH_KEY`），`git push origin main` 会通过 `.github/workflows/deploy-vps.yml` 自动按改动目录执行上述完全相同的分层部署。

---

## 四、改代码前的本地验收门禁（必跑）

每次改动 Rust 或前端并推送前，在本机仓库根目录按顺序验证：

```powershell
# 1. 架构与安全门禁（37 房边界、0 环、接口指纹、MAP.md、密钥扫描）
$env:PYTHONUTF8 = "1"; python -B tools/health_check.py --check-map

# 2. Rust 测试（本机需使用 MSVC 工具链并指定可写临时目录）
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$tmp = "C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt\target\test-tmp"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TEMP = $tmp; $env:TMP = $tmp
cargo +stable-x86_64-pc-windows-msvc test --test runtime_ops_headless_tests
Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue

# 3. 若改了前端，跑单测与生产构建
Push-Location desktop\web; npm test; npm run build; Pop-Location
```

---

## 五、常用运维任务速查

### 1. 手动加跑一轮 / 暂停 / 改巡检频率
```bash
ssh cf-vps "cf-ctl wake <instance_id>"
ssh cf-vps "cf-ctl pause <instance_id>"
ssh cf-vps "cf-ctl resume <instance_id>"
ssh cf-vps "cf-ctl schedule <instance_id> interval 1800"      # 改为每 30 分钟
ssh cf-vps "cf-ctl schedule <instance_id> daily_at 08:30 480" # 改为每天北京时间 08:30
```

### 2. 配置或更新 LLM Key / QQ 邮箱告警
- 让用户自行登录 `ssh cf-vps` 编辑 `/srv/cf-relay/config/local.env`（绝不在聊天记录里传输明文 Key）。
- 改完后重启容器使环境变量生效，并测试告警邮件：
  ```bash
  ssh cf-vps "docker restart cf-relay && sleep 3 && cf-ctl health && cf-ctl notify-test"
  ```

### 3. 故障排错第一现场（按序检查）
1. **实例轮次失败**：先看 `ssh cf-vps "cf-ctl logs <instance_id>"`，再查内部诊断日志 `ssh cf-vps "tail -n 30 /srv/cf-relay/data/diag.jsonl"`（对外 API 故意脱敏，`diag.jsonl` 才有精确根因）。
2. **容器异常退出**：`ssh cf-vps "docker logs --tail 50 cf-relay"`。
3. **公网打不开但本地 `18420` 正常**：`ssh cf-vps "systemctl status cloudflared --no-pager; journalctl -u cloudflared -n 30 --no-pager"`。
4. **本地临时直连调试**（绕过公网）：`ssh -N -L 127.0.0.1:18420:127.0.0.1:18420 cf-vps`，打开 `http://127.0.0.1:18420/`（旧版 R5 兜底页在 `/legacy`）。
