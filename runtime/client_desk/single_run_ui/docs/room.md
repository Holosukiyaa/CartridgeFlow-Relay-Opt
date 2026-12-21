# 单次运行舞台（R5a）

独立承载客户运行台「单次运行」的纯视图组件（专供 `B6` / `R5` 托管的无头 Web 看板使用），不持有 IPC，零业务硬编码：

- **全人话参数、场景预设与原料预览入口**：读取 `catalog` 下发的 `input_meta`（中文 `choice_labels` + `description`）、`presets`（`renderPresetBar`）与 `attached_vaults`（`renderVaultStrip`），凡涉及 JSON/MD/剧本/`auto` 或槽位关联文件参数均自动在输入框旁附带「查看文件内容 / 查看库存」按钮，彻底消灭代号与文件名盲盒。
- **实线主干 + 虚线松管外挂仓拓扑（`renderFlowTopology`）**：按卡带公开步骤与 `slots.json.attached_vaults` 渲染主流程实线执行节点与下方虚线垂挂的无生命周期松管仓卡片（`workbench` / `datastore` / `docs_vault`）。
- **投产页与结果页分离**：投产页专注预设与参数配置（超 4 项自动折叠次要参数），顶部提供「上次试跑参数 ⇒ 对应结果」对照引导卡；结果页展示人话参数配方、实时步骤推进、结构化字段回执与本地存证路径复制。
- **左侧索引栏**：展示全部授权卡带与历史试跑索引（带状态徽章与摘要），点选直接进入对应结果页。
