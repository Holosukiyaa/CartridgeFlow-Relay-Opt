# 作者开发台（C3）

纯 Rust 侧作者桌面总控房间，下设五路独立子房协同工作：

- **后端编排与打包（`C3a 卡带编排与导出`）**：承接 `author_validate_draft` 与 `author_export_package`，串联 `C1` 规则校验与 `C2a` 便携包整包复验。
- **独立前端界面（`C3b 设计台前端总装` → `C3b1` 画布 / `C3b2` 检查器 / `C3b3` 单步试跑台 / `C3b4` 浮层 / `C3b5` AI 原生协同与拾取）**：以独立房间承载 Gray2/Gray3 暖纸编辑风设计台，纯生产 IPC 接入。
- **透视与外部代理控制（`C3c 设计台透视与代理控制`）**：承接 `author_xray / author_agent_status / author_slot_upsert / author_sync_draft`，把三档自由度源码透视与外部 AI Agent 的 10 工具 MCP 控制实时同步到设计台。
- **真实节点试跑实验室（`C3d 节点试跑实验室`）**：承接 `author_step_trial / author_trial_list / author_trial_read / author_trial_annotate / author_trial_promote`，在不污染 `R3a` 正式存证库的前提下打通真实单步出图、并排/叠图对比、人类框选批注与一键转正锁定。
- **代理驱动与会话宿主（`C3e 代理驱动与会话宿主`）**：承接 `agent_*` 全部请求（含 `agent_commands_list`、`agent_slash_exec`、`agent_session_set_config`、`agent_session_attach_native`）与 `relay:agent_event` 实时流推送（含 `session_meta_updated`），提供可插拔 Driver SDK（`cf-builtin` 极简兜底 + `agy` ACP 标杆 + `claude` / `codex` / `gemini` / 自定义驱动）、原生 `/` 斜杠命令双层路由（用量/会话/账号登入登出/实时切模型）、零污染会话级 `author-mcp` 挂载、断点续接、分支分叉、跨引擎交接单与外弹特调 CLI 终端，关窗时有界清理全部子进程。
