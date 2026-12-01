# 设计台前端总装（C3b）

专门承载作者设计台前端骨架、样式与状态编排，彻底把 Web UI 从 Rust 房间 `C3` 中抽离并清除全部原型死代码：

- **纯生产 IPC 通道（`ports/entry.js`）**：只对接真实 Tauri `desktop_request`（`catalog` / `inspect` / `author_validate_draft` / `author_export_package`），删除全部硬编码假卡带与离线假校验；宿主机未连接时给出清晰空态。
- **单一事实源交互**：左侧栏统一控制 `蓝图巡检 / 编排打包`，顶栏统一承担编排期动作（添加步骤 / 重置 / 校验 / 导出），移除重复按钮、死面包屑与过早耦合的运行台跳转。
- **FBP 子房装配**：纯草稿状态模型沉淀在 `code/impl.js`，通过 `ports/entry.js` 从大门调用 `C3b1 蓝图自由画布` 与 `C3b2 节点与边界检查器`。
