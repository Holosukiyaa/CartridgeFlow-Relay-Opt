# 长期实例守护台（R5b）

独立承载客户运行台「长期实例」与「内容优先产物舞台」的纯视图组件（专供 `B6` / `R5` 托管的无头 Web 看板使用），不持有 IPC，零业务硬编码：

- **首页产线房间墙与卡带库**：`renderDashboardRooms` 直接呈现各房间最新产出的封面缩略图、可读主标题（`extractRoundHeadline`）、限时倒计时（`formatRemainingCountdown`）、跨房间共享数据仓 24h 鲜活待播余粮与下游联动徽标，`renderFleetWorkspace` 输出顶栏行内实时小指标，`renderCardTemplateGrid` 提供紧凑建房入口。
- **内容优先产物主舞台（`renderRoundArtifactStage`）**：左侧窄轮次轨道（`renderPolicyAndMemory`）按轮次号 `#N` + 真实产出标题切换；右侧主舞台按 `runtime_resolve_media` 解析结果自动排布高清 `<video controls>` 播放器（自动挂封面 poster 与适配横竖屏比例）、可点灯箱大图的视觉图集、音频播放条、时间轴 `.srt` 字幕与 Markdown 文稿直读，以及折叠技术详情（步骤轨迹、人话参数与存证）。
- **克制极简的 AI 管家对话与提案**：`renderBriefingBanner`、`renderProposalCards`、`renderStewardChatStream`（内置 JSON 外壳兜底剥离）与 `renderEngineDriverList` 保持与设计台统一的暖纸气泡与轻量交互质感。
