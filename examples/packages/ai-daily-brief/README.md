# ai-daily-brief — 原创浅色报刊风 · 模块化动效库 AI 晨报卡带

面向严肃新闻资讯播报（克制、清晰、浅色报刊质感，非浮夸宣传片），内置 **13 个独立可验收动效模块**（`motion_lib/shots/*.mjs`）与 **实时视觉验收工作台**（`motion_lib/lab_server.mjs` + `studio.html`）：

- **动效库研收子流程**：启动 `node motion_lib/lab_server.mjs` 访问 `http://127.0.0.1:18425`，可逐一点击 13 个独立动效模块实时 60FPS 播放、拖拽时间轴、热切换三套浅/深报刊主题（`editorial-morning` / `studio-slate` / `night-desk`）、实时改 JSON 槽位字样，并打标「视觉验收通过 / 需微调」。
- **零差异共用代码**：浏览器实时预览工作台与无头 Chrome 24fps 出片器（`render_c2v.mjs`）复用**同一份** `motion_lib/` ES 模块，所见即所得。
- **反重复排片**：内置 `motion_lib/router.mjs`，按新闻素材类型匹配不同动效模块，确保一期 10 条新闻几乎 0 重复。
