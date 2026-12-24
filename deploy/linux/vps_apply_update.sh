#!/usr/bin/env bash
# CartridgeFlow-Relay VPS 统一部署与热更新执行脚本（由本机 sync_vps.ps1 与 GitHub Actions 共用）
# 支持：
#   --ui <dist_dir>                        0 停机热替换 Calm Studio 前端（不重启容器）
#   --card <card_id> <card_dir> [--note N] 0 停机热部署卡带到版本槽（不重启容器，带灰度回滚）
#   --backend <src_dir>                    增量编译 Rust 无头底座并平滑重建容器（约 2 秒切换，保留全部数据）
#   --status                               查看在线容器、24h 实例与版本槽状态
set -euo pipefail

CF_ROOT="/srv/cf-relay"
WEB_DIST="${CF_ROOT}/web-dist"
SRC_DIR="${CF_ROOT}/src/CartridgeFlow-Relay-Opt"
BUILDER_IMG="cf-relay-builder:latest"
RUNTIME_IMG="cf-relay:latest"
CONTAINER="cf-relay"
API_BASE="http://127.0.0.1:18420"

load_web_token() {
  if [ -f "${CF_ROOT}/config/local.env" ]; then
    grep -E '^CF_WEB_TOKEN=' "${CF_ROOT}/config/local.env" | tail -n 1 | cut -d= -f2- | tr -d '"\r' || true
  fi
}

apply_ui() {
  local src_dist="$1"
  if [ ! -f "${src_dist}/runtime.html" ]; then
    echo "ERROR: ${src_dist}/runtime.html 不存在，取消 UI 热替换" >&2
    exit 1
  fi
  echo "=== [UI 0停机热替换] 同步 Calm Studio 静态资源 -> ${WEB_DIST} ==="
  local stage="${WEB_DIST}.next.$$"
  local backup="${WEB_DIST}.prev.$$"
  rm -rf "$stage" "$backup"
  mkdir -p "$stage"
  cp -a "${src_dist}/." "$stage/"
  chown -R 1000:1000 "$stage"
  if [ -d "$WEB_DIST" ]; then
    mv "$WEB_DIST" "$backup"
  fi
  mv "$stage" "$WEB_DIST"
  rm -rf "$backup"
  echo "=== [UI 校验] GET ${API_BASE}/ (无需重启容器) ==="
  curl -fsS "${API_BASE}/" | grep -oE 'assets/runtime-[^"]+\.js' | head -n 1 || true
  echo "UI_HOT_SWAP_OK"
}

apply_card() {
  local card_id="$1"
  local card_dir="$2"
  local note="${3:-remote hot-deploy}"
  if [ ! -f "${card_dir}/card.json" ]; then
    echo "ERROR: ${card_dir}/card.json 不存在" >&2
    exit 1
  fi
  local token
  token="$(load_web_token)"
  echo "=== [卡带 0停机热部署] ${card_id} -> POST ${API_BASE}/api/deploy-release ==="
  local py_script
  py_script=$(cat <<'PY'
import base64, io, json, os, sys, tarfile, urllib.request, urllib.error

card_id = os.environ["DEPLOY_CARD_ID"]
note = os.environ.get("DEPLOY_NOTE", "")
token = os.environ.get("DEPLOY_TOKEN", "").strip()

raw_tar = sys.stdin.buffer.read()
files = []
skip_dirs = {"__pycache__", ".git", ".venv", "venv", "node_modules", "data", "_releases"}
skip_suffixes = (".pyc", ".pyo", ".db", ".db-wal", ".db-shm", ".sqlite", ".sqlite3", ".env")

with tarfile.open(fileobj=io.BytesIO(raw_tar), mode="r:") as tf:
    for m in tf.getmembers():
        if not m.isfile():
            continue
        rel = m.name.lstrip("./")
        if not rel:
            continue
        parts = rel.split("/")
        if any(p in skip_dirs or p.startswith(".") for p in parts):
            continue
        if rel.lower().endswith(skip_suffixes):
            continue
        f = tf.extractfile(m)
        if f is None:
            continue
        data = f.read()
        files.append({"path": rel, "base64": base64.b64encode(data).decode("ascii")})

if not any(x["path"] == "card.json" for x in files):
    raise SystemExit("ERROR: card.json missing in bundle")

view_obj = None
for x in files:
    if x["path"] == "manifest.json":
        try:
            mdoc = json.loads(base64.b64decode(x["base64"]).decode("utf-8"))
            if isinstance(mdoc.get("view"), dict):
                view_obj = mdoc["view"]
        except Exception:
            pass
        break

body_obj = {
    "card_id": card_id,
    "files": files,
    "note": note,
    "activate_if_idle": True,
}
if view_obj is not None:
    body_obj["view"] = view_obj
payload = json.dumps(body_obj).encode("utf-8")

headers = {"Content-Type": "application/json"}
if token:
    headers["Authorization"] = f"Bearer {token}"

req = urllib.request.Request("http://127.0.0.1:18420/api/deploy-release", data=payload, headers=headers, method="POST")
try:
    with urllib.request.urlopen(req, timeout=30) as resp:
        body = resp.read().decode("utf-8")
        print(body)
        doc = json.loads(body)
        if not doc.get("ok"):
            raise SystemExit(1)
except urllib.error.HTTPError as e:
    print(f"HTTP {e.code}: {e.read().decode('utf-8', errors='replace')}", file=sys.stderr)
    raise SystemExit(1)
PY
)
  tar -C "$card_dir" -cf - . | docker exec -i \
    -e "DEPLOY_CARD_ID=${card_id}" \
    -e "DEPLOY_NOTE=${note}" \
    -e "DEPLOY_TOKEN=${token}" \
    "$CONTAINER" /opt/cf-venv/bin/python -c "$py_script"
  echo "=== [版本槽状态] ==="
  /usr/local/bin/cf-ctl releases "$card_id" || true
  echo "CARD_HOT_DEPLOY_OK"
}

