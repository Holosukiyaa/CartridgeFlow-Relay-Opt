# CartridgeFlow-Relay · 全景房间地图（MAP）

> 自动生成（`python -B tools/health_check.py --write-map`），供 AI 第一跳快速定位。请勿手工编辑。
> 离线交互全景图：`python -B tools/build_viewer_data.py` 后双击打开 `index.html`；AI 协作规程见 `AGENTS.md`。

- **总规模**：`37` 间房 ｜ `52607` 行（`code/` `31632` 行 + `ports/` `20975` 行，门面占比 `γ = 39.9%`）
- **单文件健康度**：最大单文件 `994` 行（`studio/author_desk/author_agent/ports/mcp_server.rs`）｜ 超过 `1000` 行文件数：`0`

## `platform/` — 接口与底座（B 族）（7 间房）

| ID | 房间 | 路径 | 行数 (code/ports) | 依赖 | 一句话职责 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| `B1` | 命令行入口 | `platform/cli_entry` | 1116 (345/771) | B2, B5, B6, C0, C3a, C3c, R0, R2e, R4 | 解析 validate、package inspect/prepare、serve、serve-runtime、ctl、author-mcp、demo-traces 子命令并分发到创作台、运行台、无头守护服务与 MCP 服务，内置离线报价 MCP 演示工具。 |
| `B6` | 无头运行服务与通知 | `platform/headless_daemon` | 3442 (2025/1417) | B4, B5, R5 | 面向 Linux/无界面服务器的常驻运行服务壳：零新增依赖托管现有 R5 运行台网页、SSE 事件流、成片视频流、SQLite 新闻库接口、QQ 邮箱 SMTPS 通知及纯命令行 ctl 客户端。 |
| `B2` | MCP服务端 | `platform/mcp_server` | 413 (162/251) | C1, R1, R2, R2a, R3a | 通过 stdio 暴露固定 3~5 个 MCP 2025-11-25 工具（默认严格只读，显式传 --bindings 才开放 relay_run），自带透明 stdin EOF 观测与 5.5 秒善后截止。 |
| `B0` | 接口与底座 | `platform` | 12 (5/7) | B1, B2, B3, B4, B5, B6 | 对外协议入口（命令行 B1、MCP 服务端 B2、无头运行服务 B6）与三大公共技术底座（严格 JSON B3、安全文件系统 B4、运行事件轨迹 B5）的总汇模块。 |
| `B4` | 安全路径与系统原语 | `platform/safe_fs` | 385 (373/12) | - | 全工程统一的文件系统安全闸门：拦截路径穿越、软链接与 Windows 全量保留设备名（含 CONIN$/CONOUT$/上标数字），提供无覆盖原子发布与刷盘原语。 |
| `B3` | 严格JSON与摘要 | `platform/strict_json` | 290 (280/10) | - | 全工程唯一的严格 JSON 解析器与规范 SHA-256 摘要器：拒 UTF-8 BOM、拒重复键、限嵌套深度、限 ±(2^53-1) 安全整数、排序键规范序列化。 |
| `B5` | 运行事件与轨迹 | `platform/telemetry` | 229 (223/6) | - | 提供强类型实时 RunEvent 广播频道（供阶段二桌面订阅告别 1ms 忙轮询）和标准 trace.json 录制器，直接点亮离线全景浏览器。 |

## `studio/` — 卡带与创作台（C 族）（10 间房）

