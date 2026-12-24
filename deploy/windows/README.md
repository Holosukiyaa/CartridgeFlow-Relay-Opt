# CartridgeFlow · Windows 桌面端交付与开发套件

> **路线说明**：Windows 桌面主发行端统一收敛至 [`desktop/`](../../desktop/)（Tauri 2 + React 19 Calm Studio，`cf-author.exe` / `cf-runtime.exe`），同时提供零打包浏览器联调模式（`cf-web-dev` + `Vite`）。历史 Pure Rust + GPUI 版本及对应安装脚本已归档至 GitHub 分支 `archive/gpui-native-desktop`。

---

## 目录内容

- `package_tauri_desktop.ps1`：**主发行版**便携包脚本，打包 `desktop/target/release/cf-author.exe`、`cf-runtime.exe`、中文使用说明与 `SHA256SUMS.txt` 至 `target/release-pkg/`
- `templates/bindings.template.json`：Windows 本机工具角色绑定模板（严格遵循 `pass_env` 白名单与 `timeout_ms: 300000`）
- `templates/desk_cards.manifest.json`：旗舰卡带清单（含 `viral-kernel-forge`、`c2v-mechanism-studio`、`life-dungeon-studio`、`ai-radar-pulse`）

---

## 快速上手（Windows 10/11）

### 1. 环境准备
- Rust MSVC 工具链（`stable-x86_64-pc-windows-msvc`）
- Node.js 22+（运行或构建 `desktop/web` 前端）
- Python 3.12+（用于执行卡带内部 Python MCP 房间）
- 按需在 Windows 用户环境变量或 `%LOCALAPPDATA%\CartridgeFlow\local.env` 配置 `GEMINI_API_KEY`、`DEEPSEEK_API_KEY`（严禁写入仓库文件）

### 2. 免打包直接拉起 UI（结合本机卡带开发/预览）
```powershell
# 启动本地后端桥接（127.0.0.1:18421）
Push-Location desktop
cargo +stable-x86_64-pc-windows-msvc run --offline --locked --features web-dev --bin cf-web-dev -- `
  --author-config "$env:LOCALAPPDATA\Temp\cf-relay-opt-live\author-desk\author.json" `
  --runtime-config "..\target\live-runtime\runtime.json"
Pop-Location

# 启动 Vite 前端（127.0.0.1:5178），浏览器打开 /author.html 或 /runtime.html
Push-Location desktop\web; npm run dev; Pop-Location
```

### 3. 打包 Windows 便携发行包
```powershell
Push-Location desktop\web; npm test; npm run build; Pop-Location
Push-Location desktop
$env:TAURI_CONFIG = [System.IO.File]::ReadAllText("$PWD\tauri.author.conf.json", [System.Text.Encoding]::UTF8)
cargo +stable-x86_64-pc-windows-msvc build --offline --release --features author --bin cf-author
$env:TAURI_CONFIG = [System.IO.File]::ReadAllText("$PWD\tauri.runtime.conf.json", [System.Text.Encoding]::UTF8)
cargo +stable-x86_64-pc-windows-msvc build --offline --release --features runtime --bin cf-runtime
Pop-Location
powershell -ExecutionPolicy Bypass -File .\deploy\windows\package_tauri_desktop.ps1
```

---

## 与 Linux 版本的区别
- 本目录与 `desktop/` 为 **Windows 桌面版**（Tauri 2 + React 19 Calm Studio，支持双击零配置自举、实拍批注与本地流媒体直放）。
- Linux 服务器 7×24 挂机版位于 [`../linux/`](../linux/README-holosukiya.md)，采用无头守护进程（`B6` 托管 `R5` 网页）+ `ctl` CLI 操控，与本地桌面端共享同一套 `ClientDesk` 核心引擎。
