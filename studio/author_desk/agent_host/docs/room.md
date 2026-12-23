# 代理驱动与会话宿主（C3e）

设计台 AI 原生引擎总控与会话托管层：内置极简兜底引擎（`cf-builtin`），经 `relay.agent-driver/1` 热插拔 `agy(ACP)`/`claude`/`codex`/`gemini` 及自定义驱动，统一管挂载、续接、检查点与交接。

- **零污染特调**：会话启动时挂载当前卡带 `author-mcp`（10 工具）并合并用户全局外部 MCP，自动探测卡带 `SKILL.md`/`api_config.json`/`PROGRESS.md` 与 `C3c` X-Ray、`C3d` 血缘批注拼装一跳 JSON 索引；流式输出按活跃度续期防误超时。
- **完整时间点检查点**：每轮落盘 `messages.jsonl`、卡带源码快照（跳过 `out/` 与符号链接）、`state.json` 与 ACP `session/fork` 冻结记忆；还原时原子写回源码并 `fork` 独立副本保护原快照。
- **斜杠命令与隔离**：本地零 Token 拦截 `/usage`/`/sessions`/`/resume`/`/model`/`/mode`/`/login`/`/logout`/`/status`/`/clear`/`/help`，透传原生命令；状态落 `<runs_root>-sessions/` 与 `R3a` 隔离，关窗有界终止子进程。