| ID | 房间 | 路径 | 行数 (code/ports) | 依赖 | 一句话职责 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| `C3e` | 代理驱动与会话宿主 | `studio/author_desk/agent_host` | 7163 (4038/3125) | B4, B5, C3c, C3d | AI 原生设计台的可插拔代理引擎与会话宿主：定义开放驱动契约（relay.agent-driver/1），内置默认兜底引擎与 agy(ACP)/claude/codex/gemini/自定义驱动探测，提供零污染会话级 author-mcp 挂载、一跳 JSON 认知索引与防跑偏特调、会话账本（断线续接/分支分叉/跨引擎交接单）、实时流式事件广播以及外弹特调 CLI 终端启动。 |
| `C3c` | 设计台透视与代理控制 | `studio/author_desk/author_agent` | 3250 (1909/1341) | B4, C1, C3a, C3d | 承接卡带三档自由度契约（slots.json: locked/slot/vibe）、源码节点透视（Recipe X-Ray）、有界插槽强校验写入，以及面向外部 AI Agent 的低学习成本 10 工具 stdio MCP 服务（含真实节点试跑、预览图直出、框选批注读取与一键转正锁定）与实时 GUI 桥接。 |
| `C3a` | 卡带编排与导出 | `studio/author_desk/author_studio` | 1731 (690/1041) | B4, B5, C1, C2a | 承接作者开发台的可视化草稿编辑、公开/固定参数边界整理，调用 C1 做实时规则校验，并一键导出带 C2a 闭环复验的便携目录卡带包（relay.package/1）。 |
| `C3d` | 节点试跑实验室 | `studio/author_desk/author_trial` | 2695 (2411/284) | B4, R1, R2a, R2b | 面向作者与 AI 的免 prepare 真实单步/级联/参数扫频试跑引擎：复用 R1 同款干净子进程环境、返回未脱敏报错与 stderr 尾行、抓取并持久化预览图与 Base64 载荷、支持上游锁定/最近版本继承、人工框选批注回流与一键转正锁定，与 R3a 正式运行保险库 100% 物理隔离。 |
| `C3` | 作者开发台 | `studio/author_desk` | 4507 (3047/1460) | C3a, C3c, C3d, C3e, R4 | 纯 Rust 作者开发台总控房间：以 Author 角色守住窗口与权限门禁（AuthorDesk），供顶层 GPUI 原生设计台（native-desktop / cf-author-native）进程内直连，后端统筹 C3a、C3c、C3d、C3e 四路子房与 R4 运行宿主。 |
| `C1` | 卡带规则校验 | `studio/card_rules` | 497 (375/122) | B3, B4, B5 | 只读检查 relay.card/1 卡带的结构、引用、无环依赖与隐私红线，并排出唯一的拓扑执行顺序。 |
| `C2a` | 整包检查 | `studio/package_hub/pkg_inspect` | 446 (365/81) | B3, B4, B5, C1 | 把便携目录一次性读入内存有界快照，拒绝软链接、重名冲突与越界文件，校验清单/卡带/桌面表单并算出整包 SHA-256 指纹。 |
| `C2b` | 本机准备 | `studio/package_hub/pkg_prepare` | 481 (391/90) | B3, B4, B5, C2a, R1 | 比对用户认可的整包指纹，核验本机授权清单（含随包程序显式批准），在临时区写盘并调用 R1 自检，最后无覆盖原子发布可运行目录。 |
| `C2` | 目录卡带管理 | `studio/package_hub` | 76 (18/58) | B5, C2a, C2b | 把“只读整包体检（C2a）”和“按本机授权落地（C2b）”拆成前后两步，管住便携目录卡带的完整生命周期。 |
| `C0` | 卡带与创作台 | `studio` | 71 (7/64) | B5, C1, C2 | 统一受理卡带静态校验、目录卡带整包检查与本机准备三个创作侧动作，把请求分发给对应子房间。 |

## `runtime/` — 运行台与实例总控（R 族）（20 间房）

