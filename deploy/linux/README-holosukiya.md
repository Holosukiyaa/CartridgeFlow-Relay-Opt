# CF-Relay 香港 Debian 13 VPS 与 `relay.holosukiya.top` 上线指南

本指南将 `cartridgeflow-relay` 无头运行服务部署到 Debian 13，并同时打通三种查看/操控方式：
1. **主力外网面板**：`https://relay.holosukiya.top`（经 Cloudflare Tunnel + Cloudflare Access 邮箱白名单，VPS 公网**零 Web 端口暴露**）
2. **备用免域名面板**：`ssh -L 18420:127.0.0.1:18420` 转发到本机浏览器
3. **纯终端命令行**：`cartridgeflow-relay ctl ls / wake / pause / ask / news / media / notify-test`

---

## 一、VPS 首次加固与初始化（5 分钟）

1. **先改 root 密码并配 SSH 公钥登录**，确认公钥可登录后再关闭密码登录（`/etc/ssh/sshd_config` 中 `PasswordAuthentication no`）。
2. 将仓库里的 `deploy/linux/` 上传到 VPS，以 root 执行初始化：
   ```bash
   sudo bash setup_vps.sh
   ```
3. 开启防火墙（**务必先放行你的 SSH 端口**）：
   ```bash
   ufw allow <你的SSH端口>/tcp
   ufw default deny incoming
   ufw default allow outgoing
   ufw enable
   ```

---

## 二、编译并放置 Linux 二进制

在你的 4 核 8G VPS（或本地 WSL2）编译核心引擎（**只编核心 crate，不编桌面端**）：
```bash
# 若 VPS 尚未安装 Rust（需 Edition 2024，rustup 默认 stable 即可）
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"

cargo build --release --locked
sudo install -m 0755 target/release/cartridgeflow-relay /srv/cf-relay/bin/cartridgeflow-relay
sudo ln -sf /srv/cf-relay/bin/cartridgeflow-relay /usr/local/bin/cartridgeflow-relay
```

---

## 三、配置 QQ 邮箱通知与密钥（`local.env`）

```bash
sudo cp deploy/linux/local.env.example /srv/cf-relay/config/local.env
sudo chown relay:relay /srv/cf-relay/config/local.env
sudo chmod 600 /srv/cf-relay/config/local.env
sudo nano /srv/cf-relay/config/local.env
```

重点填写：
- `CF_PUBLIC_URL=https://relay.holosukiya.top`
- `CF_SMTP_USER` / `CF_SMTP_PASS`（QQ 邮箱 → 设置 → 账户 → 开启 POP3/SMTP 服务后生成的 16 位授权码）
- `CF_NOTIFY_TO`（接收提醒的 QQ 邮箱）

部署卡带并启动服务后，跑一条命令测试收信：
```bash
cartridgeflow-relay ctl notify-test
```

---

## 四、把 `relay.holosukiya.top` 接到 `127.0.0.1:18420`（Cloudflare Tunnel + Access）

1. 登录 [Cloudflare Zero Trust 控制台](https://one.dash.cloudflare.com/) → **Networks → Tunnels → Create a tunnel**（选 `Cloudflared`）。
2. 命名 Tunnel（如 `hk-cf-relay`），按页面指引在 VPS 上执行那条 `sudo cloudflared service install <token>`。
3. 在该 Tunnel 的 **Public Hostname** 添加一条路由：
   - Subdomain：`relay`
   - Domain：`holosukiya.top`
   - Service Type：`HTTP`
   - URL：`127.0.0.1:18420`
4. **关键安全门禁（Cloudflare Access，个人免费）**：
   - 在 Zero Trust → **Access → Applications → Add an application → Self-hosted**；
   - Domain 填 `relay.holosukiya.top`；
   - Policy 选 `Allow`，Rule 选 **Emails**，只填你自己的邮箱地址。
   - 保存后，陌生人访问 `https://relay.holosukiya.top` 会直接在 Cloudflare 边缘被挡住；你自己在手机/电脑浏览器验证一次邮箱验证码即可直进运行台（支持单次运行、长期实例、实例管家、专属新闻库和成片在线播放）。

---

## 五、日常运维速查

```bash
# 查看守护进程状态与系统日志
systemctl status cf-relay
journalctl -u cf-relay -f

# 纯命令行查看与操控（零锁冲突）
cartridgeflow-relay ctl health
cartridgeflow-relay ctl ls
cartridgeflow-relay ctl wake <实例ID>
cartridgeflow-relay ctl ask <实例ID> "巡检当前实例状态"
cartridgeflow-relay ctl news "AI"
cartridgeflow-relay ctl media

# 免域名通过 SSH 隧道在 Windows 浏览器查看运行台
ssh -p <你的SSH端口> -N -L 18420:127.0.0.1:18420 relay@<你的VPS_IP>
# 然后浏览器打开 http://127.0.0.1:18420
```
