# 设计台透视与代理控制（C3c）

收口作者源码透视（X-Ray）、三档自由度契约、策略预设与外部 Agent `author-mcp` 服务：

- **契约与源码锚点**：解析 `slots.json` 的 `locked`/`slot`/`vibe` 自由度、`input_meta` 中文标注、`human_relay`、`attached_vaults` 与 `internal_flow` 函数行号映射；统一读写校验 `presets.json` 并静态校验 `stop_after`/`bypass` 合法性。
- **零锁双端桥接**：经同级 `<runs_root>-agent-bridge.json` 原子同步 Agent 状态、调用日志、最新试跑与草稿，不污染也不抢占 `R3a` 排他锁。
- **10 工具 MCP + `ux_lint`**：对外暴露 overview/xray/slot/draft/export/trial/feedback/promote 共 10 工具，自动拦截未翻译英文代号、省略号截断与缺说明插槽。
- **门面拆分**：`ports/entry.rs` 负责直调读写，`ports/mcp_server.rs` 专管 stdio MCP 服务。
