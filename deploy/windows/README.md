# CartridgeFlow · Windows 桌面端构建与打包套件

> **路线收敛说明**：自 `v1.0.0-beta.2` 起，Windows 桌面**主发行端**为 [`desktop/`](../../desktop/)（Tauri 2 + React 19 Calm Studio，`cf-author.exe` / `cf-runtime.exe`，通过本目录 `package_tauri_desktop.ps1` 打包便携 ZIP）；原 Pure Rust + GPUI 版本（[`native-desktop/`](../../native-desktop/README.md)）已**冻结保留为备份/实验端**，历史脚本保留在下方供参考。

> 历史背景：以下脚本原为 GPUI 原生双端（`cf-runtime-native.exe` 与 `cf-author-native.exe`，**零 WebView2**）编写。

---

## 目录内容

- `package_tauri_desktop.ps1`：**主发行版**便携包脚本，打包 `desktop/target/release/cf-author.exe`、`cf-runtime.exe`、中文使用说明与 `SHA256SUMS.txt` 至 `target/release-pkg/`
- `build_commercial_installer.ps1`：GPUI 备份端打包脚本（编译 `cf-runtime-native.exe` / `cf-author-native.exe`）
- `launch_native_desks.ps1`：GPUI 备份端启动脚本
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
