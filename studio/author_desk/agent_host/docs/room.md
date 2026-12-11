# 代理驱动与会话宿主（C3e）

一句话职责：做设计台的「AI 原生引擎总控与会话托管层」——只保留 1 套内置极简兜底引擎，开放标准化 `relay.agent-driver/1` 驱动契约热插拔 `agy(ACP)` / `claude` / `codex` / `gemini` 与自定义 CLI/SDK，并由 CF 统一接管零污染特调挂载、断线续接、分支分叉与换引擎交接。

```text
C3b5 默认 Agent 视图 / 外弹 CLI
  ──▶ C3 IPC ──▶ C3e 代理驱动与会话宿主
                   ├── 读取 C3c X-Ray + C3d 试跑血缘/批注 ──▶ 一跳 JSON 认知索引 & 护栏特调
                   ├── ACP v1 (agy) / stream-json (claude/codex) / cf-builtin ──▶ 实时流事件
                   └── <runs_root>-sessions/ ──▶ 会话账本 · 断点续接 · 换引擎交接单 · 自定义驱动
```

## 拿实际场景走一遍
作者在设计台点击「＋ 新建卡带」用一句话描述需求，或打开已有卡带并选择 `Antigravity (agy)`：点击发送或启动会话后，`C3e` 自动拉起 `agy acp --stdio`，在 `session/new` 里零污染挂载当前卡带的 `author-mcp`（10 工具）并追加 CF 纪律护栏（禁污染平台底座、**Figma 级即时反馈铁律：每次修改节点/脚本/插槽后自动调用 `cf_step_trial` 真实试跑**让底部真结果舞台与右侧 100% 真数据驱动的视觉解剖同步刷新，严禁在 `slots.json` 编造假样例数据，并同步维护 `anatomy` 与 `code_entry.interface_spec`），把画布拾取元素、未解决 BBox 批注与参考图一并送入；若服务端意外重启，`C3e` 感知断连并保留检查点，作者一点「断点续接」即可用 `session/resume` 接回；若中途切换到 `Claude Code` 或内置引擎，自动生成结构化交接单续跑。

## 边界与容错
- **原生 `/` 斜杠命令双层路由与实时元数据**：ACP 会话自动采集订阅等级（`_meta.antigravity.tier`）、实时模型/思考深度/执行模式（`models`/`modes`/`configOptions`）、上下文占用（`usage_update`）、动态 Agent 命令（`available_commands_update`）与认证能力（`authMethods`/`auth.logout`）。宿主侧本地拦截 `/usage`、`/sessions`、`/resume`、`/model`、`/mode`、`/login`、`/logout`、`/status`、`/clear`、`/help`（零 LLM Token 消耗，不发给模型瞎回复），并支持实时 `session/set_model` / `session/set_mode` / `session/set_config_option`、`session/list` 接管原生历史会话、以及驱动原生 `/plan`/`/compact`/`/goal` 等透传执行。
- 会话账本与临时配置统一落在 `<runs_root>-sessions/`，与 `R3a` 正式存证库物理隔离，绝不改写用户全局 CLI 配置文件。
- 支持 `card_dev`（卡带开发档，默认）与 `safe_tune`（安全微调档）一键切换；关窗时有界终止全部托管子进程，绝不留孤儿进程。