| ID | 房间 | 路径 | 行数 (code/ports) | 依赖 | 一句话职责 |
| :--- | :--- | :--- | :---: | :--- | :--- |
| `R1` | 本机授权与绑定 | `runtime/bindings` | 225 (159/66) | B3, B4, B5 | 解析并校验 relay.bindings/1：白名单放行 1~16 个角色与工具、限制超时范围、构造干净子进程环境并强制产物源目录隔离。 |
| `R5b` | 长期实例守护台 | `runtime/client_desk/instances_ui` | 1330 (1298/32) | - | 承载客户运行台「长期实例」守护界面的全部视图渲染：实例列表、R4a 三层策略摘要、R4b 独立记忆与滚动存证路径、参数热更新表单及 R4d 默认实例管家交互面板。 |
| `R5` | 客户运行台 | `runtime/client_desk` | 7310 (4049/3261) | R4, R5a, R5b | 客户运行台总装房间：以严格受限的 Runtime 角色封装 R4（运行期严禁 inspect），为顶层 GPUI 原生运行台（native-desktop / cf-runtime-native）提供进程内 ClientDesk 接口，并将 R5a/R5b 网页资产通过 embedded_web_asset 专供 B6 无头 Web 面板托管，零业务硬编码。 |
| `R5a` | 单次运行舞台 | `runtime/client_desk/single_run_ui` | 605 (573/32) | - | 承载客户运行台「单次运行」三栏桌面工作台：卡带货架、本地存证历史、通用开放选项表单（零业务硬编码）、步骤进度条、结果产物卡片与右侧实时参数快照预览及执行动态。 |
| `R4b` | 实例与独立记忆 | `runtime/desktop_host/instance_store` | 1508 (1304/204) | B4, B5 | 管理每个长期实例的专属目录、原子落盘状态（instance.json）、严格隔离的独立跨轮次记忆本（memory.json）、下一轮生效参数热更新与实例运行日志。 |
| `R4a` | 轻量策略层 | `runtime/desktop_host/policy` | 191 (143/48) | B5 | 取代旧 AGF 的三层策略裁判：明确划分平台默认配置（允许范围内覆盖）、使用者本机资源授权（绝不可越权）与作者业务要求（开放字段边界）。 |
| `R4` | 运行实例与管家 | `runtime/desktop_host` | 5382 (1288/4094) | B3, B4, B5, C1, R1, R2, R3a, R4a, R4b, R4c, R4d, R4e | 桌面双端的统一运行宿主与长期实例总控：统筹轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、默认实例管家(R4d)，并驱动单轮执行引擎(R2)与实时事件广播。 |
| `R4c` | 触发与恢复调度 | `runtime/desktop_host/scheduler` | 196 (138/58) | B5, R4a, R4b | 负责重开 CF 后的实例自动恢复评估与漏跑策略裁决：暂停保持暂停、unknown 绝不盲目重放、单次漏跑自动补做并提醒、连续多次漏跑待用户确认。 |
| `R4e` | 单次运行会话 | `runtime/desktop_host/single_run_session` | 457 (82/375) | B4, B5, C1, R2, R3a | 从 R4 拆出的独立状态机子房：专管桌面端单次运行的槽位表、准入串行锁、同号重放、B5 实时事件转发、取消与 7 秒关窗排空。 |
| `R4d` | 实例管家 | `runtime/desktop_host/steward` | 3474 (2407/1067) | B5, R2e, R4a, R4b | 每个长期实例默认启用的通用管家：仅读公开日志与开放参数（物理隔绝卡带源码），经 R2e(MIT rig-agent) 理解自然语言指令，并在宿主硬权限闸门下执行受控操作与故障分析。 |
| `R0` | 运行台 | `runtime` | 108 (8/100) | B5, C1, R1, R2, R3 | 运行侧总控室：把卡带目录、本机授权绑定（R1）、持久保险库（R3）和单轮执行引擎（R2）装配成可追踪的运行台会话。 |
| `R2a` | 准入与幂等 | `runtime/run_engine/admission` | 446 (309/137) | B3, B4, B5, C1 | 把守执行第一关：核对卡带摘要、校验输入类型与 256KiB/32层边界、管理 32 条永久槽位与单并发闸门，处理同 ID 重放与冲突拒绝。 |
| `R2e` | AI节点适配器 | `runtime/run_engine/ai_node` | 1492 (1291/201) | B5 | 封装 MIT 开源轻量 Agent SDK（rig-core + rig-agent 0.47.1），提供强制 max_turns 上限的有界工具循环与宿主工具白名单校验，绝不自研 Agent 引擎。 |
| `R2d` | 取消与有界清理 | `runtime/run_engine/cleanup` | 161 (109/52) | B5, R2b | 在 5 秒绝对预算内按序发送 MCP 取消、关闭管道、宽限 100ms、强杀并等待子进程退出；同时仲裁清理后终态，绝不让过期业务超时覆盖已成功的运行。 |
| `R2c` | 按步执行器 | `runtime/run_engine/executor` | 488 (318/170) | B5, R1, R2a, R2b, R3a, R3b | 按卡带确定计划串行执行每一步：校验动态参数、发原始单次可取消 MCP 请求、适配输出、严控总接收 ≤1MiB、按需触发产物导入并实时广播进度。 |
| `R2` | 单轮执行引擎 | `runtime/run_engine` | 667 (25/642) | B5, C1, R1, R2a, R2b, R2c, R2d, R3a | 把单次卡带运行拆成 4 站流水线：准入与幂等(R2a) → 预检与进程监管(R2b) → 按步执行(R2c) → 取消与有界清理(R2d)，并衔接记录库原子落盘。 |
| `R2b` | 预检与进程监管 | `runtime/run_engine/preflight` | 363 (292/71) | B5, R1, R2a | 先查本机工具白名单再拉起外部 MCP 子进程，握手前先登记进程句柄，钉死 2025-11-25 协议，发现工具并离线编译 Schema（≤1MiB）做静态预检。 |
| `R3b` | 文件产物库 | `runtime/vault_hub/artifacts` | 300 (243/57) | B4, B5 | 从角色专属 artifacts_root 安全导入步骤声明的 relay_artifacts 文件（单文件 ≤16MiB、单轮 ≤64MiB/64个），边拷边算 SHA-256 并支持逐字节复验。 |
| `R3` | 持久保险库 | `runtime/vault_hub` | 13 (5/8) | R3a, R3b | 把单次运行的可验证历史档案分成“运行记录库（R3a）”和“文件产物库（R3b）”两间子库协同保管。 |
| `R3a` | 运行记录库 | `runtime/vault_hub/records` | 1087 (927/160) | B3, B4, B5, C1, R3b | 管理每轮运行专属目录：先预订再发布；发布前先抢 CommitFence 提交栅栏再写临时文件（修复原版 F1），最后无覆盖原子落盘并支持全量复验读回。 |
