#!/usr/bin/env bash
set -euo pipefail

# CF-Relay 卡带部署与平滑升级脚本（保留已有长期实例档案、记忆本与滚动存证）
# 用法：sudo bash deploy_package.sh <便携卡带目录> <Linux本机授权local.json> [版本名]

if [[ $# -lt 2 ]]; then
  echo "用法：bash deploy_package.sh <package-dir> <local.json> [release-tag]" >&2
  exit 2
fi

PKG_DIR="$(realpath "$1")"
LOCAL_JSON="$(realpath "$2")"
TAG="${3:-$(basename "$PKG_DIR")-$(date +%Y%m%d-%H%M%S)}"
BIN="/srv/cf-relay/bin/cartridgeflow-relay"
OUT_DIR="/srv/cf-relay/prepared/${TAG}"
CUR_LINK="/srv/cf-relay/current"
ENV_FILE="/srv/cf-relay/config/local.env"

if [[ ! -x "$BIN" ]]; then
  echo "未找到可执行文件：$BIN" >&2
  exit 1
fi

echo "==> 1/4 检查便携卡带包并计算摘要：$PKG_DIR"
INSPECT_JSON="$(sudo -u relay "$BIN" package inspect "$PKG_DIR")"
DIGEST="$(python3 -c 'import json,sys; d=json.loads(sys.stdin.read()); assert d.get("ok"), d; print(d["digest"])' <<<"$INSPECT_JSON")"
echo "    包摘要：$DIGEST"

echo "==> 2/4 生成本机授权准备目录：$OUT_DIR"
if [[ -f "$ENV_FILE" ]]; then
  # 让 package prepare 校验 pass_env 时能读到 local.env 中的变量
  sudo -u relay bash -c "set -a; source '$ENV_FILE'; set +a; '$BIN' package prepare '$PKG_DIR' --digest '$DIGEST' --local '$LOCAL_JSON' --out '$OUT_DIR'"
else
  sudo -u relay "$BIN" package prepare "$PKG_DIR" --digest "$DIGEST" --local "$LOCAL_JSON" --out "$OUT_DIR"
fi

echo "==> 3/4 停服并平滑迁移既有实例状态与存证"
WAS_ACTIVE=0
if systemctl is-active --quiet cf-relay; then
  WAS_ACTIVE=1
  systemctl stop cf-relay
fi

if [[ -L "$CUR_LINK" && -d "$CUR_LINK" ]]; then
  OLD_DIR="$(readlink -f "$CUR_LINK")"
  for state_dir in runtime-runs runtime-runs-instances runtime-runs-instance-records payload/_releases; do
    if [[ -d "${OLD_DIR}/${state_dir}" ]]; then
      mkdir -p "$(dirname "${OUT_DIR}/${state_dir}")"
      rm -rf "${OUT_DIR:?}/${state_dir}"
      cp -a "${OLD_DIR}/${state_dir}" "${OUT_DIR}/${state_dir}"
      echo "    已保留状态目录：${state_dir}"
    fi
  done
fi

ln -sfn "$OUT_DIR" "$CUR_LINK"
chown -h relay:relay "$CUR_LINK"
chown -R relay:relay "$OUT_DIR"

echo "==> 4/4 启动服务并自检"
systemctl enable cf-relay >/dev/null 2>&1 || true
systemctl start cf-relay
sleep 1
if [[ -f "$ENV_FILE" ]]; then
  sudo -u relay bash -c "set -a; source '$ENV_FILE'; set +a; '$BIN' ctl health"
else
  sudo -u relay "$BIN" ctl health
fi
echo "部署完成！当前生效目录：$(readlink -f "$CUR_LINK")（was_active=${WAS_ACTIVE}）"
