# 代理驱动与会话宿主（C3e）

一句话职责：做设计台的「AI 原生引擎总控与会话托管层」——只保留 1 套内置极简兜底引擎，开放标准化 `relay.agent-driver/1` 驱动契约热插拔 `agy(ACP)` / `claude` / `codex` / `gemini` 与自定义 CLI/SDK，并由 CF 统一接管零污染特调挂载、断线续接、分支分叉与换引擎交接。

```text
GPUI 原生设计台 Agent 协同栏 / 外弹 CLI
  ──▶ C3 IPC ──▶ C3e 代理驱动与会话宿主
                   ├── 读取 C3c X-Ray + C3d 试跑血缘/批注 ──▶ 一跳 JSON 认知索引 & 护栏特调
                   ├── ACP v1 (agy) / stream-json (claude/codex) / cf-builtin ──▶ 实时流事件
                   └── <runs_root>-sessions/ ──▶ 会话账本 · 断点续接 · 换引擎交接单 · 自定义驱动
```

## 拿实际场景走一遍
作者在设计台点击「＋ 新建卡带」用一句话描述需求，或打开已有卡带并选择 `Antigravity (agy)`：点击发送或启动会话后，`C3e` 自动拉起 `agy acp --stdio`，在 `session/new` 里零污染挂载当前卡带的 `author-mcp`（10 工具）并自动合并加载用户本机 `~/.gemini/config/mcp_config.json` 中配置的外部 MCP（如 `gemini-media-studio` 全能制片工具包），同时通用探测卡带目录内自包含的 `skill/SKILL.md`、`api_config.json` 与 `PROGRESS.md` 并注入一跳索引与系统上下文，追加 CF 工程与创作者可读性铁律（禁污染平台底座、**先用一句连贯人话向用户确认流程结构再按房间原子节点 4～6 字短标题拆分**、必须补齐 `slots.json` 的 `input_meta` 中文枚举注释与插槽说明、试跑 `data_trace` 严禁 `…` 截断与英文代号、必过 `ux_lint` 零告警门禁、文档/Skill 目录直接挂平台原生 `kind: "docs_vault"` 免手写 HTML、每次修改后主动调用 `cf_step_trial` 真实试跑，以及面向外部生图/生视频协作的原生 `human_relay` 人工接力节点与 `media_vault` 跨卡带共享媒体仓），把画布拾取元素、未解决 BBox 批注与参考图一并送入；`session/prompt` 采用**活跃度续期超时**（流式输出/工具调用期间自动续期，绝不误超时卡死思考态）并将本轮思考过程与全部工具调用记录持久化写入 `messages.jsonl`（取消/异常时亦保留已生成的半截回复）。会话起点自动存档 `#0` 初始底稿检查点，每轮 Agent 回复完毕或流程变动自动在 `<runs_root>-sessions/checkpoints/<card_id>/<cp_id>/` 落盘 **100% 完整时间点检查点**（全文无损 `messages.jsonl`、卡带目录源码与配置快照 `workspace/`、`state.json` 及通过原生 ACP `session/fork` 冻结的不可变 `native_session_id`；升级前旧会话则由 `list_checkpoints` 自动按逐轮切分补齐）；调用 `restore_checkpoint` 时原子还原卡带磁盘源码（跳过并保留 `out/` 缓存）、重算 X-Ray、100% 原文写回全部对话与回复、原生 `session/resume` 冻结记忆并立刻 `session/fork` 独立工作副本（保护冻结快照永不被污染，非 fork 驱动则注入 100% 原文回溯上下文），重启断连后支持 `silent=true` 静默无感续接。

## 边界与容错
- **原生 `/` 斜杠命令双层路由与实时元数据**：ACP 会话自动采集订阅等级（`_meta.antigravity.tier`）、实时模型/思考深度/执行模式（`models`/`modes`/`configOptions`）、上下文占用（`usage_update`）、动态 Agent 命令（`available_commands_update`）与认证能力（`authMethods`/`auth.logout`）。宿主侧本地拦截 `/usage`、`/sessions`、`/resume`、`/model`、`/mode`、`/login`、`/logout`、`/status`、`/clear`、`/help`（零 LLM Token 消耗，不发给模型瞎回复），并支持实时 `session/set_model` / `session/set_mode` / `session/set_config_option`、`session/list` 接管原生历史会话、以及驱动原生 `/plan`/`/compact`/`/goal` 等透传执行。
- 会话账本、完整时间点检查点与临时配置统一落在 `<runs_root>-sessions/`，与 `R3a` 正式存证库物理隔离，绝不改写用户全局 CLI 配置文件；源码快照严格拒绝符号链接与目录穿越并跳过 `out/`、`__pycache__/` 等缓存目录。
- 支持 `card_dev`（卡带开发档，默认）与 `safe_tune`（安全微调档）一键切换；提供 `agent_session_delete` 安全删除对话并级联清理其检查点目录与子分支会话；关窗时有界终止全部托管子进程，绝不留孤儿进程。
- **门面拆分（`v1.0.0-beta.2`）**：原 3,084 行 `ports/entry.rs` 按职责拆分为 `entry.rs`（370 行核心生命周期与查询）+ `session_ops.rs` / `prompt_ops.rs` / `slash_ops.rs` / `checkpoint_ops.rs`，降低单文件认知负担。
