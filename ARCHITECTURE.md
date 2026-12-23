# 为什么分成这些房间

原来的 `CartridgeFlow-Relay` 为了挤进 6000 行代码预算，把大量不同职责压缩进了几个巨型黑盒文件（`run.rs` 820 行、`record.rs` 495 行、`package*.rs` 508 行），内部错误也大量退化成 `Result<T, ()>` 和裸 JSON 打补丁。

这次重构彻底抛弃“代码行数预算”的执念，按**人类与 AI 3 秒认知恢复 + 状态机边界**的 4 条判据来决定一间房该不该拆（只要 4 条全过，哪怕上千行也不强拆；撞中任意 1 条，哪怕两三百行也必须拆）：

1. **15 行认知恢复测试**：看 `src/lib.rs` + 本房 `ports/room.json` + 15 行以内 `docs/room.md`，能否在 3 秒内讲透职责、输入输出与致命雷区。
2. **单一状态机 / 单一变化原因**：房内只保留 0~1 套状态机；同一结构体或函数缠着 ≥ 2 套独立状态机时拆分。
3. **真理唯一源**：同一条安全/校验/协议规则全工程只写一次，消除双胞胎副本。
4. **改坏半径与插拔缝隙**：内部改动不误伤无关业务、新增同级能力可接在门外。

当前工程按上述标准组织为 **3 大模块 / 37 间房（桌面主发行端为 `desktop/` Tauri 2 + React 19 Calm Studio；顶层 `native-desktop/` GPUI 冻结保留为备份/实验端）**：

## 一、接口与底座（B 族 · 7 间房）

- **B0 接口与底座**：顶层入口汇总。
- **B1 命令行入口**、**B2 MCP服务端**、**B6 无头运行服务与通知**：薄协议、命令行与 Linux 无界面常驻运行壳层（B6 零新增依赖托管现有 R5 网页、SSE 事件流、成片 Range 视频流、SQLite 新闻库接口、QQ 邮箱 SMTPS 提醒及 `ctl` 命令行操控）。
- **B3 严格JSON与摘要**、**B4 安全路径与系统原语**、**B5 运行事件与轨迹**：全工程公共底座，收口严格 JSON、SHA-256、Windows 设备名/路径防穿越、原子重命名与结构化事件轨迹。

## 二、卡带与创作台（C 族 · 10 间房）

- **C0 卡带与创作台**：创作与卡带总入口。
- **C1 卡带规则校验**：校验 `relay.card/1` 结构、引用、无环与隐私边界并排出确定执行序。
- **C2 目录卡带管理**（含 **C2a 整包检查**、**C2b 本机准备**）：负责 `relay.package/1` 目录包完整性核验与本机授权准备。
- **C3 作者开发台**：纯 Rust 侧作者窗口门禁与请求路由总控（`AuthorDesk`），主发行端由 `desktop/`（Tauri 2 + React 19 Calm Studio，`cf-author`）直连驱动；`native-desktop/`（GPUI）冻结保留为备份/实验端，后端下拆四路子房：
  - **C3a 卡带编排与导出**：草稿实时校验（C1 + 视图合约）与便携目录卡带包导出（C2a 复验）。
  - **C3c 设计台透视与代理控制**：解析卡带三档自由度契约（`slots.json`：`locked` / `slot` / `vibe`）、提取源码行号片段（Recipe X-Ray）、强校验写入有界插槽，并暴露面向外部 AI Agent 的低学习成本 10 工具 `author-mcp` 服务（含实时节点试跑、原生图片回传、人类批注读取与一键转正）与实时 GUI 桥接。
  - **C3d 节点试跑实验室**：与 `R3a` 正式记录库物理隔离的 `<runs_root>-trials/` 草稿试跑引擎，复用 `R1` 同源干净子进程环境免 `prepare` 实时跑单步/向下级联/批量参数扫频，输出未脱敏报错与 `stderr` 尾行、持久化预览图与 Base64 载荷、支持上游锁定/最近版本继承、人工框选批注回流与一键转正锁定写 `CHANGELOG.md`。
  - **C3e 代理驱动与会话宿主**：AI 原生设计台的可插拔引擎与会话托管层（零新增 Rust 依赖），仅留 1 套极简内置默认兜底引擎（`cf-builtin`），开放 `relay.agent-driver/1` 驱动契约热插拔 `Antigravity (agy)` 原生 ACP v1、`Claude Code`、`Codex`、`Gemini CLI` 及自定义 CLI/SDK；在隔离的 `<runs_root>-sessions/` 内自动维护会话账本、零污染会话级 `author-mcp` 挂载、一跳 JSON 认知索引与 CF 护栏特调、断点续接、分支分叉、跨引擎交接单与外弹特调 CLI 终端。

