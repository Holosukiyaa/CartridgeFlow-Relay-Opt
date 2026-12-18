# 卡带实时进度与管家交接单（life-dungeon-drama）

> 更新时间：2026-12-15 · 本文件由主线协同自动沉淀并注入 CF 作者台管家上下文，管家每次启动可直接接棒推进。

## 一、已完成的核心基建与实测验通清单
1. **已按 CF 房间制重构为 4 间独立代码房 + 7 颗原子步骤 + 3 个画布可见外挂仓（零黑盒）**：
   - **代码分房**：`server.py` 降为薄路由，核心业务拆入 `rooms/common.py`、`rooms/room01_script.py`（选蓝图→按Skill写六幕→5大铁律质检门）、`rooms/room02_visual.py`（锁定主角定妆→参考图批量画分镜）、`rooms/room03_audio.py`（纯文本 Charon 男中音+分幕BGM/第5幕硬静音）、`rooms/room04_render.py`（动态运镜+25句同步字幕+1080p成片）。
   - **画布 3 个直接可点开的外挂仓**：`📋 12 集爆款选题与样板仓`（`skill/topics_studio.html`）、`📚 人生副本 Skill 规则仓`（`skill/skill_studio.html`）、`📦 角色与温情道具共享仓`（`../../vaults/life-dungeon-cast`）。
   - **内置完整工作区 Skill**：`skill/SKILL.md`、`skill/references/style-bible.md`、`skill/references/topic-bank.md`、`skill/examples/ep01-civil-exam-poser.md` 与 `skill/skill_manifest.json` 已全部收编进卡带目录，并注册到 `slots.json`。
   - **内置 API 模型配置文件**：`api_config.json` 已声明全套 Gemini 顶配媒体模型与 `X-goog-api-key` 鉴权方式（密钥从 Windows 用户环境变量 `GEMINI_API_KEY` 动态读取，零硬编码），`bindings.json` 的 `timeout_ms` 已提升至平台上限 `300000`（5 分钟）。
   - **本地全能制片 MCP 已自动挂载给管家**：`gemini-media-studio`（6 工具：`gemini_studio_status` / `gemini_generate_image` / `gemini_generate_video` / `gemini_text_to_speech` / `gemini_generate_music` / `gemini_transcribe_media`）。
2. **计费与模型实测全部 `HTTP 200 OK`**：
   - 用户已开通 Google AI Ultra 20x 每月赠金（**HK$783.73 ≈ $100 美元/月**，有效期至 `2027-12-15`，自动充值已关闭），并已切换至付费项目 API Key。
   - **实测已畅通模型**：
     - `gemini-nano-banana-3`（主力 9:16 国漫分镜生图，约 `$0.034/张`，支持传参考图强锁脸）
     - `gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts`（`Charon` 冷静男中音，**注意必须仅传纯正文台词，禁止把风格提示词拼入朗读文本，已修复并自动裁切首尾静音**）
     - `lyria-3.5`（原生 AI 配乐，固定 `$0.08/首` MP3）
     - `gemini-flash-latest`（按内置 Skill 写全新自定义梗概剧本）
     - `gemini-omni-1.2-flash`（原生音画同步生视频，约 `$0.07~$0.10/秒`）

## 二、首集完整全自动成片已验收交付（EP.01《考公摆拍上岸哥》）
- **流程实跑结果**：4 步全自动一次跑通，零报错、零人工介入：
  1. **Step 1 (`script_and_gate`)**：9 镜六幕精华版，五大铁律 5/5 全绿，现实颗粒度 **`4.41 / 百字`**，0 命中反说教黑名单。
  2. **Step 2 (`generate_panels`)**：`gemini-nano-banana-3` 10/10 一次 `200 OK`（1 张主角与旧不锈钢双层保温饭盒定妆锚点图 + 9 镜锁脸分镜，所有镜次均已写入本地哈希缓存 `out/panels_cache/` 防重复扣费）。
  3. **Step 3 (`produce_audio`)**：`gemini-3.8-flash-tts` 9/9 `200 OK`（`Charon` 冷静男中音）+ 48kHz 立体声分幕情绪 BGM（第 5 幕查分 `35.5 / 41.0` 瞬间硬切彻底静音 + 第 6 幕孤独钢琴 + 微信叮）。
  4. **Step 4 (`render_video`)**：24fps Ken Burns 运镜 + 按标点拆分的 **25 句逐句同步双行字幕**（无截断），输出 `1080×1920 (9:16)`、`120.58 秒`、`11.64 MB` 成片。
- **关键成品路径**：
  - 成片视频：`C:\Users\Holo\WorkSpace\_gemini_studio_out\EP01_考公摆拍上岸哥\EP01_考公摆拍上岸哥_成片1080p.mp4`
  - 9 镜接触表：`C:\Users\Holo\WorkSpace\_gemini_studio_out\EP01_考公摆拍上岸哥\EP01_9镜分镜接触表.png`
  - 共享角色仓锚点：`../../vaults/life-dungeon-cast/assets/cast_ep01_civil_exam.png`
- **已花预算**：今日验活 + 首集完整出片总计约 `$0.49`（≈ HK$3.8），本月赠金还剩约 `HK$780`。

## 三、管家可直接承接的下一步工作
1. **继续微调 EP.01**：支持调整单镜台词/停顿/运镜、把 EP.01 从 9 镜升级为完整 **16 镜 3 分钟版**（前 9 镜自动命中缓存免重复生图），或为高潮镜接入 `gemini-omni-1.2-flash` 动态视频镜头 / `lyria-3.5` 氛围配乐。
2. **量产下一集**：选题库已内置 12 集爆款（如 `ep02_fake_socialite`《精致穷伪名媛》、`ep03_coffee_shop`《咖啡店创业哥》等），也可直接根据用户一句话 `custom_premise` 调用内置 `skill/SKILL.md` + `gemini-flash-latest` 现写新剧本并一键出片。
3. **修改任何代码/槽位后**：严格遵守 CF 铁律，立即执行 `cf_step_trial` 实跑验真，让设计台底栏直接呈现可播放的真实画面与视频。
