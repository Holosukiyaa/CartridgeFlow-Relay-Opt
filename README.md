# CF-Relay · 房间式可观测工程

这是 `CartridgeFlow-Relay` 按**房间式可观测施工框架**彻底拆解重构后的新工程（原 `Code/CartridgeFlow-Relay` 保留未动）。

- **全景结构图与轨迹亮灯**：双击打开 [index.html](index.html)
- **拆分理由与黑盒对照**：阅读 [为什么分成这些房间](ARCHITECTURE.md)

## 房间分工一览（3 大模块 / 19 间房）

- **卡带与创作台**：`卡带规则校验`、`目录卡带管理（整包检查 / 本机准备）`，以及第 2 步接入的 `作者开发台` 骨架。
- **运行台**：`本机授权与绑定`、彻底拆散原 820 行 `run.rs` 的 `单轮执行引擎（准入与幂等 / 预检与进程监管 / 按步执行器 / 取消与有界清理）`、`持久保险库（运行记录库 / 文件产物库）`，以及后续阶段的 `运行实例与管家` 和 `客户运行台` 骨架。
- **接口与底座**：`命令行入口`、`MCP 服务端`，以及消灭原工程 5 处重复复制的 `严格 JSON 与摘要`、`安全路径与系统原语`、`运行事件与轨迹`。

## 常用命令

```powershell
# 编译并运行全部 Rust 单元测试与集成测试（完全离线）
cargo test --offline --locked

# 生成 4 组真实运行轨迹（含真实 print-quote 报价 MCP 端到端链路）
cargo run --offline --locked -- demo-traces 演示结果

# 刷新全景结构图数据
python -B tools/build_viewer_data.py

# 运行 Rust + 文档保鲜施工体检
python -B tools/health_check.py
```
