# 设计台透视与代理控制（C3c）

把“作者看清内部实现”、“有界插槽/AI 现场生成边界”、“真实节点试跑闭环”与“外部 AI Agent 低成本控制设计台”收口到同一间房：

- **三档自由度、真视觉解剖、单节点代码入口与松管外挂仓透视（`code/impl.rs`）**：解析 `slots.json` 的三档自由度（`locked`/`slot`/`vibe`）、无生命周期松管外挂仓（`attached_vaults`）、单节点真视觉解剖声明（`anatomy`）与单节点专业代码及企业接口规范入口（`code_entry`，含子函数 `anchors` 自动行号解析与 `interface_spec`）；另提供沙箱只读 `read_card_code_file` 接口（严格校验目录边界与 512KB 上限，拒绝越界遍历）供设计台专属源码追踪浮层调用。
- **零锁冲突双端桥接**：通过与 `runs_root` 同级的 `<runs_root>-agent-bridge.json` 原子同步 Agent 连接状态、最近调用日志、最新试跑编号、未处理人工批注计数与共享草稿（不污染 `R3a` 记录库目录），外部 Agent 随时通过 `cartridgeflow-relay author-mcp --config <author.json>` 接入，绝不与已打开的 `relay-author.exe` 抢占 `R3a` 排他锁。
- **低学习成本 10 工具 MCP**：除原有的 `cf_desk_overview` / `cf_step_xray` / `cf_slot_read` / `cf_slot_upsert` / `cf_draft_update` / `cf_validate_and_export` 外，现已接入 `C3d` 补齐 `cf_step_trial`（直出 MCP `ImageContent` 预览图、未脱敏报错与 `stderr` 尾行、上游锁定/最近继承、向下级联与参数扫频）、`cf_trial_read`（按需查历史与完整日志）、`cf_trial_feedback`（读取人类框选批注坐标与意见）与 `cf_trial_promote`（一键转正锁定并写 `CHANGELOG.md`），每次返回自带 `next_hint`。
