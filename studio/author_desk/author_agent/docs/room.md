# 设计台透视与代理控制（C3c）

把“作者看清内部实现”、“有界插槽/AI 现场生成边界”、“真实节点试跑闭环”与“外部 AI Agent 低成本控制设计台”收口到同一间房：

- **三档自由度、参数人话映射、内部数据流、人工接力声明、策略级预设与源码锚点（`code/impl.rs`）**：解析 `slots.json` 的三档自由度、`input_meta`（参数中文名、说明与枚举值人话注释）、`human_relay` 人工接力配置、`attached_vaults`（含 `media_vault` 跨卡带共享仓）、`anatomy`、`code_entry` 与自上而下 `internal_flow`（自动将子环节 `anchor_id` 1:1 映射到真实函数行号，旧卡带自动合成降级流）；统一读写校验 `presets.json`（`relay.presets/1`），并提供 `compile_preset_plan` 静态校验提前止步（`stop_after`）与受控旁路（`bypass`）合法性，绝不破坏卡带静态确定性。
- **零锁冲突双端桥接**：通过与 `runs_root` 同级的 `<runs_root>-agent-bridge.json` 原子同步 Agent 连接状态、最近调用日志、最新试跑编号、未处理人工批注计数与共享草稿（不污染 `R3a` 记录库目录），外部 Agent 随时通过 `cartridgeflow-relay author-mcp --config <author.json>` 接入，绝不与已打开的 `cf-author-native.exe` 抢占 `R3a` 排他锁。
- **低学习成本 10 工具 MCP + 自动可读性门禁（`ux_lint`）**：保持 10 工具简洁接口（`cf_desk_overview` / `cf_step_xray` / `cf_slot_read` / `cf_slot_upsert` / `cf_draft_update` 支持 `preset_upsert`/`preset_delete` / `cf_validate_and_export` / `cf_step_trial` 支持 `preset_id` 与 `stop_after` / `cf_trial_read` / `cf_trial_feedback` / `cf_trial_promote`）；内置 `audit_card_ux_contract` 与 `audit_trial_trace_ux`，在 `cf_desk_overview`、`cf_validate_and_export`、`cf_step_trial` 自动检查未加中文注释的枚举代号、缺少中文标题/说明的插槽、超长节点标题、未挂载的文档目录及 `data_trace` 截断省略号/未翻译代号，命中时直接写入 `ux_lint.issues` 与 `next_hint` 强制管家补齐。
- **薄门面连接层拆分（`ports/`）**：`entry.rs` 保留工作区读/写与设计台直调接口，stdio MCP 服务端（`AuthorMcpServer` 与 `serve_author_mcp`）拆至 `mcp_server.rs`。
