# 长期实例守护台（R5b）

专供 `B6`/`R5` 无头 Web 看板使用的长期实例纯视图组件，不持有 IPC，零业务硬编码，导出 16 项公开函数：

- **首页产线墙与卡带库**：`renderDashboardRooms`、`renderDashboardDeliverables`、`renderCardTemplateGrid` 与 `renderFleetWorkspace` 展示封面缩略图、`extractRoundHeadline` 主标题、限时倒计时、共享数据仓 24h 余粮与下游联动徽标。
- **内容优先产物舞台**：`renderPolicyAndMemory` 渲染左侧轮次轨道、策略分工与日志；`renderRoundArtifactStage` 按解析结果展示视频、灯箱图集、音频、`.srt` 字幕与 Markdown 文稿。
- **AI 管家视图**：`renderStewardChips`、`renderBriefingBanner`、`renderProposalCards`、`renderStewardChatStream` 与 `renderEngineDriverList` 保持统一暖纸风格。
