# AGENTS.md — CartridgeFlow-Relay (`CF-Relay-Opt`) AI 协作手册

本仓库采用 **「房间式可观测施工框架 + 7 项架构适应度标准」**（3 大模块 / 37 间房）。所有 AI 代理开工与提交必须遵守以下协议。

---

## 一、AI 开工 3 步标准动作（禁止盲目全仓 grep）

1. **一跳看全景**：先读根目录 `MAP.md`（约 5 KB，含全部 37 间房 ID、路径、行数与依赖）和 `src/lib.rs`（97 行 Rust 模块表）。
2. **两跳进房间**：只读取目标房间的 `ports/room.json` + `docs/room.md`（≤ 600 字速读卡），确认职责、输入输出与雷区后再读具体代码文件。
3. **改完立刻体检与测试**：
   ```powershell
   $env:PYTHONUTF8 = "1"; python -B tools/health_check.py --write-map
   cargo +stable-x86_64-pc-windows-msvc test --offline --locked
   ```
   若改动了 `desktop/web/`，同步跑 `Push-Location desktop\web; npm test; Pop-Location`。

---

## 二、铁律：三格房间结构（`ports/` · `code/` · `docs/`）

- `ports/room.json`：房间语义护照（`id`、`name`、`summary`、`inputs`、`outputs`、`connections`、`division`）。
- `ports/entry.rs`（大房按职责拆 `ports/*_ops.rs`）：**唯一对外门面与跨房装配层**。优先使用薄导出，避免新增无意义的一对一透传样板。
- `code/impl.rs`（大房在 `code/` 内按职责拆同级子模块 `#[path = "..."] mod ...;`）：纯内部实现，**严禁跨房 `use crate::...`**。
- `docs/room.md`：速读卡。**硬上限 ≤ 600 有效字符且 ≤ 2,048 字节**（按字数与字节双卡，禁止超长段落）。

---

## 三、7 项自动化门禁（配置见 `arch.policy.json`）

### 3 条硬红线（阻断提交，0 容忍）
1. **越界私联数 = `0`**：`code/` 严禁跨房引用；`ports/` 跨房必须走对方 `ports/`。
2. **连接漏报 & 文档漂移 = `0`**：`ports/` 真实跨房引用必须全部登记在 `ports/room.json`；改动某房 `code/` 或 `ports/` 时必须同步改 `docs/room.md`，或在提交信息写 `<房间ID>: 说明未改理由：<≥6字原因>`（禁 `wip`/`tmp`）；增删房间必须同步改 `ARCHITECTURE.md`。
3. **速读卡体积 ≤ 600 字 / 2,048 B**：保持 3 秒认知恢复。

### 4 条黄灯区间（预警提醒，不死卡）
4. **单源码文件体量**：绿区 **300～700 行**，单文件 **> 1,000 行**亮黄灯（应在房内按职责拆子模块，禁止为了凑行数机械劈裂状态机）。
5. **目录深度**：≤ 3 层（`platform/room` 或 `runtime/group/subroom`）。
6. **全仓门面占比 `γ`**：目标压低胶水占比（> 25% 持续亮黄灯提醒）。
7. **体检耗时 `t_gate`**：≤ 3 秒。

---

## 四、可视化快照与隔离规则

- `MAP.md` 随每次提交自动刷新入库；**`viewer/project_data.js`（2.6 MB）不再随 Git 入库**。需要双击打开 `index.html` 看全景亮灯图时，手动执行：
  ```powershell
  $env:PYTHONUTF8 = "1"; python -B tools/build_viewer_data.py
  ```
- 新建房间使用脚手架：`python -B tools/new_room.py --root runtime --name <dir> --id <ID> --title "<中文名>" --lang rs`。
- 永不入库：`*.env`、私钥、`demo_artifacts/`、`runs_root/`、`*-runs/`、`*-instances/`、`examples/packages/*/data/*.db`、`viewer/project_data.js`。
