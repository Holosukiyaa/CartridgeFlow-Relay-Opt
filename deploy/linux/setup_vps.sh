#!/usr/bin/env bash
set -euo pipefail

# CF-Relay Debian 13 (Trixie) 一键初始化脚本（以 root 身份执行一次）
# 作用：创建非 root 业务用户 relay、安装运行依赖与中文字体、配 2G Swap、安装 cloudflared、检测 QQ 邮箱端口

if [[ "${EUID}" -ne 0 ]]; then
  echo "请以 root 身份运行此脚本：sudo bash setup_vps.sh" >&2
  exit 1
fi

echo "==> 1/6 安装基础依赖（Python3 / SQLite / FFmpeg / 中文字体 / curl / ufw）"
export DEBIAN_FRONTEND=noninteractive
apt-get update -y
apt-get install -y --no-install-recommends \
  ca-certificates curl gnupg git sqlite3 \
  python3 python3-venv python3-pip \
  ffmpeg chromium fonts-noto-cjk ufw

echo "==> 2/6 创建非 root 业务用户 relay 与 /srv/cf-relay 标准目录"
if ! id -u relay >/dev/null 2>&1; then
  useradd --system --create-home --home-dir /home/relay --shell /bin/bash relay
fi
mkdir -p /srv/cf-relay/{bin,packages,prepared,data,data/media,config}
chown -R relay:relay /srv/cf-relay

echo "==> 3/6 检查并配置 2GB Swap（防突发 FFmpeg / 浏览器渲染 OOM）"
if ! swapon --show | grep -q '/swapfile'; then
  if [[ ! -f /swapfile ]]; then
    fallocate -l 2G /swapfile
    chmod 600 /swapfile
    mkswap /swapfile
  fi
  swapon /swapfile
  if ! grep -q '^/swapfile ' /etc/fstab; then
    echo '/swapfile none swap sw 0 0' >> /etc/fstab
  fi
fi

echo "==> 4/6 安装 Cloudflare Tunnel 客户端（cloudflared）"
if ! command -v cloudflared >/dev/null 2>&1; then
  mkdir -p --mode=0755 /usr/share/keyrings
  curl -fsSL https://pkg.cloudflare.com/cloudflare-public-v2.gpg \
    | tee /usr/share/keyrings/cloudflare-public-v2.gpg >/dev/null
  echo 'deb [signed-by=/usr/share/keyrings/cloudflare-public-v2.gpg] https://pkg.cloudflare.com/cloudflared any main' \
    | tee /etc/apt/sources.list.d/cloudflared.list >/dev/null
  apt-get update -y
  apt-get install -y cloudflared
fi

echo "==> 5/6 检测 QQ 邮箱 SMTP 出站端口（465 / 587）连通性"
for port in 465 587; do
  if timeout 5 bash -c "exec 3<>/dev/tcp/smtp.qq.com/${port}" 2>/dev/null; then
    echo "  [OK] smtp.qq.com:${port} 出站畅通"
  else
    echo "  [WARN] smtp.qq.com:${port} 连接超时或被封"
  fi
done

echo "==> 6/6 安装 systemd 服务模板（暂不启动，等待放入二进制与 prepared 配置）"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ -f "${SCRIPT_DIR}/cf-relay.service" ]]; then
  cp "${SCRIPT_DIR}/cf-relay.service" /etc/systemd/system/cf-relay.service
  systemctl daemon-reload
fi

cat <<'EOF'

==============================================================
初始化完成！接下来建议按顺序完成：
1. 立即修改 root 密码并启用 SSH 公钥登录；确认你的 SSH 端口后再开 ufw：
     ufw allow <你的SSH端口>/tcp
     ufw default deny incoming
     ufw enable
2. 将 Linux 版 cartridgeflow-relay 放到 /srv/cf-relay/bin/cartridgeflow-relay (chmod +x)
   顺手建个短命令软链：
     ln -sf /srv/cf-relay/bin/cartridgeflow-relay /usr/local/bin/cartridgeflow-relay
3. 复制 local.env.example 到 /srv/cf-relay/config/local.env (chmod 600, chown relay:relay)
   填入 QQ 邮箱授权码与 LLM API Key。
4. 为卡带准备 Python 虚拟环境（建议 `/srv/cf-relay/venv`）：
     sudo -u relay python3 -m venv /srv/cf-relay/venv
     sudo -u relay /srv/cf-relay/venv/bin/pip install "mcp>=1.25,<2" requests beautifulsoup4 pillow numpy edge-tts
5. 使用 deploy_package.sh 准备卡带包，然后：
     systemctl enable --now cf-relay
     cartridgeflow-relay ctl health
     cartridgeflow-relay ctl notify-test
6. 按 README-holosukiya.md 绑定 Cloudflare Tunnel -> https://relay.holosukiya.top
==============================================================
EOF
