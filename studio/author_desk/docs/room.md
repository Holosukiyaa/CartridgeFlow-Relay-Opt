# 作者开发台（C3）

纯 Rust 侧作者桌面总控房间，下设三路独立子房协同工作：

- **后端编排与打包（`C3a 卡带编排与导出`）**：承接 `author_validate_draft` 与 `author_export_package`，串联 `C1` 规则校验与 `C2a` 便携包整包复验。
- **独立前端界面（`C3b 设计台前端总装` → `C3b1 蓝图自由画布` / `C3b2 节点与边界检查器`）**：以独立房间承载 Gray2/Gray3 暖纸编辑风设计台，纯生产 IPC 接入。
- **透视与外部代理控制（`C3c 设计台透视与代理控制`）**：承接 `author_xray / author_agent_status / author_slot_upsert / author_sync_draft`，把三档自由度源码透视与外部 AI Agent 的 MCP 控制实时同步到设计台。
