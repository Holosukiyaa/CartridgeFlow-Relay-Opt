# 作者开发台（C3）

纯 Rust 侧作者桌面总控房间，下设五路独立子房协同工作：

- **后端编排、新建与一键部署（`C3a 卡带编排与导出`）**：承接 `author_validate_draft`、`author_export_package`、`author_card_scaffold`（一句话新建可真跑骨架卡带并自动更新 `bindings.json` / `author.json`）与 `author_deploy_to_runtime`（一键部署到本机运行台 `runtime.json`），支持多卡带目录解析且无需重启设计台即可真跑。
- **内置本机回环预览与外挂仓桥接（`code/impl.rs`）**：按需启动仅绑定 `127.0.0.1:0` 的轻量零依赖 HTTP 服务，承接 `author_vault_open`（在设计台内全屏内嵌运行 60FPS `Motion Lab` 等无生命周期松管仓）与真实试跑音视频的 Range 206 流式播放（`media_links`）。
- **独立前端界面（`C3b 设计台前端总装` → `C3b1` 满高画布与外挂仓 / `C3b2` 真视觉解剖与参数源码栏 / `C3b3` 底部宽屏真实试跑舞台 / `C3b4` 新建·部署·外挂仓·单节点专业代码浮层 / `C3b5` AI 原生协同与拾取）**：采用「左 AI 代理 → 中上满高画布与虚线松管仓 + 中下宽屏真试跑舞台 → 右真视觉解剖与单节点代码入口」布局。
- **透视与外部代理控制（`C3c 设计台透视与代理控制`）**：承接 `author_xray / author_read_code_file / author_agent_status / author_slot_upsert / author_sync_draft`，把三档自由度源码透视、单节点真视觉解剖（`anatomy`）、单节点专业代码与企业接口契约入口（`code_entry`）及外部 AI Agent 的 10 工具 MCP 控制实时同步到设计台。
- **真实节点试跑实验室（`C3d 节点试跑实验室`）**：承接 `author_step_trial / author_trial_list / author_trial_read / author_trial_annotate / author_trial_promote`，在不污染 `R3a` 正式存证库的前提下打通真实单步出图、并排/叠图对比、人类框选批注与一键转正锁定。
- **代理驱动与会话宿主（`C3e 代理驱动与会话宿主`）**：承接 `agent_*` 全部请求（含 `agent_commands_list`、`agent_slash_exec`、`agent_session_set_config`、`agent_session_attach_native`）与 `relay:agent_event` 实时流推送（含 `session_meta_updated`），提供可插拔 Driver SDK（`cf-builtin` 极简兜底 + `agy` ACP 标杆 + `claude` / `codex` / `gemini` / 自定义驱动）、原生 `/` 斜杠命令双层路由（用量/会话/账号登入登出/实时切模型）、零污染会话级 `author-mcp` 挂载、断点续接、分支分叉、跨引擎交接单与外弹特调 CLI 终端，关窗时有界清理全部子进程。
