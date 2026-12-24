# 无头运行服务与通知（B6）

在无界面 Linux/Windows 服务器 7×24 托管运行台（零新增 Cargo 依赖），含 `serve-runtime` 守护服务与 `ctl` 命令行：

- **通用运行台托管**：复用 `R5` `ClientDesk` 托管嵌入式网页、`POST /api/desktop_request` 与带取消信号的 `/api/events` SSE 流；限流并发连接（64 并发 / 503 拒载）、有界请求头读取与 30s 写超时。
- **产物与受限媒体流**：`/api/media` 聚合 `.meta.json` 血缘，`/api/media/by-path` 经鉴权与目录白名单校验后提供 Range 206 流媒体，拦截敏感文件与源码。
- **外挂仓与热刷新**：热更新/回滚后动态刷新 `card_dirs` 与状态码（忙 409 / 错 400）；外挂仓状态加锁走 `B4` 原子替换；新闻库桥接带 30s 超时。
- **运维与通知**：事件监听抗滞后不中断，SMTP 失败重试 2 次并告警；`ctl` 完整支持调度/确认/已读/预算/发版操控。`ports/` 拆为 `entry` + `http_handler` + `ctl_cli`。
