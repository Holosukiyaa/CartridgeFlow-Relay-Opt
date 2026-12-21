# CartridgeFlow 运行台分平台部署目录（Windows / Linux）

本仓库按运行平台将运行台与桌面端交付清晰拆分为独立目录：

| 平台目录 | 形态与定位 | 核心产物 | 当前状态 |
| :--- | :--- | :--- | :---: |
| [`deploy/windows/`](./windows/README.md) | **Windows 原生桌面版运行台 + 作者开发台**（Pure Rust + GPUI，零 WebView2，支持双击自举与 `.cfcard` 安装器） | `cartridgeflow-relay.exe`<br>`cf-author-native.exe`<br>`cf-runtime-native.exe` | 已实战跑通（主力生产） |
| [`deploy/linux/`](./linux/README-holosukiya.md) | **Linux 无头运行台 + Web 守护服务**（Debian 13 + systemd + Cloudflare Tunnel） | `cartridgeflow-relay`（headless Web/CLI） | 持续研制中（下一阶段重点） |

> 说明：Windows 与 Linux 共享同一套 Rust 核心运行引擎（`platform/`、`studio/`、`runtime/`）与便携卡带包规范（`examples/packages/`），仅在壳层封装、本地路径/进程原语与外部服务部署方式上按平台隔离。
