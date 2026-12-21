# CartridgeFlow UI 重构前全量代码功能映射与验收测试路径清单（Parity Spec v1.0）

> [!NOTE]
> **退役说明**：GPUI 原生双端（`native-desktop/`）已通过 L1 契约门禁（16/16）与 L2 实盘接线验证（2/2），旧版 Tauri 壳（`desktop/`）与作者台 Web 前端（`studio/author_desk/author_ui/`，`C3b`）已正式退役。下表中引用的 `desktop/ui/*` 路径仅作重构前基线溯源记录保留；运行台网页资产（`runtime/client_desk/`）保留专供 `B6` Linux 无头 Web 看板使用。

> **目的**：在编写任何一行新 Rust `gpui` 原生界面代码之前，把现版 CartridgeFlow **Rust 宿主 IPC 契约 + 前端全部功能模块 + 弹窗 + 快捷键 + 状态持久化 + 现有测试资产** 100% 盘点锁定为「某处代码 => 对应前端功能 => 新版 GPUI 落位」。重构完成后，逐项对照本标准验收，**严禁丢失、暗藏或破坏任何原有功能**。

---

> **窗口风格铁律（Windows / Linux 双原生）**：客户运行台与作者设计台均**严禁绘制任何 macOS 左上角红黄绿三点**；作者设计台正式锁定为 **方案 B（纵向地铁蓝图 + 左下共享插槽旋钮 + 右侧 70% 全景单点试跑大舞台 + 底部实时运行日志 + 顶栏 `Ctrl+K` 检索 + 默认关闭 `AI 代理` 开关）**。

---

## 一、底层零重写铁律（为什么新版不会丢后端逻辑）

现版 Tauri 桌面外壳 [desktop/src/lib.rs](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/src/lib.rs) 仅 **202 行**，本质只是一个薄转发壳：
* 所有业务调用走统一异步方法 `Desk::handle_request(window_label, raw_json)`（`ClientDesk` / `AuthorDesk` 均直接由根 crate `cartridgeflow-relay` 导出）；
* 所有实时推送走两条 Tokio 广播通道：`subscribe_events()`（`DesktopPushEvent`）与 `subscribe_agent_events()`（`AgentUiEvent`）。

因此，新版纯 Rust `native-desktop/` **直接进程内复用 `cartridgeflow-relay` 的 `ClientDesk` 与 `AuthorDesk`**（零 WebView、零重复业务逻辑、与现有 `desktop/` Tauri 版并行互不干扰）。

### 实时事件流全量映射（必须 100% 订阅）

