# CartridgeFlow-Relay (`CF-Relay-Opt`)

> **把“聊天式 AI 作坊”固化为“可观测、可复现、可挂机”的确定性卡带内容工厂。**
>
> 基于 **Rust + Tauri 2 / React 19 (Calm Studio) + Room-Based Observable Architecture（房间式可观测施工框架，3 大模块 / 37 间房）** 打造的 AI 卡带编排、试跑、授权执行与多平台运行台工程。

- **AI 一跳全景地图与协作手册**：先读 [`MAP.md`](MAP.md) 与 [`AGENTS.md`](AGENTS.md)
- **离线可视化全景图与轨迹亮灯**：运行 `python -B tools/build_viewer_data.py` 后双击打开 [`index.html`](index.html)
- **37 间房拆分判据与 7 项门禁**：阅读 [`ARCHITECTURE.md`](ARCHITECTURE.md) 与 [`arch.policy.json`](arch.policy.json)
- **分平台运行台部署指南**：查看 [`deploy/README.md`](deploy/README.md)（[`deploy/windows/`](deploy/windows/README.md) ｜ [`deploy/linux/`](deploy/linux/README-holosukiya.md)）

---

## 一、核心理念：为什么用卡带（Cartridge）替代纯聊天？

直接和 AI 聊天生产复杂多步骤产物（如长视频、漫剧、数据动画、深度研报）时，容易出现提示词漂移、角色换脸、步骤漏检和来回拉扯。`CartridgeFlow-Relay` 通过 **三档自由度契约（`slots.json`）** 把生产过程拆成隔离的房间：

| 自由度 | 英文代号 | 职责分工 | 典型示例 |
| :--- | :---: | :--- | :--- |
| **规则锁死** | `locked` | 100% 确定性代码接管脏活累活，0 幻觉 | 5 大铁律正则门禁、配音时钟切 SRT、第 5 幕硬静音混音、30fps FFmpeg 并发压制、`-14 LUFS` 响度标准化、`ffprobe` 硬验真 |
| **有界插槽** | `slot` | 结构化配置、原料仓、预设与评分权重，与代码解耦 | 原料库 `dungeon_materials.json` / `arsenal.db`、预设参数 `presets.json`、红线规则表 |
| **创意生成** | `vibe` | 只把 AI 放在最需要创意的窄切口，受上下游契约约束 | DeepSeek/Gemini 剧本扩写、Nano Banana 3 携定妆锚点锁脸连画 |

---

## 二、总体架构与双端联动

```mermaid
flowchart LR
    subgraph Author["作者开发台 · Author Desk (C3)"]
        A1["蓝图画布 / 参数检查器"]
        A2["单步试跑实验室 (C3d)"]
        A3["author-mcp (外部 AI 代理直连)"]
    end

    subgraph Core["Rust 核心执行引擎 (B + R1~R4)"]
        C1["卡带规则校验 (C1) & 目录包授权 (C2)"]
        C2["单轮执行引擎 (R2a~R2e) & 32 槽准入"]
        C3["持久保险库 (R3) & 长期实例守护管家 (R4)"]
    end

    subgraph Runtime["客户运行台 · Client Runtime Desk (R5 / B6)"]
        W1["桌面主发行运行台<br/>desktop (Tauri 2 + React 19 Calm Studio)"]
        L1["Linux 无头运行台<br/>deploy/linux/ (B6 Web + CLI + systemd)"]
    end

    subgraph Cards["旗舰卡带矩阵 (examples/packages/)"]
        P1["viral-kernel-forge<br/>爆款选题与做法拆解厂"]
        P2["c2v-mechanism-studio<br/>C2V 程序化机制动画厂"]
        P3["life-dungeon-studio<br/>人生副本 V2 锁脸漫剧厂"]
        P4["ai-radar-pulse<br/>AI 前沿 24h 溯源雷达"]
    end

    Author -->|"校验 / 试跑 / 导出卡带包"| Core
    Core --> Runtime
    P1 -->|"沉淀母版与待拍原料 (arsenal.db)"| P2
    P1 -->|"联动上游原料仓"| P3
    Runtime --> Cards
```

---

## 三、运行台分平台目录（Windows / Linux）

同一套 Rust 核心引擎与 `R5` 客户运行台前端，按部署形态拆分为独立平台目录：

