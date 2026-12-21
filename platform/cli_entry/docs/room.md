# 命令行入口（B1）

在终端里敲 `cartridgeflow-relay ...` 时，最先接话的就是这间房，把命令准确分发给对应大厅：

```
CLI 参数 ─┬─▶ validate / package inspect / package prepare ─▶ C0 卡带与创作台
          ├─▶ serve ─────────────────────────────────────────▶ B2 运行侧 MCP 服务端
          ├─▶ serve-runtime / ctl ───────────────────────────▶ B6 无头运行服务与通知
          ├─▶ author-mcp --config <author.json> ─────────────▶ C3c 作者设计台外部 Agent MCP
          └─▶ demo-traces / prepare-demo ────────────────────▶ 端到端轨迹演练与原生双桌面（cf-author-native / cf-runtime-native）目录准备
```

`serve-runtime` 让运行台无需桌面窗口直接在 Linux VPS 上 7×24 托管调度、网页、新闻/成片库、资源燃料账本、远程版本槽热更新与 QQ 邮箱提醒，`ctl` 提供 `usage`/`releases`/`reload`/`rollback` 等零锁冲突纯命令行操控；`author-mcp` 子命令让外部 AI Agent 用 10 个低学习成本工具控制设计台并与桌面窗口实时同步。参数错误返回退出码 2，校验或服务失败返回退出码 1。
