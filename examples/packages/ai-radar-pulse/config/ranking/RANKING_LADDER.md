# 大众关注度与新闻价值排序权重仓（第二道机制 · Gemini Decision 2）

> 本仓库挂载于 **`03 · 关注度与价值排序台`**。所有冲过第一道「24h + 红线门」的鲜活真新闻，在这里由 `Gemini Decision 2` 按**大众认知度 × 新闻含金量**一次性排出**待播优先级总榜**，确保**大家最关心的巨头与核心人物大动作永远排在最前面先抓、先拍证据、先入库**！

---

## 双维度校准评分梯度（0～100 综合热度分）

### 维度一：大众认知度与主体分量（权重 `58%`）
- **L3 国民顶流巨头 / 领军人物（最高优）**：  
  `OpenAI / ChatGPT`、`Google / Gemini / DeepMind`、`Anthropic / Claude`、`DeepSeek`、`NVIDIA / 黄仁勋`、`Apple`、`Meta / Llama`、`xAI / 马斯克`、`Microsoft`、`阿里 Qwen / 字节`、`Sam Altman`、`Andrej Karpathy` 等广为人知的标杆主体。
- **L2 科技圈知名标杆**：  
  `HuggingFace`、`Cursor`、`comma.ai`、斯坦福/MIT 等名校重磅调查、知名学者与联创一手表态（Ethan Mollick / Simon Willison / Thomas Wolf 等）、现象级开源底座正式大版本。
- **L1 垂直技术圈关注**：  
  特定编程语言/工程生态（Go / Rust / Linux / 数据库 / 编译器）的重要官方动态或前沿论文。
- **L0 陌生冷门主体**：  
  缺乏公众认知度的无名个人仓库（即使过了红线，也只能排在巨头与知名动态之后）。

### 维度二：新闻冲击力与实质增量（权重 `42%`）
- **L3 头条级重磅首发 / 重大突破**：旗舰新模型上线、颠覆性基准跑分、重大安全漏洞或监管大事件。
- **L2 高价值硬核好料**：有一手实测/调查数据支撑、反常识真相揭秘（如固件作弊）、或大佬高信息量一手论断。
- **L1 常规有价值进展**：清晰的功能发布或扎实的一线工程踩坑复盘。
- **L0 增量微弱**：平淡无奇的常规记录。

---

## 为什么这套排序能彻底解决「小仓库霸榜」？
以前靠「关键词命中个数 + Star 数」排序时，一个简介里堆满 `AI, Agent, MCP, DeepSeek, Claude, Rust` 六个热词的 100 星个人小项目，得分反而会压过标题只有短短几个字的 **《OpenAI 用 GPT-6 评估 NGINX 漏洞》** 或 **《Google 发布 Gemini Decision 2》**。  
现在由 `Gemini Decision 2` 直接评估**主体国民度（`public_prominence`）+ 事件含金量（`news_substance`）**，OpenAI / Google / Anthropic / DeepSeek 等真正受关注的大新闻稳稳排在榜首第一顺位！
