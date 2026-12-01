# CF-Relay · 房间式可观测工程

这是 `CartridgeFlow-Relay` 按**房间式可观测施工框架**彻底拆解重构后的新工程（原 `Code/CartridgeFlow-Relay` 保留未动）。

- **全景结构图与轨迹亮灯**：双击打开 [index.html](index.html)
- **拆分理由与三格铁律**：阅读 [ARCHITECTURE.md](ARCHITECTURE.md)

## 房间分工一览（3 大模块 / 35 间房）

- **接口与底座（B 族 · 6 间房）**：`B0 接口与底座`、`B1 命令行入口`、`B2 MCP服务端`、`B3 严格JSON与摘要`、`B4 安全路径与系统原语`、`B5 运行事件与轨迹`。
- **卡带与创作台（C 族 · 11 间房）**：`C0 卡带与创作台`、`C1 卡带规则校验`、`C2 目录卡带管理（C2a 整包检查 / C2b 本机准备）`、`C3 作者开发台（C3a 卡带编排与导出 / C3b 设计台前端总装 → C3b1 蓝图自由画布、C3b2 节点与边界检查器 / C3c 设计台透视与代理控制）`。
- **运行台（R 族 · 18 间房）**：`R0 运行台`、`R1 本机授权与绑定`、`R2 单轮执行引擎（R2a 准入与幂等 / R2b 预检与进程监管 / R2c 按步执行器 / R2d 取消与有界清理 / R2e AI节点适配器）`、`R3 持久保险库（R3a 运行记录库 / R3b 文件产物库）`、`R4 运行实例与管家（R4a 轻量策略层 / R4b 实例与独立记忆 / R4c 触发与恢复调度 / R4d 实例管家 / R4e 单次运行会话）`、`R5 客户运行台`。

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
