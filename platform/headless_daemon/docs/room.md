# 无头运行服务与通知（B6）

在无界面 Linux/Windows 服务器 7×24 托管运行台（零新增 Cargo 依赖），含 `serve-runtime` 守护服务与 `ctl` 命令行：

- **通用运行台托管**：复用 `R5` `ClientDesk` 托管嵌入式网页、`POST /api/desktop_request` 与 `/api/events` SSE 实时流，静态资源 `no-store`。
- **产物与视频流（`/api/media`）**：聚合各卡带 `.meta.json` 血缘索引，支持 HTTP `Range 206` 视频流播放与下载。
- **外挂仓与 AI 索引**：经 `/api/flows` 暴露主流程与虚线外挂仓，安全托管 `workbench` 资产与状态持久化；`GET /api/index` 一跳返回全部卡带、实例、告警与产物摘要。
- **运维与通知**：异常、预算告警/软停、金丝雀回滚或新产物落盘时走 `curl` QQ 邮箱 SMTPS 推送值班简报；开放燃料/预算/热更新/回滚 API 与 `ctl` 零锁操控。`ports/` 拆为 `entry` + `http_handler` + `ctl_cli`。
