# AI 前沿 24h 情报与证据包采集卡带（`news-harvester`）

这套卡带面向 **AI / 开源 / 科技前沿** 24 小时长期运行，不只是抓 RSS 摘要，而是采用 **「轻采快筛 → 重扒证据包」** 四步流水线，把每件热点事件的**一手出处、相关高清原图与网页实拍截图、以及谁说了什么原话**全部沉淀进 `news.db` 与证据目录，供 `R5` 网页端审阅标星，并作为下一步 AI 日报视频卡带的真实素材底库。

## 四步流水线
1. `fetch_sources`（`slot: sources.json`）：按 L1 官方源（OpenAI / Google AI / HuggingFace Blog & Daily Papers / GitHub Trending / arXiv）、L2 社区源（Hacker News / Simon Willison）、L3 媒体源差异化节拍拉取，带 `ETag` 与失败指数退避。
2. `cluster_and_trace`（`locked`）：URL 规范化去重 + 72 小时实体相似度事件聚类 + 一手出处溯源，挑出 Top K（优先用户标星 `⭐ pinned`）。
3. `harvest_evidence`（`locked`）：仅对 Top K 深度拉取一手正文、提取文中直接引语、GitHub 仓库/Release 原话、Hacker News 一线评论原话、高清原图，并通过 Playwright / 本机 Chrome / Edge / Chromium 实拍 `1280×720` 页面截图（遇验证码/付费墙诚实跳过）。
4. `synthesize_dossier`（`vibe`）：配置了 `CF_LLM_*` 时批量 1 次调用 LLM 输出中文标题、核心看点与原话精译；未配置时自动降级保留原文，零阻断。

## 运行依赖（Windows 与 Debian 13 通用）
- Python 3.12+：`mcp`、`requests`、`beautifulsoup4`、`Pillow`
- 网页截图（自动降级）：优先 `playwright`（Chromium），其次自动发现本机 Chrome / Edge / Chromium，两者皆无时仅保存原文高清原图。
