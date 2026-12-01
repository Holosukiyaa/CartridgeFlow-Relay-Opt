# AI 科技日报视频卡带（`ai-daily-video`）

可重复使用的便携目录卡带包（`relay.package/1`），按 4 步确定流水线自动产出一条带真实配音与动效排版的 AI 科技日报视频：

1. `fetch_rss`：并发抓取真实 AI 科技新闻 RSS 源（TechCrunch AI、The Verge AI、HuggingFace Blog、OpenAI News、量子位、IT之家）。
2. `search_trends`：调用 DeepSeek 专用联网搜索 API（`web_search_20250305`，`CF_SEARCH_API_KEY` 仅限检索网络素材）补充近期热议焦点。
3. `write_script`：调用 OpenAI-Compatible 模型（如 `gpt-6.1-sol`）生成「真实报道 + 个人辣评」高活人感口播与分镜脚本。
4. `render_video`：使用 Windows 自带中文语音（`System.Speech`）逐段真实配音，加载可替换的 JSON 动效模板（`cyber-editorial` / `warm-magazine` / `flash-briefing`）渲染动态声波、缓动卡片与同步字幕，并通过 `ffmpeg` 剪辑合成 `.mp4` 视频、封面图与完整文稿。

> 安全说明：本卡带包内不包含任何 API Key，所有密钥与输出路径均由本机操作者在运行时通过显式 `pass_env` 授予。
