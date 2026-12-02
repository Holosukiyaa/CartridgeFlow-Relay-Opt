# 蓝图自由画布（C3b1）

负责设计台中央暖纸无限画布的几何排布、节点原地展开、动态端口贝塞尔连线与鼠标交互，不触碰任何 Tauri IPC 或卡带持久化状态：

- **节点原地展开（In-Node Expand）**：每张 `work-card` 支持点击「展开详情 ▾」或双击直接在无限画布内展开（宽 `388px`，展开内容由 `C3b` 注入 `onRenderExpanded` 渲染），展开/收起时自动按节点实际宽度重算连线端口；展开区内部滚动不误触发画布缩放、表单操作不误触发节点拖拽。
- **纯算法可测**：`computeAutoLayout` 与 `computeEdgeGeometry` 不依赖 DOM，自动按拓扑列排布节点并对同行跨步连线自动向上起拱，避免遮挡中间卡片。
- **单一视图状态机**：维护 `scale / tx / ty / positions / selectedId / expandedIds`，支持空白拖拽平移、滚轮居中缩放、节点微调、`focusStep` 居中展开与空态居中提示。
