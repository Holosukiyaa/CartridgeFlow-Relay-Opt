# 命令行入口（B1）

在终端里敲 `cartridgeflow-relay ...` 时，最先接话的就是这间房，把命令准确分发给对应大厅：

```
CLI 参数 ─┬─▶ validate / package inspect / package prepare ─▶ C0 卡带与创作台
          ├─▶ serve ─────────────────────────────────────────▶ B2 运行侧 MCP 服务端
          ├─▶ author-mcp --config <author.json> ─────────────▶ C3c 作者设计台外部 Agent MCP
          └─▶ demo-traces / prepare-demo ────────────────────▶ 端到端轨迹演练与桌面目录准备
```

`author-mcp` 子命令让外部 AI Agent 用 10 个低学习成本工具控制设计台（含真实节点试跑、预览图直出、批注反馈与一键转正锁定）并与打开的桌面窗口零锁冲突实时同步；内置测试服务 `--internal-quote-mcp` 同步提供 `quote_print` 与带 PNG 预览图的 `quote_preview` 供全链路自动化验证。参数错误返回退出码 2，校验或服务失败返回退出码 1。
