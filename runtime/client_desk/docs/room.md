# 客户运行台（R5）

面向最终业务使用者的**通用卡带运行台**组合房，严格守住 `R5` 客户角色边界（编译期物理隔离作者页，运行期禁用 `inspect`），零特定业务硬编码，按「人看精简概览 + 选择性折叠展开，AI 读结构化 JSON 索引」双轨组织三项通用平台分区：

```
cf-runtime-native (GPUI 直连 ClientDesk) / serve-runtime (B6 嵌入式网页)
                                   ─▶ R5 客户运行台总装（Rust 门禁 + ports/ui_entry.js 无头 HTTP/SSE 传输）
                                   ├─▶ R4 运行实例与管家（后端调度与安全边界）
                                   ├─▶ R5a 单次运行舞台（运行页/结果页分离、上次参数⇒结果对照、结果直出展示）
                                   └─▶ R5b 长期实例守护台（弹窗建实例、强归属实例身份头、4 通用子页签与可展开轮次筛选）
```

本地桌面已升级为纯 Rust GPUI 原生运行台（`native-desktop` / `cf-runtime-native`）进程内直连 `ClientDesk`；在无头 Web 模式下通过 `embedded_web_asset` 专供 `B6` 远程浏览器看板复用，仅保留 3 个通用平台顶栏分区：
- **与设计台同源的「内容优先」极简工作站（v6）**：
  1. **全宽工作台首页**：去掉冗长营销横幅与空 KPI 大盒，顶栏一行呈现实时计数，主屏全宽展示「产线房间墙」（自动解析并亮出最新成品封面图、标题与核心规格）与「卡带库」，左侧可一键呼出「全局总控 AI」，**绝不向首页泄露各卡带下挂原料仓**；
  2. **专属实例房间（左通高可拖拽 AI 管家 + 右核心内容舞台）**：与设计台保持 100% 一致的视觉语言与空间肌肉记忆——左侧通高可拖拽调宽/折叠/全屏的专属 AI 管家柱；右侧单层 48px 顶栏（下划线分页 `产出` / `素材仓` / `设置` / `日志` + 唯一主按钮 `▶ 跑一轮`）+ 34px 极薄状态条；
  3. **R5 安全回环流媒体与产物呈现引擎（`RuntimeMediaServer`）**：内置零外部依赖的 `127.0.0.1:0` HTTP 206 Range 拖拽播放服务，提供 `runtime_resolve_media` 与 `runtime_reveal_media`，严格限定仅放行本工作区内的安全媒体/文稿（`.mp4/.webm/.mov/.png/.jpg/.webp/.mp3/.wav/.srt/.md/.json/.txt`），严禁读取源码（`.py/.rs/.js`）或敏感配置（`card.json/bindings.json/.env`）；前端按产出类型直接呈献高清视频播放器、点击灯箱大图图集、音频播放条与时间轴字幕/文稿直读，彻底告别冷冰冰的绝对路径。
  4. **贴边满屏素材仓（含一键置顶/剔除挑片）、跨房共享库余粮直显与零命令行环境体检面板**：素材仓单滚轮满屏直读 SQLite 数据库、Markdown 与 JSON 剧本，并支持 `runtime_vault_curate` 在沙箱内对结构化素材一键标记「📌 置顶必讲」或「🚫 剔除不播」；`runtime_supply_chain` 自动探测跨卡带共享数据库（如上游采集与下游视频共享 `radar.db`）的 24h 鲜活待播余粮与可出片期数；顶栏内置「环境与密钥」体检面板（`runtime_env_health` / `runtime_env_save_keys`），支持零命令行粘贴保存 `DEEPSEEK_API_KEY` / `GEMINI_API_KEY`（同步写入用户环境与便携 `local.env` 并自动绑定管家引擎）以及一键检查无头浏览器、FFmpeg、Python 3 与 Node.js 就绪状态。
- **看门狗软异常钩子、资源燃料阈值与版本槽热更新**：支持在房间内配置连续静默空产出阈值、周期复盘间隔以及单日 Token/费用预算与单轮飙升熔断阈值，并通过 `ClientDesk` 统一透传 `usage_overview` / `budget_update` / `card_releases_list` / `card_hot_reload` / `card_rollback_release` 与 `deploy_release_bundle`，支撑本机 GPUI 运行台与 `B6` 无头服务的 24h 不停机运维。
- **单次投产 & 产物库 & AI 索引**：单次投产直接呈现场景预设条、全人话参数、下挂仓直览与实线主干+虚线外挂仓拓扑；产物库按卡带展示带 `.meta.json` 血缘与 `vault_snapshot` 的交付成品并支持一键带入微调重跑；顶栏 `{ } AI 索引` 一键查看 `GET /api/index`。
