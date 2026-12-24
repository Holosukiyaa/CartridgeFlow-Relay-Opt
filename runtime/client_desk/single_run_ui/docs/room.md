# 单次运行舞台（R5a）

专供 `R5`/`B6` 无头 Web 运行台复用的通用表单与进度纯视图组件，不持有 IPC，零业务硬编码，导出 6 项公开函数：

- **通用开放表单（`buildInputControls`、`isPreviewableInput`）**：按卡带公开视图（`inputs` + `input_meta` 中文选项标签与说明）动态生成控件，超 4 项自动折叠；识别 JSON/MD/剧本/`auto` 与槽位关联参数并附带只读预览入口。
- **场景预设与步骤条（`renderPresetBar`、`renderSteps`）**：展示预设胶囊并实时渲染执行步骤状态徽章。
- **路径识别与复制（`isFilePathValue`、`makeCopyButton`）**：识别产物文件路径并提供一键剪贴板复制按钮，兼容浏览器拼接与 CommonJS 导出。
