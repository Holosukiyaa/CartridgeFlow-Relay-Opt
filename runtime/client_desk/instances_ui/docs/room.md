# 长期实例守护台（R5b）

专供 `B6`/`R5` 无头 Web 看板使用的纯视图组件，不持有 IPC，零业务硬编码：

- **首页产线墙与卡带库**：`renderDashboardRooms` 展示各房间最新产物封面、`extractRoundHeadline` 主标题、`formatRemainingCountdown` 倒计时、跨卡带共享仓 24h 鲜活余粮与下游联动徽标；`renderFleetWorkspace` 渲染顶栏行内实时指标；`renderCardTemplateGrid` 提供建房入口。
- **内容优先产物舞台（`renderRoundArtifactStage`）**：左侧 `renderPolicyAndMemory` 窄轮次轨道按 `#N` 与产出标题切换；右侧主舞台按 `runtime_resolve_media` 结果排布 `<video controls>`（带 poster 与横竖屏适配）、灯箱图集、音频条、`.srt` 字幕与 Markdown 直读，并折叠技术轨迹与存证详情。
- **AI 管家视图**：`renderBriefingBanner`、`renderProposalCards`、`renderStewardChatStream`（自动剥离 JSON 外壳）与 `renderEngineDriverList` 保持统一暖纸极简视觉。
