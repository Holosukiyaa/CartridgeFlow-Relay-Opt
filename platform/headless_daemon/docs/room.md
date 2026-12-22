# 无头运行服务与通知（B6）

让 CartridgeFlow-Relay 在无界面 Linux / Windows 服务器上作为长期守护进程持续运行，零新增 Cargo 依赖，由 `serve-runtime` 与 `ctl` 两个命令组成：

- **通用运行台托管（复用 R5）**：同一端口托管嵌入式 `R5` 客户运行台远程网页与 `POST /api/desktop_request`、`GET /api/events`（SSE 实时事件），在 Linux/服务器部署下与本地 GPUI 原生运行台（`cf-runtime-native`）共享同一套 `ClientDesk` 内核，静态资源强制 `Cache-Control: no-store` 防旧缓存错位。
- **通用产物库与血缘追溯（`/api/media`）**：自动识别所有卡带生成的 `.meta.json`（`relay.artifact-provenance/1` / `relay.episode-provenance/1`）并聚合为带参数配方、时间戳与上游溯源的通用交付物索引，同时支持 HTTP `Range 206` 视频流式播放与下载。
- **卡带扩展与无生命周期松管外挂仓（`attached_vaults`）**：自动发现每个卡带 `slots.json` 声明的实线主流程与虚线无生命周期松管仓（`GET /api/flows`、`/api/health` 与 `/api/index` 返回 `card_flows`），安全托管 workbench 外挂仓静态资产（`/api/vault/{card_id}/{vault_id}/assets/*`）、只读数据桥接（`/data/*`）、字体白名单（`/fonts/*`）及原子持久化状态（`GET|POST /api/vault/{card_id}/{vault_id}/state` 写入 `data/vaults/`），并依据公开声明动态下发 `mounted_extensions`。
- **面向 AI / Agent 的统一 JSON 索引（`GET /api/index`）**：一跳返回所有已装载卡带、最近试跑、长期实例、`fleet_summary` / `fleet_alerts`（含未读值班简报与漏跑告警）、通用产物血缘摘要、按需挂载扩展与下钻接口地址。
- **QQ 邮箱 SMTPS 主动通知 & 纯命令行 `ctl`**：实例失败/未知/待确认、预算黄线预警/红线软停/单轮飙升、版本金丝雀自动回滚或新产物落盘时通过 `curl` 走 `smtps://smtp.qq.com:465` 推送通知，自动内嵌 `R4d` 生成的结构化值班诊断简报并屏蔽纯管家聊天事件防刷屏；同时新增 `/api/usage`、`/api/budget`、`/api/releases`、`/api/hot-reload`、`/api/rollback` 与 `/api/deploy-release` 远程零停机热发版接口，`ctl` 支持 `usage`、`releases`、`reload`、`rollback`、`fleet-status`、`fleet <消息>` 与 `schedule` 等零锁冲突操作。
- **薄门面连接层拆分（`ports/`）**：`entry.rs` 保留启动与生命周期调度，HTTP/SSE/静态资产/外挂仓路由拆至 `http_handler.rs`，纯命令行客户端拆至 `ctl_cli.rs`。
