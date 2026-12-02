# 设计台前端总装（C3b）

专门承载作者设计台前端骨架、样式与状态编排，串联画布、透视检查器与外部 Agent 实时接入中心：

- **纯生产 IPC 通道（`ports/entry.js`）**：对接真实 Tauri `desktop_request`（`catalog` / `inspect` / `author_xray` / `author_agent_status` / `author_sync_draft` / `author_validate_draft` / `author_export_package`），无硬编码原型假数据。
- **外部 Agent 实时联动**：顶栏实时显示 Agent 连接胶囊，点击打开「Agent 接入」面板可一键复制 MCP 配置 JSON 与空白 AI 上手口令；外部 Agent 通过 `C3c` 修改插槽或草稿后，画布每 2.5 秒自动刷新并高亮变动节点。
- **FBP 子房装配**：纯草稿模型与 AI 微调指引拼装沉淀在 `code/impl.js`，通过 `ports/entry.js` 装配 `C3b1` 画布与 `C3b2` 检查器。
