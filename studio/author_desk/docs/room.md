# 作者开发台（C3）

纯 Rust 侧作者桌面总控与 IPC 路由房间（桌面主线由 `desktop/` `cf-author` 直连驱动），下设四路子房：

- **编排与生命周期（`C3a`）**：承接草稿校验、便携包导出、一句话建卡带骨架、安全删卡带（级联清理会话与检查点）及版本槽一键部署到运行台。
- **本机预览与资产仓（`code/`）**：按需启 `127.0.0.1:0` HTTP Range 206 服务，承接 `workbench`/防越界 `docs_vault`/`datastore`/共享 `media_vault`、音视频与会话媒体流、SQLite 读写及人工接力与 Downloads 快填。
- **透视与外部代理（`C3c`）**：承接 X-Ray、策略预设、插槽写入、源码只读与 10 工具 `author-mcp` 桥接。
- **试跑实验室（`C3d`）**：承接单步/级联/预设裁枝试跑、对比、批注与转正，与 `R3a` 物理隔离。
- **代理会话宿主（`C3e`）**：承接驱动管理、时间点检查点还原（同步刷新 `author.json` 摘要防 `card.changed`）、斜杠命令与实时事件流，关窗有界清子进程。`ports/` 拆为 `entry` + `ops_vaults`/`ops_trials`/`ops_agent`。
