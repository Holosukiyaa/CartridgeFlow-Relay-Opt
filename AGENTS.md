# AGENTS.md — CartridgeFlow-Relay (`CF-Relay-Opt`) AI 协作手册

本仓库采用 **「房间式可观测框架 + Rust 骨架级门禁」**（3 大模块 / 37 间房 / 5 层单向 DAG）。所有 AI 代理开工与提交必须遵守以下协议。

---

## 一、AI 开工 3 步标准动作（禁止盲目全仓 grep）

1. **一跳看全景**：先读根目录 `MAP.md`（稳定不抖动，列出 37 间房的层级、路径、依赖与主要对外导出符号）和 `src/lib.rs`（97 行 Rust 模块表）。
2. **两跳进房间**：只读取目标房间的 `ports/room.json` + `docs/room.md`（≤ 600 字速读卡），确认职责、输入输出与雷区后再读具体代码文件。
3. **改完立刻体检与测试**：
   ```powershell
   $env:PYTHONUTF8 = "1"; python -B tools/health_check.py --check-map
   cargo +stable-x86_64-pc-windows-msvc test --offline --locked
   ```
   若改动了 `desktop/web/`，同步跑 `Push-Location desktop\web; npm test; Pop-Location`。

---

## 二、铁律：三格房间结构与 5 层严格单向依赖

- **三格结构**：
  - `ports/room.json`：房间语义护照（`id`、`name`、`summary`、`inputs`、`outputs`、`connections`、`division`）。
  - `ports/entry.rs`（大房按职责拆 `ports/*_ops.rs`）：对外门面与跨房装配层，优先薄导出。
  - `code/impl.rs`（大房在 `code/` 内按职责拆同级子模块）：纯内部实现，**严禁跨房 `use crate::...`、越界 `#[path]` 或越界 `include*!`**。
  - `docs/room.md`：速读卡，**硬上限 ≤ 600 有效字符且 ≤ 2,048 字节**。
- **5 层严格单向依赖（配置见 `arch.policy.json`，禁止反向依赖与任何循环依赖）**：
  `app`（`B0/B1/B2/B6`）→ `authoring`（`C0/C2*/C3*`）→ `runtime`（`R0~R5*`）→ `spec`（`C1`）→ `foundation`（`B3/B4/B5`）

---

## 三、自动化门禁（硬红线 vs 黄灯）

### 硬红线（阻断提交，0 容忍）
1. **边界零越界**：`code/` 禁跨房引用；`ports/` 跨房必走对方 `ports/`；词法级拦截任意空格 `#[path]`、`#[cfg_attr(..., path = ...)]` 及跨房 `include!` / `include_str!` / `include_bytes!`。
2. **连接 100% 对账 + 0 循环依赖 + 5 层单向依赖**。
3. **对外接口指纹锁（`tools/doc_baseline.json`）**：仅当 `ports/` 对外公开签名或连接变化时，才要求实质更新 `docs/room.md`（去空白归一化防加空格敷衍）并运行 `python -B tools/health_check.py --lock`；**纯改内部函数体/私有实现/注释不触发文档拦截**。
4. **速读卡体积 ≤ 600 字 / 2,048 B**。
5. **`MAP.md` 同步**：若新增/改动房间、依赖或公开导出导致 `MAP.md` 过期，提交前必须先运行 `python -B tools/health_check.py --write-map` 并手动 `git add MAP.md`。
6. **全模式密钥与运行态隔离**：拦截 `sk-`、`ghp_`、`github_pat_`、`AKIA`、`AIza`、`xox*`、私钥头与 `.env`/`*.pem`/`*.key`、`viewer/project_data.js`。

### 黄灯区间（预警，不死卡）
- 单源码文件 > 1,000 行（推荐 300～700 行甜区，禁止机械劈裂完整状态机）、目录深度 > 3、门面占比 `γ` > 25%、体检耗时 > 3s。

---

## 四、提交流程与常用命令

- **`git commit`（`.githooks/pre-commit`）只检查 Git 暂存区临时快照**（完美兼容 `git add -p`，绝不偷改工作区或偷偷 `git add`）。
- 常用命令：
  ```powershell
  # 新建房间并刷新 MAP.md
  python -B tools/new_room.py --root runtime --name <dir> --id <ID> --title "<中文名>" --lang rs

  # 对外接口变化并更新 docs/room.md 后，登记新指纹并刷新 MAP.md
  python -B tools/health_check.py --lock --write-map

  # 运行门禁负向回归测试（验证所有绕过写法均被拦住）
  python -B -m unittest tools/test_arch_gates.py -v

  # 按需手动生成离线可视化全景图数据（不入 Git）
  python -B tools/build_viewer_data.py
  ```

---

## 五、生产 VPS 运维与热部署技能

涉及香港生产 VPS 巡检、Calm Studio 前端 0 停机热换、卡带版本槽热部署/回滚、Rust 底座增量同步或无头排错时，请先读取仓内技能：
- `.agents/skills/cf-relay-vps-ops/SKILL.md`（及同目录 `references/pitfalls-and-architecture.md`）
