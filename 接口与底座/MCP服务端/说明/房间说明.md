# MCP服务端（B2）

当外部 AI 宿主或工具链通过标准输入输出（stdio）连上 Relay 时，由这间房按 MCP `2025-11-25` 协议接待。

```
stdin ─▶ 透明 EOF 观测器 ─▶ rmcp 协议分派 ─┬─▶ relay_spec / card_read / card_validate (只读)
                                            ├─▶ relay_run (仅 --bindings 显式开启)
                                            └─▶ relay_run_read (仅 --runs-root 显式开启)
```

默认情况下它只开放 3 个纯只读工具；只有明确给了 `--bindings`，才会把 `relay_run` 摆上台面。

一旦检测到客户端关闭了 stdin，它会立刻通知引擎收尾，并在 5.5 秒内确认所有子进程退场；要是清理没确认，绝不以“正常退出”蒙混过关。
