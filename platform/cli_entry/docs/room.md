# 命令行入口（B1）

终端执行 `cartridgeflow-relay ...` 时的顶层入口，解析参数并分发到各模块：

```text
CLI 参数 ─┬─▶ validate / package inspect / package prepare ─▶ C0 卡带与创作台
          ├─▶ serve ─────────────────────────────────────────▶ B2 运行侧 MCP 服务端
          ├─▶ serve-runtime / ctl ───────────────────────────▶ B6 无头运行服务与操控
          ├─▶ author-mcp --config <author.json> ─────────────▶ C3c 设计台外部 Agent MCP
          └─▶ demo-traces / prepare-demo ────────────────────▶ 端到端轨迹演练与演示准备
```

- `serve-runtime` 在 Linux/Windows 无界面服务器上 7×24 托管调度、Web 面板、产物/燃料账本、版本槽热更新与邮件提醒；`ctl` 提供 `usage`/`releases`/`reload`/`rollback` 等零锁操控。
- `author-mcp` 向外部 Agent 暴露 10 个设计台工具并与桌面窗口实时联动。
- **退出码契约**：0 成功，1 校验或服务失败，2 用法/参数错误。
