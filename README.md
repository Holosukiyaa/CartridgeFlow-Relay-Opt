# CF-Relay · 房间式可观测工程

这是 `CartridgeFlow-Relay` 按**房间式可观测施工框架**彻底拆解重构后的新工程（原 `Code/CartridgeFlow-Relay` 保留未动）。

- **全景结构图与轨迹亮灯**：双击打开 [index.html](index.html)
- **拆分理由与三格铁律**：阅读 [ARCHITECTURE.md](ARCHITECTURE.md)

## 房间分工一览（3 大模块 / 43 间房）

- **接口与底座（B 族 · 7 间房）**：`B0 接口与底座`、`B1 命令行入口`、`B2 MCP服务端`、`B3 严格JSON与摘要`、`B4 安全路径与系统原语`、`B5 运行事件与轨迹`、`B6 无头运行服务与通知`。
- **卡带与创作台（C 族 · 16 间房）**：`C0 卡带与创作台`、`C1 卡带规则校验`、`C2 目录卡带管理（C2a 整包检查 / C2b 本机准备）`、`C3 作者开发台（C3a 卡带编排与导出 / C3b 设计台前端总装 → C3b1~C3b5 / C3c 设计台透视与代理控制 / C3d 节点试跑实验室 / C3e 代理驱动与会话宿主）`。
- **运行台（R 族 · 20 间房）**：`R0 运行台`、`R1 本机授权与绑定`、`R2 单轮执行引擎（R2a~R2e）`、`R3 持久保险库（R3a 运行记录库 / R3b 文件产物库）`、`R4 运行实例与管家（R4a~R4e）`、`R5 客户运行台（R5a 单次运行舞台 / R5b 长期实例守护台）`。

## 运行台分平台目录（Windows / Linux）

- **Windows 桌面版运行台 + 作者开发台**：[`deploy/windows/`](deploy/windows/README.md)（配合 `desktop/` Tauri 桌面壳、`runtime/` 运行台与 `studio/` 作者台源码，提供一键编译脚本 `build_windows_desks.ps1`、启动脚本 `launch_windows_desks.ps1` 与脱敏配置模板）
- **Linux 无头运行台 + Web 守护服务**：[`deploy/linux/`](deploy/linux/README-holosukiya.md)（Debian 13 + systemd + Cloudflare Tunnel，持续研制中）
- **平台总览**：[`deploy/README.md`](deploy/README.md)

## 内置旗舰内容工厂卡带（`examples/packages/`）

- `viral-kernel-forge`：爆款作品选题与 C2V 做法逆向复刻厂（上游原料蓄水池）
- `c2v-mechanism-studio`：C2V 程序化机制动画制片厂（16:9 / 9:16 30fps 动态科普动画）
- `life-dungeon-studio`：人生副本 V2 · 原料消料与锁脸漫剧制片厂（6 套高质原料仓 + 5 大铁律门禁 + Nano Banana 3 锁脸 12 镜 + 第 5 幕硬静音）
- `ai-radar-pulse` / `ai-radar-daily-brief` / `ai-daily-brief`：AI 前沿 24h 溯源雷达与自动日更制片管线

## 常用命令

```powershell
# 编译并运行全部 Rust 集成与边界测试（完全离线）
cargo test --offline --locked

# 启动作者设计台外部 Agent stdio MCP 服务（与打开的桌面设计台零锁冲突联动）
cargo run --offline --locked -- author-mcp --config <author.json>

# 生成真实运行轨迹（点亮全景图）
cargo run --offline --locked -- demo-traces traces

# 刷新全景结构图数据
python -B tools/build_viewer_data.py

# 运行 Rust/JS/Python 跨房边界与文档保鲜施工体检
python -B tools/health_check.py
```
