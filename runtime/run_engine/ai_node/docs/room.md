# AI节点适配器（R2e）

把 MIT 开源轻量 Rust Agent SDK（`rig-core` + `rig-agent 0.47.1`）装进带护栏的透明盒子，服务两大场景：

- **卡带内 AI 节点**：在作者预设白名单内做有界选择或汇总（`max_turns ≤ 8`），宿主逐项核验候选调用，绝不越界。
- **管家推理引擎（供 `R4d`）**：
  - 多轮外部模型直连（兼容 OpenAI-Compatible 与 Anthropic，适配 DeepSeek/中转站/Ollama）；
  - 可选**空目录只读沙箱 Agent CLI**（`agy` ACP v1、`claude-code`、`codex`、`gemini-cli` 与自定义命令）：零 MCP 挂载，ACP 层自动拒绝一切 `session/request_permission` 越权申请并计数。
- **HTTPS 调用加固**：密钥与 Header 仅经 `curl -K -` stdin 传入并拦截 `\r`/`\n`/`\0` 防注入；请求体多目录回退写 PID+原子序号临时文件并 RAII 清理；Windows 下 `CREATE_NO_WINDOW` 静默执行。