| 平台目录 | 定位与形态 | 核心产物 | 当前状态 |
| :--- | :--- | :--- | :---: |
| `desktop/` | **Windows 桌面主发行版（作者设计台 + 客户运行台）**<br/>Tauri 2 + React 19 + Tailwind v4 Calm Studio 纯平零渐变风格，支持免打包本地浏览器直连开发与一键便携打包 | `cf-author.exe`<br/>`cf-runtime.exe`<br/>`cf-web-dev` | **主力发行线** |
| [`deploy/windows/`](deploy/windows/README.md) | **Windows 交付打包与配置模板**<br/>Tauri 便携包脚本与本机绑定/卡带清单模板 | `package_tauri_desktop.ps1` | 现役维护 |
| [`deploy/linux/`](deploy/linux/README-holosukiya.md) | **Linux 无头运行台 + Web 守护服务**<br/>Debian 13 + systemd + Cloudflare Tunnel + `ctl` 命令行 | `cartridgeflow-relay`（无头 Web/CLI） | 持续研制中（下一阶段重点） |

> 路线说明：Windows 桌面端统一收敛至 **`desktop/`（Tauri 2 + React 19 Calm Studio）**，历史 Pure Rust + GPUI 版本（`native-desktop/`）已完整归档至 GitHub 分支 `archive/gpui-native-desktop`，主分支与本地目录仅保留最新主线。`R5` 嵌入式网页（`runtime/client_desk/code/ui/`、`R5a`/`R5b`）继续专供 **Linux `B6` 无头 Web 面板**使用。

---

## 四、内置旗舰内容工厂卡带（`examples/packages/`）

| 卡带 ID | 定位 | 核心生产链路 |
| :--- | :--- | :--- |
| `viral-kernel-forge` | 爆款作品选题与 C2V 做法逆向复刻厂 | 4 猎场自动巡航 / VIP 指定链接 → 双阶段过滤排序 → 抽评论与 9 宫格真实分镜 → 提炼母版与待拍施工单入 `arsenal.db` |
| `c2v-mechanism-studio` | C2V 程序化机制动画制片厂 | 对接上游 `arsenal.db` 按序消料防重 → 分镜编排 → Gemini/Edge TTS 时钟 → 1080p 30fps（`16:9` / `9:16`）程序化机制动画 + 封面 + 6 格验真表 |
| `life-dungeon-studio` | 人生副本 V2 · 原料消料与锁脸漫剧制片厂 | 内置 6 套高现实颗粒度原创原料仓（兼通上游库）→ 六幕 5 大铁律反说教门禁 → Nano Banana 3 定妆锁脸 12 镜 + 中文 UI 叠印 → 第 5 幕硬切静音混音 → 1080p 动态漫剧成片 |
| `ai-radar-pulse` | AI 前沿 24h 一手溯源与实拍证据雷达 | 多源抓取 → 红线过滤与关注度排序 → 原文实拍截图留证 → 结构化入库 |
| `ai-radar-daily-brief` / `ai-daily-brief` | AI 资讯自动日更制片管线 | 雷达选题 → 编剧 → 动效分镜 → 配音压制 |
| `google-flow-drama` / `life-dungeon-drama` | 早期短剧实验卡带（保留参考） | 角色锚点、首帧连画与音画实验 |

---

## 五、房间式工程地图（3 大模块 / 37 间房）

每间房严格遵守 **三格铁律（`ports/` `code/` `docs/`）**，由 `tools/health_check.py` 与 `.githooks` 自动守门：

- **接口与底座（B 族 · 7 间房，`platform/` + `src/`）**：`B0` 顶层汇总、`B1` CLI、`B2` MCP 服务端、`B3` 严格 JSON/摘要、`B4` 安全路径与系统原语、`B5` 运行事件与轨迹、`B6` 无头运行服务与通知。
- **卡带与创作台（C 族 · 10 间房，`studio/`）**：`C1` 卡带校验、`C2` 目录包检查与本机准备、`C3` 作者开发台（`C3a` 编排导出、`C3c` X-Ray 透视与 `author-mcp`、`C3d` 隔离试跑实验室、`C3e` AI 代理驱动与会话宿主；主桌面界面由顶层 `desktop/` `cf-author` 承载）。
- **运行台（R 族 · 20 间房，`runtime/`）**：`R1` 本机授权与绑定、`R2` 单轮执行引擎（`R2a~R2e`）、`R3` 持久保险库、`R4` 长期实例调度与管家（`R4a~R4e`）、`R5` 客户运行台（`ClientDesk` 供 `desktop/` `cf-runtime` 直连，`R5a`/`R5b` 嵌入式网页专供 `B6` 无头看板）。

---

## 六、Windows 快速上手

### 1. 环境准备
- Rust MSVC 工具链（`stable-x86_64-pc-windows-msvc`）
- Node.js 22+（构建 `desktop/web` 前端资源；`npm test` 需 Node 22.6+/26 原生 TS 支持）
- Python 3.12+（执行卡带内部房间逻辑）
- 在本机环境变量或 `%LOCALAPPDATA%\CartridgeFlow\local.env` 中配置所需模型 API Key（如 `GEMINI_API_KEY`、`DEEPSEEK_API_KEY`）；**严禁写入仓库文件**

