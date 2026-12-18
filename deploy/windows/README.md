# CartridgeFlow · Windows 运行台与作者开发台（Windows Edition）

本目录为 **Windows 平台专用**的运行台（Client Runtime Desk）与作者开发台（Author Desk）构建、配置初始化与启动套件。源码位于仓库根目录的 `desktop/`、`runtime/` 与 `studio/`，预编译二进制不直接塞入 Git 历史（建议通过下方脚本本地一键编译，或发布至 GitHub Releases）。

---

## 目录内容

- `build_windows_desks.ps1`：一键编译 Windows 三件套（`cartridgeflow-relay.exe`、`relay-author.exe`、`relay-runtime.exe`）
- `launch_windows_desks.ps1`：一键初始化工作目录、同步卡带并启动 Windows 作者开发台 / 客户运行台
- `templates/bindings.template.json`：Windows 本机工具角色绑定模板（严格遵循 `pass_env` 白名单与 `timeout_ms: 300000`）
- `templates/desk_cards.manifest.json`：旗舰卡带清单（含 `viral-kernel-forge`、`c2v-mechanism-studio`、`life-dungeon-studio`、`ai-radar-pulse`）

---

## 快速上手（Windows 10/11）

### 1. 环境准备
- Rust MSVC 工具链（`stable-x86_64-pc-windows-msvc`）与 Windows WebView2 Runtime（Win11 自带）
- Python 3.12+（用于执行卡带内部 Python MCP 房间）
- 按需在 Windows 用户环境变量配置 `GEMINI_API_KEY`、`DEEPSEEK_API_KEY`（严禁写入仓库文件）

### 2. 一键编译 Windows 运行台与作者台
```powershell
powershell -ExecutionPolicy Bypass -File .\deploy\windows\build_windows_desks.ps1 -Profile release
```

### 3. 一键启动 Windows 双桌面台
```powershell
# 同时启动作者开发台 + 客户运行台（默认写入 %LOCALAPPDATA%\CartridgeFlow-Relay\windows-desk）
powershell -ExecutionPolicy Bypass -File .\deploy\windows\launch_windows_desks.ps1 -Role both -Profile release

# 仅启动客户运行台
powershell -ExecutionPolicy Bypass -File .\deploy\windows\launch_windows_desks.ps1 -Role runtime -Profile release
```

---

## 与 Linux 版本的区别
- 本目录为 **Windows 桌面版**（Tauri + WebView2 图形窗口，支持本地直接拖拽/试跑/预览图片与成片、调用 Windows 字体与环境变量）。
- Linux 服务器 7×24 挂机版位于 [`../linux/`](../linux/README-holosukiya.md)，采用无头守护进程 + Web 控制台 + CLI 操控，与本目录完全隔离互不干扰。
