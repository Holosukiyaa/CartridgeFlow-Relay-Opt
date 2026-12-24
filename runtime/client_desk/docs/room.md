# 客户运行台（R5）

面向业务使用者的通用卡带运行台组合房，运行期禁用 `inspect`，零业务硬编码，导出 `WINDOW_LABEL`、`embedded_web_asset`、`ClientDesk`：

- **双端承载**：桌面端（`cf-runtime`）直连 `ClientDesk`；Linux `B6` 无头服务托管 `embedded_web_asset`，下接 `R4` 与 `R5a`/`R5b`。
- **惰性回环流媒体与无头预览**：`RuntimeMediaServer` 仅在调用 `runtime_resolve_media` 时按需启动 `127.0.0.1:0` HTTP 206 服务；无头 HTTP 模式直连 B6 `/api/media/by-path` 并隐藏本地目录打开。
- **异步防阻塞与密钥回退**：素材仓读写与只读 SQLite 探测全部走 `spawn_blocking`；`runtime_env_save_keys` 在只读安装目录自动回退用户目录 `local.env` 并如实回传错误。
- **燃料与版本槽面板**：内置紧凑弹窗直连 `usage_overview`、`budget_update`、`card_releases_list`、`card_hot_reload`、`card_rollback_release`。