apply_backend() {
  local incoming_src="$1"
  echo "=== [底座增量编译] 同步 Rust 源码 -> ${SRC_DIR} ==="
  mkdir -p "$SRC_DIR"
  for item in Cargo.toml Cargo.lock src platform studio runtime schema; do
    if [ -e "${incoming_src}/${item}" ]; then
      rm -rf "${SRC_DIR:?}/${item}"
      cp -a "${incoming_src}/${item}" "${SRC_DIR}/${item}"
    fi
  done

  if ! docker image inspect "$BUILDER_IMG" >/dev/null 2>&1; then
    echo "=== 初始化 Rust 编译缓存镜像 ${BUILDER_IMG} ==="
    docker build --target builder -t "$BUILDER_IMG" -f "${CF_ROOT}/src/Dockerfile" "$SRC_DIR"
  fi

  local bname="cf-inc-builder-$$"
  local tmpdir="/tmp/cf-backend-stage-$$"
  rm -rf "$tmpdir"
  mkdir -p "$tmpdir"
  trap 'docker rm -f "$bname" >/dev/null 2>&1 || true; rm -rf "$tmpdir"' EXIT

  echo "=== 在缓存镜像内执行增量 cargo build --release --locked ==="
  docker run --name "$bname" \
    -v "${SRC_DIR}:/tmp/incoming:ro" \
    "$BUILDER_IMG" bash -c '
      set -euo pipefail
      export PATH="/usr/local/cargo/bin:$PATH"
      for item in Cargo.toml Cargo.lock src platform studio runtime schema; do
        if [ -e "/tmp/incoming/$item" ]; then
          rm -rf "/src/$item"
          cp -a "/tmp/incoming/$item" "/src/$item"
        fi
      done
      cd /src
      cargo build --release --locked
    '

  docker cp "${bname}:/src/target/release/cartridgeflow-relay" "${tmpdir}/cartridgeflow-relay"
  # 刷新编译缓存镜像，让下一次增量编译继续复用最新编译产物
  docker commit "$bname" "$BUILDER_IMG" >/dev/null
  docker rm -f "$bname" >/dev/null

  cat >"${tmpdir}/Dockerfile" <<EOF
FROM ${RUNTIME_IMG}
USER root
COPY cartridgeflow-relay /usr/local/bin/cartridgeflow-relay
RUN chmod 0755 /usr/local/bin/cartridgeflow-relay
USER relay
EOF
  docker build -t "$RUNTIME_IMG" "$tmpdir"
  rm -rf "$tmpdir"
  trap - EXIT

  echo "=== 平滑重建 ${CONTAINER} 容器（保留 /srv/cf-relay/data 全部数据） ==="
  docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
  docker run -d \
    --name "$CONTAINER" \
    --restart unless-stopped \
    --shm-size=1g \
    -p 127.0.0.1:18420:18420 \
    -v "${CF_ROOT}:${CF_ROOT}" \
    "$RUNTIME_IMG"

  for i in $(seq 1 25); do
    if curl -fsS "${API_BASE}/api/health" >/dev/null 2>&1; then
      echo "BACKEND_HEALTH_OK_AT_${i}s"
      break
    fi
    sleep 1
  done
  docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}' --filter "name=^/${CONTAINER}$"
  echo "BACKEND_DEPLOY_OK"
}

show_status() {
  echo "=== 容器状态 ==="
  docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}' --filter "name=^/${CONTAINER}$"
  docker stats --no-stream --format 'table {{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}\t{{.PIDs}}' "$CONTAINER" || true
  echo "=== 24h 实例 ==="
  /usr/local/bin/cf-ctl ls || true
  echo "=== 卡带版本槽 ==="
  /usr/local/bin/cf-ctl releases || true
  echo "=== 当前 UI 入口 ==="
  curl -fsS "${API_BASE}/" | grep -oE 'assets/runtime-[^"]+\.js' | head -n 1 || echo "(legacy)"
}

case "${1:-}" in
  --ui)
    apply_ui "${2:?missing dist dir}"
    ;;
  --card)
    card_id="${2:?missing card_id}"
    card_dir="${3:?missing card_dir}"
    note=""
    if [ "${4:-}" = "--note" ]; then
      note="${5:-}"
    fi
    apply_card "$card_id" "$card_dir" "$note"
    ;;
  --backend)
    apply_backend "${2:?missing src dir}"
    ;;
  --status)
    show_status
    ;;
  *)
    echo "用法: $0 --ui <dist_dir> | --card <card_id> <card_dir> [--note <text>] | --backend <src_dir> | --status" >&2
    exit 2
    ;;
esac
