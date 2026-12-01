# 命令行入口（B1）

在终端里敲 `cartridgeflow-relay ...` 时，最先接话的就是这间房，把命令准确分发给对应大厅：

```
CLI 参数 ─┬─▶ validate / package inspect / package prepare ─▶ C0 卡带与创作台
          ├─▶ serve ─────────────────────────────────────────▶ B2 运行侧 MCP 服务端
          ├─▶ author-mcp --config <author.json> ─────────────▶ C3c 作者设计台外部 Agent MCP
          └─▶ demo-traces / prepare-demo ────────────────────▶ 端到端轨迹演练与桌面目录准备
```

新增 `author-mcp` 子命令让外部 AI Agent 用 6 个低学习成本工具控制设计台并与打开的桌面窗口零锁冲突实时同步；`demo-traces` 现已覆盖全部 8 个真实端到端轨迹场景（含 `author-agent-xray` 点亮 `C3c`）。参数错误返回退出码 2，校验或服务失败返回退出码 1。
