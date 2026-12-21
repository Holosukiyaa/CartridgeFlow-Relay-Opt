# CartridgeFlow · Windows 原生运行台与作者开发台（Pure Rust + GPUI）

本目录为 **Windows 平台专用**的原生双端（客户运行台 `cf-runtime-native.exe` 与作者设计台 `cf-author-native.exe`）构建、商业安装打包与启动套件。原生界面源码位于仓库顶层的 [`native-desktop/`](../../native-desktop/README.md)，进程内直连 `cartridgeflow-relay` 核心引擎（**零 WebView2 / 零 Electron / 零 Chromium**）。

> 旧版 Tauri + WebView2 桌面壳（`desktop/`）与旧作者台 Web 前端（`C3b`）已正式退役。

---

## 目录内容

- `build_commercial_installer.ps1`：一键编译 Windows release 原生双端（`cf-runtime-native.exe` / `cf-author-native.exe`），组装便携安装 ZIP 并按需调用 Inno Setup（`ISCC.exe`）生成单文件 Setup EXE
- `launch_native_desks.ps1`：一键启动本地 GPUI 原生作者设计台与客户运行台（若未指定且无默认实盘配置，自动进入零参数自举模式初始化 `%LOCALAPPDATA%\CartridgeFlow\workspace\`）
- `installer/`：`Install-CartridgeFlow.ps1`、`Uninstall-CartridgeFlow.ps1` 与 `CartridgeFlow.iss`（支持免 UAC 安装、桌面/开始菜单快捷方式、`.cfcard` 双击关联与标准卸载项）
- `templates/bindings.template.json`：Windows 本机工具角色绑定模板（严格遵循 `pass_env` 白名单与 `timeout_ms: 300000`）
- `templates/desk_cards.manifest.json`：旗舰卡带清单（含 `viral-kernel-forge`、`c2v-mechanism-studio`、`life-dungeon-studio`、`ai-radar-pulse`）

---

## 快速上手（Windows 10/11）

### 1. 环境准备
- Rust MSVC 工具链（`stable-x86_64-pc-windows-msvc`）——无需 WebView2 Runtime
- Python 3.12+（用于执行卡带内部 Python MCP 房间）
- 按需在 Windows 用户环境变量或 `%LOCALAPPDATA%\CartridgeFlow\local.env` 配置 `GEMINI_API_KEY`、`DEEPSEEK_API_KEY`（严禁写入仓库文件）

### 2. 一键编译与商业打包
```powershell
powershell -ExecutionPolicy Bypass -File .\deploy\windows\build_commercial_installer.ps1
```

### 3. 一键启动原生双端
```powershell
# 同时启动作者设计台 + 客户运行台
powershell -ExecutionPolicy Bypass -File .\deploy\windows\launch_native_desks.ps1 -Mode both

# 仅启动客户运行台
powershell -ExecutionPolicy Bypass -File .\deploy\windows\launch_native_desks.ps1 -Mode runtime
```

---

## 与 Linux 版本的区别
- 本目录与 `native-desktop/` 为 **Windows 原生桌面版**（Pure Rust + GPUI DirectX 11，支持双击零参数自举、`.cfcard` 卡带导入、大图实拍批注与唤起系统播放器）。
- Linux 服务器 7×24 挂机版位于 [`../linux/`](../linux/README-holosukiya.md)，采用无头守护进程（`B6` 托管 `R5` 网页）+ `ctl` CLI 操控，与本地原生桌面共享同一套 `ClientDesk` 核心引擎。