### 2. 免打包直接拉起现役 UI（推荐开发 / 实盘卡带联调）
```powershell
# 终端 1：启动零依赖本地 Rust 后端桥接（挂载实盘 author.json 与 runtime.json）
Push-Location desktop
cargo +stable-x86_64-pc-windows-msvc run --offline --locked --features web-dev --bin cf-web-dev -- `
  --author-config "$env:LOCALAPPDATA\Temp\cf-relay-opt-live\author-desk\author.json" `
  --runtime-config "..\target\live-runtime\runtime.json"
Pop-Location

# 终端 2：启动 Vite 热更新前端，在浏览器打开：
#   作者设计台：http://127.0.0.1:5178/author.html
#   客户运行台：http://127.0.0.1:5178/runtime.html
Push-Location desktop\web; npm run dev; Pop-Location
```

### 3. 编译并打包 Windows 桌面发行版（`desktop/` · Tauri 2 + React 19）
```powershell
# 1) 测试并构建前端静态资源（生成 desktop/web/dist）
Push-Location desktop\web; npm test; npm run build; Pop-Location

# 2) 构建 Release 版作者设计台与客户运行台（首次双击启动自动在 %LOCALAPPDATA%\CartridgeFlow\workspace 建立空白工作区）
Push-Location desktop
$env:TAURI_CONFIG = [System.IO.File]::ReadAllText("$PWD\tauri.author.conf.json", [System.Text.Encoding]::UTF8)
cargo +stable-x86_64-pc-windows-msvc build --offline --release --features author --bin cf-author
$env:TAURI_CONFIG = [System.IO.File]::ReadAllText("$PWD\tauri.runtime.conf.json", [System.Text.Encoding]::UTF8)
cargo +stable-x86_64-pc-windows-msvc build --offline --release --features runtime --bin cf-runtime
Pop-Location
```

> 历史归档：早期 Pure Rust + GPUI 版本已归档在 GitHub 分支 `archive/gpui-native-desktop`。

### 4. 工程校验与常用开发命令
```powershell
# 离线运行全部核心引擎集成与安全边界测试
cargo +stable-x86_64-pc-windows-msvc test --offline --locked

# 离线运行 desktop/web 前端回归测试
Push-Location desktop\web; npm test; Pop-Location

# 运行 37 间房全量架构体检（边界/0环/5层/接口指纹锁/MAP.md/密钥）
$env:PYTHONUTF8 = "1"; python -B tools/health_check.py --check-map

# 对外接口变化并改完 docs/room.md 后登记指纹并刷新稳定 MAP.md
$env:PYTHONUTF8 = "1"; python -B tools/health_check.py --lock --write-map

# 运行架构门禁负向回归测试
$env:PYTHONUTF8 = "1"; python -B -m unittest tools/test_arch_gates.py -v

# 按需生成离线可视化全景图数据（供双击 index.html 展示，不入 Git）
$env:PYTHONUTF8 = "1"; python -B tools/build_viewer_data.py

# 启动作者开发台外部 Agent stdio MCP 服务（与打开的桌面台零锁冲突联动）
cargo run --offline --locked -- author-mcp --config <author.json>
```

---

## 七、安全与运行态隔离（O-010）

仓库通过 `.gitignore` 与 `.githooks/pre-commit` 硬隔离所有敏感与运行态文件：
- 永不入库：`*.env`、私钥（`*_ed25519` / `*.pem`）、探针 Token、本机 `*.local.json`、运行记录（`*-runs/`、`*-instances/`、`examples/packages/*/data/*.db`、`examples/packages/*/out/`）与编译产物（`target/`）。

---

## 八、近期演进路线

- [x] 核心房间可观测架构、隔离试跑实验室（`C3d`）与 `author-mcp` 联动
- [x] 上下游内容工厂闭环跑通（`viral-kernel-forge` → `c2v-mechanism-studio` & `life-dungeon-studio`）
- [x] 分平台运行台目录拆分（`deploy/windows/` 与 `deploy/linux/`）
- [x] **主发行桌面端收敛至 `desktop/`（Tauri 2 + React 19 Calm Studio），历史 GPUI 版本已归档至 `archive/gpui-native-desktop` 分支**（支持免打包本地浏览器直连实盘卡带与一键打包发行）
- [ ] **Linux 无头运行台完整上线**：在 Debian 13 VPS 实机编译部署，打通 7×24 长期实例巡航、外网 Web 面板与卡带跨平台兼容