| 通道 | Rust 源码位置 | 事件 `kind` 枚举 | 前端消费行为（新版必须保持） |
| :--- | :--- | :--- | :--- |
| `relay:event` | [runtime/desktop_host/code/impl.rs:229](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/runtime/desktop_host/code/impl.rs#L229-L235) | `instance_updated` / `instance_running` / `instance_step` / `step` / `settled` / `recovery_error` | 实时刷新顶部 7 步细轨步进器、耗时读数、按钮运行态、自动拉取新轮次产出与日志 |
| `relay:agent_event` | [studio/author_desk/agent_host/code/impl.rs:302](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/studio/author_desk/agent_host/code/impl.rs#L302-L360) | `session_state_changed` / `message_delta` / `tool_call_update` / `permission_requested` / `turn_completed` / `session_disconnected` / `bridge_updated` / `session_meta_updated` | 流式渲染 Agent 思考/回复、工具调用卡片、权限审批按钮、断线重连提示、外部 MCP 改草稿后自动高亮节点与刷新试跑 |

---

## 二、客户运行台（Client Runtime Desk）全量代码 => 功能映射表

> **后端总计**：`DesktopHost` 25 个 `op`（[runtime/desktop_host/code/impl.rs:96-226](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/runtime/desktop_host/code/impl.rs#L96-L226)） + `ClientDesk` 9 个扩展 `op`（[runtime/client_desk/ports/entry.rs:69-187](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/runtime/client_desk/ports/entry.rs#L69-L187)） = **34 个后端指令**（现版 [runtime.js](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js) 活跃调用 29 个 + 单次运行 `start/read/cancel/inspect/steward_history` 5 个）。

### 2.1 页面 1：工作台首页（Dashboard）

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [runtime.html:30-152](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L30-L152) / [runtime.js:1531](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1531) / [runtime_instances_impl.js:965-1244](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime_instances_impl.js#L965-L1244) | `catalog`, `instance_list`, `fleet_overview`, `runtime_supply_chain` | 产线房间墙（全部/运行中/暂停筛选 + 状态卡片 + 快捷启停/进房）、最近成品墙、可用卡带模板墙、跨房余粮供应链概览、一键新建房间 | 首页完整保留三区块 + 暖纸精密卡片风格 |
| [runtime.html:32-75](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L32-L75) / [runtime.js:1597](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1597) | `fleet_ask`, `steward_confirm_proposal` | 左侧全局总控 AI（快捷指令芯片、高风险提案卡片确认/拒绝、确认策略切换、可拖拽宽窄、可全屏/收起） | **默认收起（0px 占位）**，顶栏左上角 `总控 AI` 开关按钮一键呼出（含未读异常红点） |
| [runtime.html:523-594](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L523-L594) / [runtime.js:2051-2100](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2051-L2100), `:2520` | `instance_create` | 新建产线房间弹窗（选卡带、套预设、选触发方式 `manual`/`interval`/`daily_at`、漏跑提醒阈值、限时自动停机、定量自动停机、收官唤醒下游房间、动态初始参数表单） | 独立模态窗口，全部字段 1:1 保留 |

### 2.2 页面 2：专属实例房间（Instance Room — 核心巡航页）

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [runtime.html:208-265](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L208-L265) / [runtime.js:1636-1706](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1636-L1706), `:2397`, `:1953`, `:2035` | `instance_detail`, `instance_toggle`, `instance_wake`, `instance_run_reflection` | 返回首页、实例切换下拉、值班态标签、4 分页 Tab（产出/素材仓/设置/日志 + 无头扩展 Tab）、暂停/恢复、立即手跑一轮、遥测仪表条（节拍/下次时间/限时倒计时/定量剩余/轮次/成功率/均耗/看门狗/共享余粮）、手动触发复盘、刷新 | **去重降噪版 3 轨顶部**（消灭 3× 重复执行提示与 2× 重复标题，100% 保留全部机械指标并等宽分簇排布） |
| [runtime.html:268-285](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L268-L285) / [runtime.js:2403-2410](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2403-L2410) | `instance_resolve_missed` + `relay:event` | 漏跑/需关注提醒条（`补跑一轮` / `跳过`）、执行中实时 7 步进度条与当前步骤耗时 | 漏跑条按需轻提醒；7 步进度升级为 **34px 精密水平步进细轨** |
| [runtime.html:157-203](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L157-L203) / [runtime.js:1903](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1903), `:1996-2025` | `steward_ask`, `steward_ack_briefing`, `steward_confirm_proposal`, `steward_history` | 本实例专属 AI 管家（周期复盘简报横幅 + 确认已读、高风险提案卡片同意/拒绝、聊天记录流、快捷芯片） | **默认收起（0px 占位）**，顶栏左上角 `管家` 开关按钮一键滑出（有新复盘/提案亮红点） |
| [runtime.html:289-305](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L289-L305) / [runtime.js:1708-1765](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1708-L1765), `:510-530` / [runtime_instances_impl.js:583-960](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime_instances_impl.js#L583-L960) | `runtime_resolve_media`, `runtime_reveal_media` | **分页 1 产出主舞台**：左侧轮次列表（全部/成功/异常筛选 + 搜索框）、右侧本轮成品大舞台（高清视频播放 / 封面与分镜图集 + 点击开灯箱 / 音频播放 / SRT 字幕预览 / Markdown 正文渲染 + 复制与目录按钮 / 关键指标 / 折叠步骤轨迹与入参快照 / 打开所在目录） | 左侧列表默认加宽至 **272px + 可拖拽分栏线 + 2 行自然折行零截断**；右侧实证主舞台 100% 保留全部媒体/文稿/打开目录能力 |
| [runtime.html:308-314](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L308-L314) / [runtime.js:939-1180](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L939-L1180) | `runtime_vault_list`, `runtime_vault_read`, `runtime_vault_curate`, `runtime_input_preview` | **分页 2 素材仓**：多仓切换胶囊、刷新库存、数据库条目列表、置顶（`pinned`）/忽略（`ignored`）/恢复策展标记、只读文档/JSON/媒体文件预览 | 素材仓分页 100% 完整保留 |
| [runtime.html:317-423](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L317-L423) / [runtime.js:2419-2495](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2419-L2495) | `instance_update_inputs`, `instance_update_trigger`, `instance_update_watchdog`, `instance_delete` | **分页 3 设置**：场景预设一键填充 + 下轮热更新参数（带 `待生效` 红点与参数旁原料快览）、排程与跨房联动（manual/interval/daily_at、限时小时、定量轮数、唤醒下游房间、鲜活新料阈值）、看门狗哨兵配置（空产出连续轮数、每 N 轮复盘、立即复盘）、危险区删除实例房间 | 设置分页 4 组表单 100% 原样保留 |
| [runtime.html:426-444](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L426-L444) / [runtime_instances_impl.js:477-580](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime_instances_impl.js#L477-L580) | `instance_detail` | **分页 4 日志**：全部/异常/轮次筛选、展开全部历史日志、折叠面板「策略分工与权限边界」 | 日志分页 + 策略权限边界折叠区 100% 保留 |

### 2.3 运行台 8 个全局弹窗与辅助页（绝不可丢！）

| 弹窗 / 页面 | 现版代码位置 | 对应后端 `op` | 功能清单 |
| :--- | :--- | :--- | :--- |
| 1. 新建产线房间 | [runtime.html:523-594](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L523-L594) | `instance_create` | 见 2.1 |
| 2. AI 结构化 JSON 索引 | [runtime.html:597-612](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L597-L612) / [runtime.js:2291](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2291) | 无头 `/api/index` | 复制 JSON / 刷新 / 原始链接（无头模式可见） |
| 3. 外观与通知设置 | [runtime.html:615-651](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L615-L651) / [runtime.js:2596-2636](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2596-L2636) | 本地偏好持久化 | 暖纸编辑风(`warm`) / 纯白极简(`pure`) / 深邃夜间(`dark`) 切换（默认 `warm`）+ 无头 SMTP 测试邮件 |
| 4. 管家 AI 引擎配置 | [runtime.html:654-754](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L654-L754) / [runtime.js:1241-1365](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1241-L1365) | `steward_engine_get`, `steward_engine_save`, `steward_engine_test` | 模型直连（服务商预设/协议/Base URL/模型/API Key/搜索 Key）与外部 Agent 沙箱驱动切换、确认策略、超时、测试连接 |
| 5. 松管工作台 | [runtime.html:757-774](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L757-L774) | 无头外挂仓入口 | 刷新 / 系统浏览器打开外部松管工作台 |
| 6. 参数旁原料快览 | [runtime.html:777-789](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L777-L789) | `runtime_input_preview`, `runtime_vault_read` | 设置参数表单旁一键只读预览原料文件 |
| 7. 产物图片灯箱 | [runtime.html:792-806](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L792-L806) | `runtime_reveal_media` | 点击分镜/封面大图全屏预览 + 打开目录 + 下载 + `Esc` 关闭 |
| 8. 环境与 API 密钥体检 | [runtime.html:809-841](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L809-L841) / [runtime.js:1421-1505](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L1421-L1505) | `runtime_env_health`, `runtime_env_save_keys` | 零命令行检测与写入核心模型 API Key、清空 Key、检测本机 Python/Edge/FFmpeg 等组件状态并一键复检 |
| 辅助：全站产物库 / 扩展面板 | [runtime.html:454-520](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.html#L454-L520) / [runtime.js:2103-2285](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/runtime.js#L2103-L2285) | `runtime_resolve_media` 等 | 按卡带筛选全部历史交付产物 + 无头数据分类树 |

---

## 三、作者设计台（Author Desk）全量代码 => 功能映射表

> **后端总计**：`AuthorDesk` **58 个显式 `op`**（[studio/author_desk/ports/entry.rs:176-1358](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/studio/author_desk/ports/entry.rs#L176-L1358)） + `DesktopHost` 兜底（如 `instance_list` / `instance_create` / `instance_wake` / `instance_toggle`）。

### 3.1 顶部壳层、卡带/预设切换与全局拾取

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [author.html:115-163](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.html#L115-L163) / [author.js:2004-2320](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.js#L2004-L2320), `:3274-3365`, `:4452-4490`, `:4650-4670` | `catalog`, `inspect`, `author_xray`, `author_sync_draft`, `author_validate_draft`, `author_preset_upsert`, `author_preset_delete`, `author_card_scaffold`, `author_card_delete`, `author_deploy_to_runtime`, `author_export_package` | 顶栏「卡带 › 预设」嵌套下拉菜单（切换卡带、新建卡带脚手架、删除卡带、新建/切换/复制/删除预设）、未保存脏状态 `保存*`、`插槽总表 (N)` 入口、草稿实时校验、`🚀 部署 / 分享` 弹窗（一键推运行台或导出便携包）、分支版本查看、设置按钮 | 顶栏完整保留，新增 `插槽总表 (N)` 按钮与左侧默认收起的 `AI 代理` 开关按钮 |
| [author.html:23-29](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.html#L23-L29), `:148-150` / [author_steward_hub_impl.js:1663-1730](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_steward_hub_impl.js#L1663-L1730) | 前端全局拾取器 + `agent_prompt_send` | `🎯 拾取发给 AI` 靶心拾取模式（鼠标高亮任意节点/插槽/停顿口/试跑快照，点击后结构化送入 AI 输入框，`Esc` 退出） | 100% 原样保留；点击拾取时若左侧 AI 栏收起则自动滑出承接上下文 |

### 3.2 中央地图式固定画布 & 有界插槽交互（核心视觉重构区）

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [author.html:166-186](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.html#L166-L186) / [author_canvas_impl.js:12-719](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_canvas_impl.js#L12-L719) | `inspect`, `author_xray`, `author_sync_draft` | 顶部步骤快速定位条、图例、房间卡片（步骤号/标题/自由度徽章/摘要/绑定插槽芯片/上次试跑耗时/快捷试跑）、连线 `⚡ 直通` / `🟠 运行停顿口` 切换、外挂仓文档卡片 | **升级为方案 B「左侧纵向地铁图 + 左下共享插槽旋钮」**：一条纵向轨道展示全部房间、状态灯、耗时、外挂仓与停顿口，右侧联动弧线直标共享插槽（`01 ↔ 03`），零横向拖拉、100% 释放右侧 70% 视野给试跑与批注大舞台 |
| [author_inspector_impl.js:163-1425](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_inspector_impl.js#L163-L1425) / [author.js:2420-2472](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.js#L2420-L2472) | `author_slot_upsert`, `author_preset_upsert`, `author_read_code_file` | 节点就地参数/插槽浮窗（`+N ▾` 展开编辑全部关键词与枚举项）、微流程解剖 5 视图（`sieve`/`diff`/`lanes`/`layers`/`transform`）、跨节点同源插槽联动高亮、节点源码入口弹窗（安全只读查看房间 `.py` 源码） | 落地 **三层机械插槽规范**（卡片胶囊微凹槽 + 悬停跨房联动弧 + 右栏 `插槽配置` 完整 Tag 词条编辑器）；保留微流程解剖与源码只读弹窗 |

### 3.3 右侧栏：单点试跑与多模态看图批注台（从原底部迁移至此）

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [author.html:188-204](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.html#L188-L204) / [author_test_dock_impl.js:48-3050](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_test_dock_impl.js#L48-L3050) / [author.js:2548-2807](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.js#L2548-L2807), `:3467-3510` | `author_step_trial`, `author_trial_list`, `author_trial_read`, `author_trial_annotate`, `author_trial_promote`, `author_relay_read`, `author_relay_scan_downloads`, `author_relay_submit_item`, `author_resolve_local_media`, `author_open_local_file` | **右栏双标签 `单点试跑` / `插槽配置 (N)`**：<br>• `▶ 按新预设重跑`（运行本步） / `跑到终点`（下游连跑） / `⇄ 对比预设` / 历史试跑下拉 / `展开详情` 宽屏工作台弹窗<br>• **视觉暗框舞台**：输出文件切换、`单图批注`（鼠标拖拽框选批注 + 回车提交）、`并排对比`、`叠图对比`、`全屏看图`、`确认转正锁定`<br>• **多模态兼容**：视频播放器舞台（`renderVideoStage`）、音频时间轴舞台（`renderAudioTimelineStage`）、人工接力收件箱（`renderHumanRelayStage`，扫描下载目录与提交素材）、统一数据追踪与溯源面板（`renderUnifiedDataTrace`）<br>• 契约探针试跑与报错原文展板 | **完整迁入右侧可拖拽栏（默认 `395px`，可宽屏弹窗展开）**，采用 `#1C1D26` 深石墨画廊暗框托起纯白实拍图，上述全部按钮与多模态渲染器 100% 保留 |

### 3.4 底部全宽：实时运行日志终端（新建专职区）

| 现版代码位置 | 数据来源 | 前端功能明细 | 新版 GPUI 落位 |
| :--- | :--- | :--- | :--- |
| 原分散在试跑区与后台事件 / `relay:event` + `author_step_trial` 步进 trace | 实时事件流 + 试跑步骤记录 | 底部全宽 `150px`（可拖拽高度 / 一键折叠为 `32px` 细条）等宽实时运行日志终端：`全部 / INFO / WARN / ERR` 级别过滤、`仅看当前房间` 开关、时间戳 + 房间号 `[01]` + 耗时、一键清空与复制 | 新增高可读工程终端，彻底解放地图与右栏空间 |

### 3.5 左侧栏（默认收起）：AI 原生代理协同中枢（Agent & CLI）

| 现版代码位置 | 对应后端 `op` | 前端功能明细 | 新版 GPUI 落位（防遗漏） |
| :--- | :--- | :--- | :--- |
| [author.html:33-112](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.html#L33-L112) / [author.js:426-1960](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author.js#L426-L1960), `:4550-4600`, `:4788-5020` / [author_steward_hub_impl.js:1-2101](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_steward_hub_impl.js#L1-L2101) | `agent_drivers_list`, `agent_driver_save_custom`, `agent_driver_delete_custom`, `agent_session_list/read/start/resume/fork/restore_branch/switch_driver/set_permission/stop/delete/set_config/attach_native`, `agent_prompt_send/cancel`, `agent_permission_reply`, `agent_checkpoint_list/save/restore`, `agent_commands_list`, `agent_slash_exec`, `agent_terminal_launch`, `author_agent_status` | **默认收起（`Ctrl+B` 或左上角图标一键展开/全屏）**；展开后 100% 保留：Agent / CLI 双视图、宿主连接状态灯、多会话分支树与时间点检查点还原、流式思考与工具调用时间线、权限审批卡片、本地媒体缩略图与灯箱、驱动/模型实时下拉切换、附件与拾取槽、`/` 原生斜杠命令面板、权限档位（开发档/安全档）、订阅额度 `/usage`、一键弹出原生 CLI 终端 | 默认 `0px` 占位不打扰外部 AI 工作流；展开后所有 25 个 `agent_*` 能力一个不缺 |

### 3.6 设计台全部弹窗资产（[author_modals_impl.js](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/desktop/ui/author_modals_impl.js) — 11 个弹窗 100% 清单）

| 弹窗函数与行号 | 对应后端 `op` | 功能清单（全部保留） |
| :--- | :--- | :--- |
| `renderValidationResult` (`:35`) / `renderExportModal` (`:977`) / `renderExportResult` (`:54`) | `author_validate_draft`, `author_deploy_to_runtime`, `author_export_package` | 草稿强校验报告、一键部署到运行台、导出便携分享包 |
| `renderRuntimeMirrorModal` (`:114`) | `instance_list`, `instance_create`, `instance_wake`, `instance_toggle` | 设计台内直连查看/新建/唤醒/暂停运行台实例镜像 |
| `renderNewCardModal` (`:1125`) | `author_card_scaffold` | 新建卡带项目脚手架（标题/目标/ID） |
| `renderDatastoreExplorerModal` (`:1248`) | `author_datastore_query`, `author_datastore_mutate`, `author_datastore_fetch_now` | SQLite 数据仓检索、编辑/标记状态、立即抓新料 |
| `renderMediaVaultModal` (`:1857`) | `author_media_vault_list`, `author_media_vault_save`, `author_media_vault_mutate`, `author_relay_scan_downloads` | 共享媒体资产仓浏览、扫描导入、锁定/删除资产 |
| `renderDocsVaultModal` (`:2284`) | `author_docs_vault_read` | 原生文档/规则资产仓（Markdown / JSON 富文本自动预览） |
| `renderVaultWorkbenchModal` (`:2416`) | `author_vault_open` | 打开外挂松管工作台 |
| `renderNodeCodeEntryModal` (`:2460`) | `author_read_code_file` | 只读查看当前节点对应的 Python/代码实现文件 |
| `renderSettingsModal` (`:668`) | `agent_drivers_list`, `agent_driver_save_custom`, `agent_driver_delete_custom` | 外观主题（暖纸/纯白/深色）、代理驱动与自定义 SDK 管理、外部 MCP 挂载、自动重跑开关 |
| `renderBranchesModal` (`:579`) / `renderAgentHub` (`:73`) / `renderChatExpandModal` (`:2791`) | `agent_checkpoint_*`, `author_agent_status` | 草稿提交分支与快照回滚、Agent 中枢状态、宽屏对话展开 |

---

## 四、仓库现有测试资产 & 重构后强制验收测试路径标准

### 4.1 仓库现有自动化测试与体检基线（任何改动前后必须 100% 通过）

| 现有测试文件 | 覆盖范围 | 强制执行命令 |
| :--- | :--- | :--- |
| [tests/observable_core_tests.rs](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/tests/observable_core_tests.rs)（**50 项**核心测试） | 全部 34 个运行台 `op` + 58 个设计台 `op`、滚动保险库、调度与漏跑恢复、TTL/定量/跨房唤醒、看门狗与复盘、ACP 代理流式/权限/分叉/时间旅行、数据仓/媒体仓/文档仓、回环媒体安全边界、ux_lint | `cargo test --test observable_core_tests` |
| [tools/health_check.py](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/tools/health_check.py) | 43 个业务房间三格完整、FBP 跨房门禁、端口真实性、文档防过期基线 | `python tools/health_check.py` |
| [deploy/windows/build_windows_desks.ps1](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/deploy/windows/build_windows_desks.ps1) | 校验旧版 Tauri 壳不被破坏（并行安全期） | `cargo check --manifest-path desktop/Cargo.toml --features runtime --bin relay-runtime` |

### 4.2 新建纯 Rust `gpui` 原生客户端专属验收测试套件（施工时同步落盘）

在独立目录 `native-desktop/` 下建立以下 **3 层自动化 + 实机验收标准**：

1. **L1 · Rust 编译与状态机单元测试（`native-desktop/tests/ui_parity_contract_tests.rs`）**
   * **全 `op` 覆盖断言**：静态映射表逐一验证运行台 **34/34** `op`、设计台 **58/58** `op`、以及全部 **6 + 8** 种推送事件均在 `native-desktop/` 中有显式调用或处理器（零孤立遗漏）。
   * **地图布局确定性测试**：验证 `1` 步、`4` 步、`7` 步、`12` 步卡带的 2 行/多行左→右地图坐标计算无节点重叠、无横向溢出、正交连线端点严格命中 `i -> i+1`、`松管外挂仓` 紧贴父节点下方。
   * **插槽解析与跨房联动测试**：验证逗号关键词切分胶囊、前 3 词 + `+N` 截断计算、跨节点共享 `slot_key` 索引映射（如 `focus_keywords` 精确命中 `[01, 03]`）。
   * **默认折叠与偏好持久化测试**：验证 `AI 代理 / 管家` 默认折叠（`0px`）、快捷键 `Ctrl+B` / `Esc` / 拖拽分栏宽度与主题（`warm`/`pure`/`dark`）落盘读写。

2. **L2 · 双端真机实测路径清单（逐条勾选，缺一不放行）**

   * **客户运行台（`cf-runtime-native`）12 条黄金路径**：
     * `RT-01` 启动加载现有 [target/live-runtime/runtime.json](file:///C:/Users/Holo/WorkSpace/Code/CF-Relay-Opt/target/live-runtime/runtime.json)，首页正确渲染全部 4 个真实实例（含刚跑完 35 轮的 `inst-ui-light-60m-1m`）且内存 RSS **< 65 MB**（对比旧 WebView2 降幅 ≥ 70%）。
     * `RT-02` 进房后左侧 `管家` 默认收起（0px 占位）；点击顶栏 `管家` 按钮平滑展开，发送消息、看到复盘简报与提案卡片确认/拒绝，再点收起。
     * `RT-03` 顶部 3 轨仪表完整展示节拍/倒计时/定量/轮次/成功率/均耗/看门狗/7 步细轨，无重复执行黄条、无重复截断标题。
     * `RT-04` 左侧轮次列表默认宽 `272px`，**2 行自然折行完整读出中文长标题（零 `...` 截断）**，支持拖拽调宽、全部/成功/异常筛选、关键词搜索。
     * `RT-05` 主舞台点击实拍图与档案卡打开大图灯箱（`Esc` 关闭），点击 `打开目录` 正常唤起系统资源管理器，Markdown 施工单支持一键复制。
     * `RT-06` 点击 `立即手跑` 实时观察 7 步细轨逐节点点亮与耗时递增，跑完自动刷新列表并落盘新轮次。
     * `RT-07` `暂停 / 恢复`、漏跑 `补跑一轮 / 跳过`、`立即复盘` 全链路无报错。
     * `RT-08` `素材仓` 分页正常列出 `arsenal.db` / 规则仓并支持只读预览与策展置顶/忽略。
     * `RT-09` `设置` 分页热更新下轮参数（出现 `待生效` 标记）、修改定时/限时/定量/下游唤醒、修改看门狗均持久化到 `instance.json`。
     * `RT-10` `日志` 分页过滤全部/异常/轮次，折叠展开「策略分工与权限边界」。
     * `RT-11` 全局弹窗验真：`新建产线房间`、`环境与 API 密钥体检`、`管家 AI 引擎配置（含测试连接）`、`外观主题切换（暖纸/纯白/夜间）`。
     * `RT-12` 关闭窗口触发 `desk.shutdown()` 干净退出，无残留子进程、无未提交脏文件。

   * **作者设计台（`cf-author-native`）12 条黄金路径**：
     * `AU-01` 启动加载现版 `author.json`，顶部正确显示 `卡带 › 预设` 嵌套面包屑、`插槽总表 (6)`、`保存*`、`拾取发给 AI`、`部署 / 分享`，内存 RSS **< 70 MB**。
     * `AU-02` 左侧 `AI 代理` 默认收起；按 `Ctrl+B` 或点左上角图标展开，Agent/CLI 切换、驱动与模型选择、斜杠面板、检查点历史与原生 CLI 弹窗全部可用。
     * `AU-03` 左侧纵向地铁图一屏完整呈现 `viral-kernel-forge` 全部 7 个房间、耗时、外挂仓徽章、停顿口与 `01 ↔ 03` 共享插槽联动弧线，零横向滚动；双台均无 macOS 左上角三点。
     * `AU-04` 点击房间卡片内 `偏好词` `+3 ▾` 弹出就地 6 词浮窗，悬停时 `01` 与 `03` 同源插槽同步高亮并出现联动提示；增删词后 `保存*` 亮起并成功写回 `presets.json`。
     * `AU-05` 切换右栏 `插槽配置` 标签，枚举下拉与 Tag 词条编辑器完整可用；点顶栏 `插槽总表 (6)` 可一屏跨房查看/修改全部公开插槽。
     * `AU-06` 点击卡片或右栏 `▶ 按新预设重跑` / `跑到终点`，右侧栏实时展示暗框实拍图预览，支持 `单图批注`（框选批注提交）、`并排对比`、`叠图对比`、`全屏看图`、`确认转正锁定` 及历史试跑下拉切换。
     * `AU-07` 底部全宽 `运行日志` 实时滚动输出等宽日志行，支持 `全部/INFO/WARN/ERR` 筛选、`仅看当前房间` 开关、清空、复制、拖拽高度与折叠。
     * `AU-08` 点击地图下挂虚线 `松管外挂仓`，正常打开对应 `文档仓` / `数据仓` / `媒体仓` 弹窗浏览与编辑；点击节点源码入口只读查看 `.py` 文件。
     * `AU-09` 点击连线/节点停顿口切换 `⚡ 直通` ↔ `🟠 运行停顿口`，正确同步草稿与预设。
     * `AU-10` 点击 `🎯 拾取发给 AI` 进入靶心模式，点击节点/插槽后自动展开 AI 栏并填入结构化上下文；按 `Esc` 干净退出拾取。
     * `AU-11` 切换预设、新建/复制/删除预设、新建卡带脚手架、`校验草稿`、`部署到运行台`、`导出便携包` 全部打通。
     * `AU-12` 在 `Linux` 目标环境（后续交叉/容器编译）通过 `cargo check --target x86_64-unknown-linux-gnu` / 真机启动验证双端原生兼容。

3. **L3 · 性能与视觉红线硬指标**
   * 冷启动至首帧渲染 **< 400ms**；
   * 驻留内存（Working Set / RSS）：运行台 **< 65MB**、设计台 **< 75MB**；
   * 100% 遵循 [CartridgeFlow_Light_Mechanical_Design_Bible.md](file:///C:/Users/Holo/.gemini/antigravity-cli/brain/e8bbb416-f210-4265-a6d2-d24a841dfc7a/CartridgeFlow_Light_Mechanical_Design_Bible.md) 暖纸色阶（`#F9F9F7` / `#F5F5F3` / `#FFFFFF` / `#E7E7EC` / `#5752CE` / `#2F7758`），默认浅色、零中文乱码与截断。
