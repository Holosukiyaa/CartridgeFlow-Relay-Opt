# CartridgeFlow 运行台分平台部署目录（Windows / Linux）

本仓库按运行平台将运行台与桌面端交付清晰拆分为独立目录：

| 平台目录 | 形态与定位 | 核心产物 | 当前状态 |
| :--- | :--- | :--- | :---: |
| [`deploy/windows/`](./windows/README.md) | **Windows 主发行桌面端（作者设计台 + 客户运行台）**（Tauri 2 + React 19 Calm Studio，支持免打包本地浏览器联调与一键便携打包） | `cf-author.exe`<br/>`cf-runtime.exe`<br/>`cf-web-dev` | 主力发行线 |
| [`deploy/linux/`](./linux/README-holosukiya.md) | **Linux 无头运行台 + Web 守护服务**（Debian 13 + systemd + Cloudflare Tunnel） | `cartridgeflow-relay`（headless Web/CLI） | 持续研制中（下一阶段重点） |

> 说明：Windows 与 Linux 共享同一套 Rust 核心运行引擎（`platform/`、`studio/`、`runtime/`）与便携卡带包规范（`examples/packages/`），仅在壳层封装、本地路径/进程原语与外部服务部署方式上按平台隔离。早期 Pure Rust + GPUI 版本已归档至 GitHub 分支 `archive/gpui-native-desktop`。