## 三、运行台（R 族 · 20 间房）

- **R0 运行台**：运行总入口。
- **R1 本机授权与绑定**：加载 `relay.bindings/1` 本机授权与超时边界。
- **R2 单轮执行引擎**（含 **R2a 准入与幂等**、**R2b 预检与进程监管**、**R2c 按步执行器**、**R2d 取消与有界清理**、**R2e AI节点适配器**）：把原 820 行 `run.rs` 按 5 套独立职责拆清，消除 F1 超时覆写成功结果的竞态，并把 AI 节点接在门外。
- **R3 持久保险库**（含 **R3a 运行记录库**、**R3b 文件产物库**）：以 OS 排他锁 + `CommitFence` 栅栏 + 单硬链接流式校验守住落盘一致性。
- **R4 运行实例与管家**（含 **R4a 轻量策略层**、**R4b 实例与独立记忆**、**R4c 触发与恢复调度**、**R4d 实例管家**、**R4e 单次运行会话**）：双桌面宿主与长期实例总控，默认配备物理隔离公开视野的实例管家，并将单次运行槽位/准入/取消/关窗排空状态机拆出至 `R4e` 实现物理隔离。
- **R5 客户运行台**（含 **R5a 单次运行舞台**、**R5b 长期实例守护台**）：终端客户操作台组合房（与作者端和工程观测面板硬隔离）。主发行桌面端由 `desktop/`（Tauri 2 + React 19 Calm Studio，`cf-runtime`）直连 `ClientDesk` 承载；`native-desktop/`（GPUI）冻结保留为备份/实验端；`R5a`/`R5b` 嵌入式网页资产专供 `B6` Linux 无头 Web 看板使用，彻底去除业务硬编码。

## 四、铁律与自动化门禁（融合 Rust 骨架机制，防止退回黑盒）

- **三格铁律 + 5 层单向依赖**：每间房固定 `ports/ code/ docs/`，`code/` 严禁跨房 `use crate::...`、越界 `#[path]` 或越界 `include*!`，跨房协作一律收口在 `ports/`，大房在 `code/` 与 `ports/` 内按职责拆分子模块（全仓单文件 ≤ 1,000 行）。37 间房按 `arch.policy.json` 严格服从 5 层单向 DAG（`app → authoring → runtime → spec → foundation`），0 循环依赖。
- **硬红线（`tools/health_check.py` + `tools/rust_surface.py` + `tools/secrets_scan.py`，0 容忍）**：
  1. 三格完整、`code/` 零越界私联、`ports/` 走对方大门、词法级拦截越界 `#[path]` / `include*!`；
  2. `ports/` 真实跨房引用与 `ports/room.json` 100% 对账、房间图 0 循环依赖、5 层单向无反向依赖；
  3. **对外接口指纹锁（`tools/doc_baseline.json`）**：解析每间房公开导出签名与连接，仅在对外接口变化时强制要求实质更新 `docs/room.md`（去空白归一化防加空格敷衍）并通过 `--lock` 登记，纯改内部私有实现不打扰文档；
  4. `docs/room.md` 速读卡按字数与字节双卡（≤ 600 有效字符且 ≤ 2,048 B）；
  5. `MAP.md` 同步校验与全模式密钥扫描（`sk-` / `ghp_` / `AKIA` / `AIza` / `xox*` / 私钥 / `.env`）。
- **暂存区快照 Git Hook + 门禁回归测试**：
  1. `.githooks/pre-commit` 通过 `git checkout-index` 导出**暂存区临时快照**运行体检、`MAP.md` 一致性校验与密钥扫描（完美兼容 `git add -p`，不偷改工作区也不自动 `git add`），随后跑一次离线核心测试（`cargo test --offline --locked`）；
  2. 2.6 MB `viewer/project_data.js` 与用户运行态永不入库（需要看 `index.html` 全景亮灯图时手动运行 `python -B tools/build_viewer_data.py`）；
  3. 增删房间必须同步更新本 `ARCHITECTURE.md`（新建房间使用 `tools/new_room.py` 并登记 `arch.policy.json` 的 `room_layers`）；
  4. 全部门禁规则由 `tools/test_arch_gates.py` 负向回归测试锁死，确保绕过写法持续被拦。
