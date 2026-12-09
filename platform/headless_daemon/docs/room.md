# 无头运行服务与通知（B6）

让 CartridgeFlow-Relay 在无界面 Linux / Windows 服务器上作为长期守护进程持续运行，零新增 Cargo 依赖，由 `serve-runtime` 与 `ctl` 两个命令组成：

- **通用运行台托管（复用 R5）**：同一端口托管嵌入式 `R5` 客户运行台与 `POST /api/desktop_request`、`GET /api/events`（SSE 实时事件），静态资源强制 `Cache-Control: no-store` 防旧缓存错位。
- **通用产物库与血缘追溯（`/api/media`）**：自动识别所有卡带生成的 `.meta.json`（`relay.artifact-provenance/1` / `relay.episode-provenance/1`）并聚合为带参数配方、时间戳与上游溯源的通用交付物索引，同时支持 HTTP `Range 206` 视频流式播放与下载。
- **卡带扩展按需挂载（`mounted_extensions`）**：依据已装载卡带的公开声明动态下发卡带级数据面板挂载信息（如 SQLite 分面检索 `/api/news` 与静态附件 `/api/evidence/file/*`），绝不在平台顶栏写死特定业务页。
- **面向 AI / Agent 的统一 JSON 索引（`GET /api/index`）**：一跳返回所有已装载卡带、最近试跑、长期实例、`fleet_summary` / `fleet_alerts`（含未读值班简报与漏跑告警）、通用产物血缘摘要、按需挂载扩展与下钻接口地址。
- **QQ 邮箱 SMTPS 主动通知 & 纯命令行 `ctl`**：实例失败/未知/待确认或新产物落盘时通过 `curl` 走 `smtps://smtp.qq.com:465` 推送通知，自动内嵌 `R4d` 生成的结构化值班诊断简报并屏蔽纯管家聊天事件防刷屏；`ctl` 直连本机守护进程支持 `fleet-status`、`fleet <消息>`、`schedule <id> <manual|interval <secs>>` 等操作而不触发磁盘锁冲突。
