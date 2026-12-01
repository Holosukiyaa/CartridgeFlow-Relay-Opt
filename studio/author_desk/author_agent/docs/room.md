# 设计台透视与代理控制（C3c）

把“作者看清内部实现”、“有界插槽/AI 现场生成边界”与“外部 AI Agent 低成本控制设计台”收口到同一间房：

- **三档自由度与源码透视（`code/impl.rs`）**：解析 `slots.json`（`locked` 固定配方 / `slot` 有界插槽 / `vibe` AI 现场生成口），自动从 `server.py` 提取步骤函数源码片段与行号，并列出插槽样例 JSON 与必填字段契约。
- **零锁冲突双端桥接**：通过与 `runs_root` 同级的 `<runs_root>-agent-bridge.json` 原子同步 Agent 连接状态、最近调用日志与共享草稿（不污染 `R3a` 记录库目录），外部 Agent 随时通过 `cartridgeflow-relay author-mcp --config <author.json>` 接入，绝不与已打开的 `relay-author.exe` 抢占 `R3a` 排他锁。
- **低学习成本 6 工具 MCP**：`cf_desk_overview` → `cf_step_xray` / `cf_slot_read` → `cf_slot_upsert` / `cf_draft_update` → `cf_validate_and_export`，每次返回自带 `next_hint`，空白子代理无需读任何文档即可 3~5 步完成改稿与打包。
