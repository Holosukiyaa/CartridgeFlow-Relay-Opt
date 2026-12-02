# 设计台前端总装（C3b）

承载作者设计台 v8 三栏式暖纸编辑风前端骨架、样式与全量状态编排，串联自由画布、双渠道检查器、底部单步试跑台与外部 MCP 实时桥接：

- **纯生产 IPC 通道（`ports/entry.js`）**：唯一持有 Tauri `desktop_request`（`catalog` / `inspect` / `author_xray` / `author_agent_status` / `author_sync_draft` / `author_slot_upsert` / `author_validate_draft` / `author_export_package`），无硬编码原型假数据。
- **三渠道协同与实时可视化**：
  - 左侧 DSH 管家 + 外部 MCP 实时联动流（2.5 秒轮询 `C3c`，支持外部中转站大模型或本机规则执行，自动记录 Figma 风格分支快照并支持一键无损回滚）。
  - 顶栏提供直达项目切换、版本分支、`👁 运行台视角` WYSIWYG 镜像、`🎯 拾取发给 AI` 全局靶心拾取器、`打包导出` 与 `⚙` 双栏设置（持久化至本地存储）。
  - 中央装配 `C3b1` 画布（内嵌开放/锁死开关与连线 `✋ 干预口` 闸门）及可拖高的底部单步试跑台（支持渠道 C 试跑结果一键反哺写入永久规则）；右侧装配 `C3b2` 双渠道检查器。
- **FBP 子房边界**：纯状态、风格配方、干预口默认构造与分支快照算法沉淀在 `code/impl.js`，由 `ports/entry.js` 统一装配 `C3b1` 与 `C3b2`。
