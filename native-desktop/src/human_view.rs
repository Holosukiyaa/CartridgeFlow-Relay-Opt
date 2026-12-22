//! 人类可读视图渲染器（零原始 JSON / 零英文开发黑话）：
//! 1. 将任意结构化 JSON 配置文件（猎场词库、红线规则、排序量表、定点收件箱、信源配置等）自动转译为清晰可读的中文卡片/标签/指标；
//! 2. 自动解析试跑结果与关联磁盘产物（raw_pool_cache.json / redline_survivors.json / .md 施工单 / .srt 字幕等），提取人类一眼能看懂的结论、指标、作品卡片与文稿。

use crate::author_app::state::extract_primary_step_output;
use crate::runtime_app::state::format_duration_ms;
use crate::theme::{CfPalette, c};
use crate::ui_kit::left_bar;
use crate::widgets::lucide_icon;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, ParentElement, SharedString, Styled, div, px};
use serde_json::{Map, Value};
use std::path::Path;

/// 英文/下划线技术字段名 → 自然中文标签字典。
pub fn human_key_label(key: &str) -> String {
    let k = key.trim();
    match k {
        "track_profile" => "拆解猎场",
        "vip_urls" => "指定作品链接",
        "focus_keywords" => "题材母题偏好",
        "max_age_hours" => "作品时间范围",
        "min_kernel_score" => "入选最低评分",
        "forge_engine" => "逆向分析引擎",
        "total_fetched" => "捕获作品总数",
        "vip_count" => "指定作品数",
        "bilibili_works" => "B站爆款作品",
        "youtube_works" => "YouTube 作品",
        "vip_manual" => "手动指定作品",
        "source_breakdown" => "来源分布",
        "elapsed_sec" => "执行耗时",
        "render_sec" => "渲染耗时",
        "duration_sec" => "总时长",
        "headline" => "核心结论",
        "summary" => "本步摘要",
        "title" | "zh_title" | "seed_title" | "raw_title" => "作品标题",
        "author" => "创作者",
        "views" => "播放量",
        "likes" => "点赞数",
        "favorites" => "收藏数",
        "comments" => "评论数",
        "outlier_ratio" => "爆款倍率",
        "redline_prob" => "过审把握度",
        "score" | "kernel_score" => "综合评分",
        "snippet" => "内容简介",
        "url" | "origin_url" | "canon_url" => "原作品链接",
        "track_name" => "所属猎场",
        "source_name" => "来源渠道",
        "tracks" => "捕猎赛道清单",
        "rules" | "redlines_human_list" => "核心红线规则",
        "hard_block_keywords" => "一票否决拦截词",
        "weights" => "综合评分权重",
        "track_priority_weights" => "各猎场优先权重",
        "hook_question" => "选题吸引力评分标准",
        "transfer_question" => "复刻适配度评分标准",
        "pass_probability_threshold" => "初筛通过门槛",
        "visual_screenshot_threshold" => "画面校验门槛",
        "redline_instructions" => "AI 初筛判定准则",
        "visual_redline_instructions" => "画面校验准则",
        "bilibili_queries" => "B站定向搜索词",
        "youtube_queries" => "YouTube 搜索词",
        "tech_stack_hint" => "推荐复刻方案",
        "priority_rank" => "优先级排序",
        "track_weight" => "赛道权重",
        "benchmark_sites" => "对标官网清单",
        "items" => "清单条目",
        "survivors" => "过审候选作品",
        "candidates" => "候选作品",
        "results" => "产出结果",
        "chapters" | "chapters_preview" => "章节时间轴",
        "chapters_summary" => "章节导览",
        "voice_summary" => "配音与时间轴",
        "voice_label" => "配音音色",
        "ledger_status" => "入库记录",
        "remaining_unbroadcast" => "库内余粮",
        "episode_tag" => "期次标签",
        "slide_count" => "分镜页数",
        "modules_used" => "使用动效",
        "topic_hook_power" => "高概念选题杀伤力",
        "c2v_craft_replicability" => "画面做法可复刻度",
        "traffic_scale_bonus_max" => "高播放量级加分上限",
        "focus_keyword_bonus_per_hit" => "命中偏好词单次加分",
        "c2v_sim_science" => "模拟推演与硬核科普",
        "c2v_money_mechanism" => "商业搞钱与资金图解",
        "series_life_dungeon" => "人生副本强设定剧",
        "c2v_psych_fable" => "心理学视觉寓言",
        "ai_gen_video_flow" => "AI 生成视频与脑洞微电影",
        "ui_craft_light_desktop" => "大厂浅色官网与 UI 规范",
        "vps_probe" => "海外代理采集节点",
        "local_tunnel_url" => "本地隧道地址",
        "engine" => "判定引擎",
        "note" | "description" => "使用说明",
        "instructions" => "评判说明",
        "criteria" => "分档评判标准",
        "opening_hook" => "开场黄金钩子",
        "core_mechanism" => "核心爆款机制",
        "twist_payoff" => "高潮反转与爽点",
        "hook_formula" => "选题钩子公式",
        "recommended_pipeline" => "推荐复刻路线",
        "top_comment_insight" => "高赞热评洞察",
        "ready_input_prompt" => "可直接开拍的脚本提示词",
        "slot_chain" => "全片幕次结构",
        "feedstock_summary" => "复刻施工单摘要",
        "total_archived" => "累计入库储备",
        "kept_count" => "保留数量",
        "dropped_count" => "剔除数量",
        "passed" => "通过数量",
        "rejected" => "淘汰数量",
        "status" => "状态",
        "reason" => "判定原因",
        "enabled" => "是否启用",
        "pick_mode" => "提料防重模式",
        "aspect_ratio" => "画面比例",
        "story_count" => "每期条数",
        "editorial_style" => "播报风格",
        "voice" => "配音声音",
        "theme" => "画面主题",
        _ => {
            if k.ends_with("_path") || k.ends_with("_file") {
                return "关联产物文件".into();
            }
            if k.ends_with("_count") {
                return "数量统计".into();
            }
            if k.ends_with("_sec") {
                return "耗时（秒）".into();
            }
            if k.ends_with("_score") {
                return "综合得分".into();
            }
            // 将未知 snake_case 柔化为空格分隔，避免生硬代码感
            return k.replace('_', " ");
        }
    }
    .to_owned()
}

/// 将枚举/常见技术值翻译为自然中文。
pub fn human_scalar_value(key: &str, raw: &str, input_meta: Option<&Map<String, Value>>) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "自动默认".into();
    }
    if let Some(cl) = input_meta
        .and_then(|m| m.get(key))
        .and_then(|im| im["choice_labels"][s].as_str())
    {
        return cl.trim().to_owned();
    }
    match s {
        "auto" => "自动从爆款池按序挑未拆作品".into(),
        "all_classic" => "不限时间 · 优先抓百万播放经典神作".into(),
        "true" => "已开启".into(),
        "false" => "未开启".into(),
        "all_4_priority" => "五大作品猎场全开".into(),
        "ai_gen_video_flow" => "猎场1 · AI生成视频爆款与脑洞微电影".into(),
        "c2v_only" => "纯 Code-to-Video 动画专场".into(),
        "c2v_sim_science" => "猎场2 · C2V 博弈模拟与原理解剖".into(),
        "c2v_money_mechanism" => "猎场3 · C2V 商业搞钱与资本图解".into(),
        "series_life_dungeon" => "猎场4 · 人生副本与职场闯关爆款".into(),
        "c2v_psych_fable" => "猎场5 · 心理学效应与认知陷阱寓言".into(),
        "ui_craft_light_desktop" => "猎场6 · 大厂浅色官网与 UI 规范逆向".into(),
        "vip_inbox_only" => "仅拆解指定的爆款作品链接".into(),
        "vt_deepseek_gemini" => "VT 赠金双核优选（DeepSeek + Gemini）".into(),
        "vt_gemini_only" => "Vertex AI Gemini 多模态看分镜".into(),
        "local_deepseek_gemini" => "本机直连接口".into(),
        "gemini-decision-2" => "智能快筛决策引擎".into(),
        _ => s.to_owned(),
    }
}

pub fn format_cn_count(n: u64) -> String {
    if n >= 100_000_000 {
        format!("{:.1} 亿", n as f64 / 100_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1} 万", n as f64 / 10_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_duration_sec(sec: f64) -> String {
    let total = sec.round().max(0.0) as u64;
    let m = total / 60;
    let s = total % 60;
    if m >= 60 {
        format!("{}:{:02}:{:02}", m / 60, m % 60, s)
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[derive(Debug, Clone)]
pub struct HumanResultItem {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub author: String,
    pub metrics: Vec<String>,
    pub url: String,
    pub highlight: bool,
}

#[derive(Debug, Clone)]
pub struct HumanTrialDoc {
    pub label: String,
    pub path: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct HumanTrialResult {
    pub ok: bool,
    pub headline: String,
    pub kpis: Vec<(String, String, &'static str)>,
    pub key_facts: Vec<(String, String)>,
    pub items_title: String,
    pub items: Vec<HumanResultItem>,
    pub docs: Vec<HumanTrialDoc>,
    pub error_plain: String,
}

fn looks_like_file_path(s: &str) -> bool {
    let t = s.trim();
    t.len() > 4
        && ((t.as_bytes().get(1) == Some(&b':')
            && (t.contains('\\') || t.contains('/')))
            || t.starts_with('/')
            || t.ends_with(".json")
            || t.ends_with(".jsonl")
            || t.ends_with(".md")
            || t.ends_with(".png")
            || t.ends_with(".mp4")
            || t.ends_with(".wav")
            || t.ends_with(".srt"))
}

fn parse_item_card(item: &Value) -> Option<HumanResultItem> {
    if let Some(s) = item.as_str() {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        return Some(HumanResultItem {
            title: t.to_owned(),
            subtitle: String::new(),
            badge: String::new(),
            author: String::new(),
            metrics: Vec::new(),
            url: String::new(),
            highlight: false,
        });
    }
    let obj = item.as_object()?;
    let title = obj
        .get("zh_title")
        .or_else(|| obj.get("title"))
        .or_else(|| obj.get("seed_title"))
        .or_else(|| obj.get("label"))
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("shot_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)?;

    let subtitle = obj
        .get("snippet")
        .or_else(|| obj.get("summary"))
        .or_else(|| obj.get("opening_hook"))
        .or_else(|| obj.get("speech"))
        .or_else(|| obj.get("reason"))
        .or_else(|| obj.get("description"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();

    let badge = obj
        .get("track_name")
        .or_else(|| obj.get("source_name"))
        .or_else(|| obj.get("timecode"))
        .or_else(|| obj.get("category"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();

    let author = obj
        .get("author")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();

    let url = obj
        .get("url")
        .or_else(|| obj.get("origin_url"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();

    let mut metrics = Vec::new();
    if let Some(v) = obj.get("views").and_then(Value::as_u64).filter(|&v| v > 0) {
        metrics.push(format!("播放 {}", format_cn_count(v)));
    }
    if let Some(v) = obj.get("likes").and_then(Value::as_u64).filter(|&v| v > 0) {
        metrics.push(format!("点赞 {}", format_cn_count(v)));
    }
    if let Some(v) = obj.get("favorites").and_then(Value::as_u64).filter(|&v| v > 0) {
        metrics.push(format!("收藏 {}", format_cn_count(v)));
    }
    if let Some(v) = obj.get("outlier_ratio").and_then(Value::as_f64).filter(|&v| v > 0.0) {
        metrics.push(format!("爆款倍率 {v:.1}×"));
    }
    if let Some(v) = obj.get("duration_sec").and_then(Value::as_f64).filter(|&v| v > 0.0) {
        metrics.push(format!("时长 {}", format_duration_sec(v)));
    }
    if let Some(v) = obj.get("redline_prob").and_then(Value::as_f64) {
        metrics.push(format!("过审把握 {:.0}%", (v * 100.0).clamp(0.0, 100.0)));
    }
    if let Some(v) = obj
        .get("kernel_score")
        .or_else(|| obj.get("score"))
        .and_then(Value::as_f64)
    {
        metrics.push(format!("复刻分 {v:.1}"));
    }
    if let (Some(k), Some(d)) = (
        obj.get("kept_count")
            .and_then(Value::as_u64)
            .or_else(|| obj.get("kept").and_then(Value::as_array).map(|a| a.len() as u64)),
        obj.get("dropped_count")
            .and_then(Value::as_u64)
            .or_else(|| obj.get("dropped").and_then(Value::as_array).map(|a| a.len() as u64)),
    ) {
        metrics.push(format!("保留 {k} 条"));
        metrics.push(format!("剔除 {d} 条"));
    }
    if let (Some(a), Some(b)) = (
        obj.get("start_sec").and_then(Value::as_f64),
        obj.get("end_sec").and_then(Value::as_f64),
    ) {
        metrics.push(format!("{} ~ {}", format_duration_sec(a), format_duration_sec(b)));
    }

    let highlight = obj.get("is_vip").and_then(Value::as_bool).unwrap_or(false)
        || obj.get("redline_prob").and_then(Value::as_f64).is_some_and(|v| v >= 0.85)
        || obj.get("views").and_then(Value::as_u64).is_some_and(|v| v >= 500_000);

    Some(HumanResultItem {
        title,
        subtitle,
        badge,
        author,
        metrics,
        url,
        highlight,
    })
}

fn load_items_from_linked_json(path_str: &str) -> Option<(String, Vec<HumanResultItem>)> {
    let p = Path::new(path_str);
    if !p.is_file() {
        return None;
    }
    let meta = std::fs::metadata(p).ok()?;
    if meta.len() > 2 * 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(p).ok()?;
    let lower = path_str.to_ascii_lowercase();
    if lower.ends_with(".jsonl") {
        let mut items = Vec::new();
        for line in text.lines().rev().take(24) {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                if let Some(it) = parse_item_card(&v) {
                    items.push(it);
                }
            }
        }
        if !items.is_empty() {
            return Some(("最新入队作品清单".into(), items));
        }
        return None;
    }
    let parsed: Value = serde_json::from_str(&text).ok()?;
    for (arr_key, title) in [
        ("items", "捕获到的候选作品"),
        ("survivors", "通过初筛的候选作品"),
        ("ranked", "按复刻价值排序结果"),
        ("candidates", "候选作品清单"),
        ("results", "处理结果明细"),
        ("records", "记录明细"),
    ] {
        if let Some(arr) = parsed.get(arr_key).and_then(Value::as_array) {
            let cards: Vec<HumanResultItem> = arr.iter().take(40).filter_map(parse_item_card).collect();
            if !cards.is_empty() {
                return Some((title.to_owned(), cards));
            }
        }
    }
    if let Some(arr) = parsed.as_array() {
        let cards: Vec<HumanResultItem> = arr.iter().take(40).filter_map(parse_item_card).collect();
        if !cards.is_empty() {
            return Some(("输出条目清单".into(), cards));
        }
    }
    None
}

/// 从任意试跑记录中提取纯人类可读的结果对象（零原始 JSON，自动追踪磁盘上的缓存产物与 Markdown 文稿）。
pub fn extract_human_trial_result(
    trial: &Value,
    visuals_len: usize,
    input_meta: Option<&Map<String, Value>>,
) -> HumanTrialResult {
    let ok = trial["ok"].as_bool().unwrap_or_else(|| {
        trial["error"].is_null()
            && trial["error_message"]
                .as_str()
                .map(str::is_empty)
                .unwrap_or(true)
    });
    let err_msg = trial["error_message"]
        .as_str()
        .or_else(|| trial["error"]["message"].as_str())
        .or_else(|| trial["error"].as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let dur_ms = trial["elapsed_ms"]
        .as_u64()
        .or_else(|| trial["duration_ms"].as_u64());
    let dur_str = dur_ms.map(format_duration_ms).unwrap_or_else(|| "—".into());

    let primary = extract_primary_step_output(trial).unwrap_or(trial);
    let mut headline = primary
        .get("headline")
        .or_else(|| primary.get("voice_summary"))
        .or_else(|| primary.get("title"))
        .or_else(|| primary.get("summary"))
        .or_else(|| primary.get("ledger_status"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_default();

    let mut items_title = String::new();
    let mut items: Vec<HumanResultItem> = Vec::new();
    let mut docs: Vec<HumanTrialDoc> = Vec::new();
    let mut key_facts: Vec<(String, String)> = Vec::new();
    let mut primary_metric: Option<(String, String)> = None;

    if let Some(obj) = primary.as_object() {
        // 1. 优先从内联数组提取人类可读卡片
        for (arr_k, title) in [
            ("survivors", "通过初筛的作品"),
            ("ranked", "排榜结果"),
            ("items", "本步产出清单"),
            ("candidates", "候选作品清单"),
            ("chapters", "章节时间轴"),
            ("tracks", "分镜与配音文稿"),
            ("chapters_preview", "章节导览"),
            ("results", "执行明细"),
        ] {
            if items.is_empty() {
                if let Some(arr) = obj.get(arr_k).and_then(Value::as_array) {
                    let parsed: Vec<HumanResultItem> =
                        arr.iter().take(40).filter_map(parse_item_card).collect();
                    if !parsed.is_empty() {
                        items_title = title.to_owned();
                        items = parsed;
                    }
                }
            }
        }

        // 2. 自动读取 data_trace.stages 漏斗阶段（若尚未拿到更细的成品条目）
        if items.is_empty() {
            if let Some(stages) = primary
                .get("data_trace")
                .or_else(|| trial.get("data_trace"))
                .and_then(|d| d["stages"].as_array().or_else(|| d.as_array()))
            {
                let parsed: Vec<HumanResultItem> = stages.iter().filter_map(parse_item_card).collect();
                if !parsed.is_empty() {
                    items_title = "筛选漏斗明细".into();
                    items = parsed;
                }
            }
        }

        // 3. 自动追踪输出字段中指向磁盘的 .json/.jsonl 产物文件（例如 pool_cache_path -> raw_pool_cache.json）
        //    以及 .md / .srt 完整文稿！
        for (k, v) in obj {
            let Some(s) = v.as_str().map(str::trim) else {
                continue;
            };
            let low = s.to_ascii_lowercase();
            if items.is_empty() && (low.ends_with(".json") || low.ends_with(".jsonl")) {
                if let Some((t, loaded)) = load_items_from_linked_json(s) {
                    items_title = t;
                    items = loaded;
                }
            } else if (low.ends_with(".md") || low.ends_with(".srt")) && Path::new(s).is_file() {
                if let Ok(meta) = std::fs::metadata(s) {
                    if meta.len() < 512 * 1024 {
                        if let Ok(body) = std::fs::read_to_string(s) {
                            if !body.trim().is_empty() {
                                docs.push(HumanTrialDoc {
                                    label: human_key_label(k),
                                    path: s.to_owned(),
                                    body,
                                });
                            }
                        }
                    }
                }
            }
        }

        // 4. 提取简洁的中文核心指标与事实（自动跳过文件路径、原始哈希、长 JSON 等开发噪音）
        for (k, v) in obj {
            if matches!(
                k.as_str(),
                "headline"
                    | "voice_summary"
                    | "annotations"
                    | "raw_html"
                    | "base64"
                    | "data_trace"
                    | "items"
                    | "survivors"
                    | "candidates"
                    | "tracks"
                    | "chapters"
                    | "chapters_preview"
                    | "elapsed_sec"
            ) || k.ends_with("_path")
                || k.ends_with("_file")
                || k.ends_with("_digest")
            {
                continue;
            }
            let lbl = human_key_label(k);
            match v {
                Value::String(s) => {
                    if looks_like_file_path(s) || s.trim().is_empty() {
                        continue;
                    }
                    let nice = human_scalar_value(k, s, input_meta);
                    key_facts.push((lbl, nice));
                }
                Value::Number(n) => {
                    let is_zero = n.as_u64() == Some(0) || n.as_f64() == Some(0.0);
                    let nice = if k == "duration_sec" || k == "render_sec" {
                        format_duration_sec(n.as_f64().unwrap_or(0.0))
                    } else if let Some(u) = n.as_u64() {
                        format!("{u} 项")
                    } else if let Some(f) = n.as_f64() {
                        format!("{f:.1}")
                    } else {
                        n.to_string()
                    };
                    let is_top_kpi = matches!(
                        k.as_str(),
                        "total_fetched" | "total" | "survivors_count" | "passed" | "kernel_score" | "score" | "slide_count"
                    );
                    if !is_zero && (is_top_kpi || (primary_metric.is_none() && (k.contains("total") || k.contains("count") || k.contains("score")))) {
                        primary_metric = Some((lbl.clone(), nice.clone()));
                    }
                    if !is_zero || k != "vip_count" {
                        key_facts.push((lbl, nice));
                    }
                }
                Value::Bool(b) => {
                    key_facts.push((lbl, if *b { "是".into() } else { "否".into() }));
                }
                Value::Object(sub) => {
                    // 展开来源分布之类的小字典（如 bilibili_works: 18 / youtube_works: 20）
                    let parts: Vec<String> = sub
                        .iter()
                        .filter_map(|(sk, sv)| match sv {
                            Value::Number(n) if n.as_u64().unwrap_or(0) > 0 => {
                                Some(format!("{} {}", human_key_label(sk), n))
                            }
                            Value::String(ss) if !ss.trim().is_empty() && !looks_like_file_path(ss) => {
                                Some(format!("{}：{}", human_key_label(sk), ss.trim()))
                            }
                            _ => None,
                        })
                        .collect();
                    if !parts.is_empty() {
                        key_facts.push((lbl, parts.join(" · ")));
                    }
                }
                _ => {}
            }
        }
    }

    if headline.is_empty() {
        headline = if !ok {
            if err_msg.is_empty() {
                "这一步执行时遇到异常，可以让 AI 直接帮你排查修复。".into()
            } else {
                format!("执行未通过：{err_msg}")
            }
        } else if !items.is_empty() {
            format!("本步运行完成，已产出 {} 条可供检阅的结果。", items.len())
        } else if visuals_len > 0 {
            format!("本步运行完成，已生成 {visuals_len} 张实拍/预览画面。")
        } else if !docs.is_empty() {
            format!("本步运行完成，已生成 {} 份完整可读文稿。", docs.len())
        } else {
            "本步已顺利跑通。".into()
        };
    }

    let mut kpis = vec![
        (
            "执行结论".into(),
            if ok { "顺利完成".into() } else { "需要排查".into() },
            if ok { "ok" } else { "err" },
        ),
        ("执行耗时".into(), dur_str, "normal"),
    ];
    if let Some((mk, mv)) = primary_metric {
        kpis.push((mk, mv, "ok"));
    } else if !items.is_empty() {
        kpis.push(("结果条目".into(), format!("{} 条", items.len()), "ok"));
    } else if visuals_len > 0 {
        kpis.push(("成品画面".into(), format!("{visuals_len} 张"), "ok"));
    } else if !docs.is_empty() {
        kpis.push(("生成文稿".into(), format!("{} 份", docs.len()), "ok"));
    } else {
        kpis.push(("核心产出".into(), format!("{} 项", key_facts.len()), "normal"));
    }
    if visuals_len > 0 && kpis.len() < 4 {
        kpis.push(("实拍画面".into(), format!("{visuals_len} 张"), "ok"));
    } else if !items.is_empty() && kpis.len() < 4 {
        kpis.push(("可检阅条目".into(), format!("{} 条", items.len()), "normal"));
    }

    HumanTrialResult {
        ok,
        headline,
        kpis,
        key_facts,
        items_title,
        items,
        docs,
        error_plain: err_msg,
    }
}

/// 将任意 JSON 文档（猎场词库、红线规则、排榜权重、定点收件箱、信源列表等）渲染为纯人类可读的中文视图。
/// 绝不暴露 `{`、`}`、`"`、原始英文 schema 字段给普通用户！
pub fn render_human_json_cards(
    id_prefix: &str,
    val: &Value,
    p: CfPalette,
    empty_hint: Option<&str>,
) -> Div {
    let mut root = div().v_flex().gap(px(14.));

    let Some(obj) = val.as_object() else {
        if let Some(arr) = val.as_array() {
            if arr.is_empty() {
                return root.child(render_empty_vault_card(
                    empty_hint.unwrap_or("当前列表为空，随时可以让 AI 助手帮你添加内容。"),
                    p,
                ));
            }
            for (i, item) in arr.iter().take(40).enumerate() {
                root = root.child(render_generic_item_card(id_prefix, i, item, p));
            }
            return root;
        }
        return root.child(
            div()
                .text_size(px(13.))
                .text_color(c(p.ink_secondary))
                .child(val.as_str().unwrap_or("暂无内容").to_owned()),
        );
    };

    // 1. 顶部白话用途说明横幅（note / description / summary）
    for note_key in ["note", "description", "summary"] {
        if let Some(txt) = obj.get(note_key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            root = root.child(
                div()
                    .relative()
                    .rounded(px(10.))
                    .bg(c(p.accent_soft))
                    .border_1()
                    .border_color(c(p.accent_border))
                    .pl(px(16.))
                    .pr(px(14.))
                    .py(px(12.))
                    .v_flex()
                    .gap(px(4.))
                    .child(left_bar(10.0, 0.0, 3.0, p.accent))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(c(p.accent))
                            .child(lucide_icon("book-open", 13.0, p.accent))
                            .child("这份档案的作用"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(c(p.ink))
                            .child(txt.to_owned()),
                    ),
            );
            break;
        }
    }

    // 2. 专门优化：定点收件箱 `items: []` 温暖空态
    if let Some(items_arr) = obj.get("items").and_then(Value::as_array) {
        if items_arr.is_empty() {
            root = root.child(render_empty_vault_card(
                empty_hint.unwrap_or("当前收件箱里还没有你指定的作品链接。只需打开右侧「AI 助手」，把 B站 / YouTube / 小红书 链接发给 AI 说「加进指定拆解队列」，AI 会自动帮你写好并优先拆解。"),
                p,
            ));
        } else {
            root = root.child(section_title_bar(&format!("待处理条目（共 {} 条）", items_arr.len()), p));
            for (i, item) in items_arr.iter().take(40).enumerate() {
                root = root.child(render_generic_item_card(id_prefix, i, item, p));
            }
        }
    }

    // 3. 专门优化：红线规则清单 `redlines_human_list` + 一票否决关键词 `hard_block_keywords`
    if let Some(rules) = obj.get("redlines_human_list").and_then(Value::as_array) {
        if !rules.is_empty() {
            root = root.child(section_title_bar(&format!("核心拦截红线（共 {} 条）", rules.len()), p));
            let mut list = div().v_flex().gap(px(8.));
            for (i, r) in rules.iter().enumerate() {
                if let Some(txt) = r.as_str() {
                    list = list.child(
                        div()
                            .relative()
                            .rounded(px(9.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .pl(px(16.))
                            .pr(px(14.))
                            .py(px(11.))
                            .h_flex()
                            .items_start()
                            .gap(px(10.))
                            .child(left_bar(10.0, 0.0, 3.0, p.warn))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(c(p.warn_soft))
                                    .text_size(px(11.))
                                    .font_semibold()
                                    .text_color(c(p.warn))
                                    .child(format!("红线 {:02}", i + 1)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.5))
                                    .line_height(px(19.))
                                    .text_color(c(p.ink))
                                    .child(txt.to_owned()),
                            ),
                    );
                }
            }
            root = root.child(list);
        }
    }

    if let Some(kw_arr) = obj.get("hard_block_keywords").and_then(Value::as_array) {
        if !kw_arr.is_empty() {
            root = root.child(section_title_bar(&format!("命中即淘汰的关键词（{} 个）", kw_arr.len()), p));
            root = root.child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(kw_arr.iter().filter_map(Value::as_str).map(|kw| {
                        div()
                            .px(px(9.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(p.err_soft))
                            .border_1()
                            .border_color(c(p.err_border))
                            .text_size(px(12.))
                            .text_color(c(p.err))
                            .child(kw.to_owned())
                    })),
            );
        }
    }

    // 4. 专门优化：捕猎赛道 `tracks` 卡片（含 B站 / YouTube 搜索词芯片 & 对标官网）
    if let Some(tracks) = obj.get("tracks").and_then(Value::as_array) {
        if !tracks.is_empty() {
            root = root.child(section_title_bar(&format!("高流量作品捕猎赛道（共 {} 个猎场）", tracks.len()), p));
            for (ti, tr) in tracks.iter().enumerate() {
                let name = tr["name"].as_str().or_else(|| tr["id"].as_str()).unwrap_or("赛道").to_owned();
                let rank = tr["priority_rank"].as_u64().unwrap_or((ti + 1) as u64);
                let weight = tr["track_weight"].as_f64();
                let hint = tr["tech_stack_hint"].as_str().unwrap_or("").to_owned();
                let bili_q: Vec<String> = tr["bilibili_queries"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                let yt_q: Vec<String> = tr["youtube_queries"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                let sites: Vec<&Value> = tr["benchmark_sites"]
                    .as_array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_default();

                let mut tcard = div()
                    .relative()
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .pl(px(16.))
                    .pr(px(14.))
                    .py(px(13.))
                    .v_flex()
                    .gap(px(9.))
                    .child(left_bar(12.0, 0.0, 3.0, if ti == 0 { p.accent } else { p.info }))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.5))
                                    .font_semibold()
                                    .text_color(c(p.ink))
                                    .child(name),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(badge_pill(&format!("优先级 #{rank}"), p.accent_soft, p.accent, p.accent_border))
                                    .when_some(weight, |d, w| {
                                        d.child(badge_pill(&format!("权重 {w:.2}"), p.recess, p.ink_secondary, p.border))
                                    }),
                            ),
                    );

                if !hint.is_empty() {
                    tcard = tcard.child(
                        div()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(6.))
                            .bg(c(p.recess))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(c(p.ink_secondary))
                            .child(format!("复刻路线：{hint}")),
                    );
                }

                if !bili_q.is_empty() {
                    tcard = tcard.child(render_chip_group("B站定向搜索词", &bili_q, p));
                }
                if !yt_q.is_empty() {
                    tcard = tcard.child(render_chip_group("YouTube 搜索词", &yt_q, p));
                }
                if !sites.is_empty() {
                    tcard = tcard.child(
                        div()
                            .v_flex()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_medium()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("收录对标标杆（{} 个）", sites.len())),
                            )
                            .child(
                                div().flex().flex_wrap().gap(px(6.)).children(
                                    sites.into_iter().take(16).map(|s| {
                                        let st = s["title"]
                                            .as_str()
                                            .or_else(|| s["author"].as_str())
                                            .unwrap_or("标杆")
                                            .split('·')
                                            .next()
                                            .unwrap_or("标杆")
                                            .trim()
                                            .to_owned();
                                        div()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .rounded(px(5.))
                                            .bg(c(p.recess))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .text_size(px(11.5))
                                            .text_color(c(p.ink_secondary))
                                            .child(st)
                                    }),
                                ),
                            ),
                    );
                }
                root = root.child(tcard);
            }
        }
    }

    // 5. 专门优化：打分权重 & 赛道权重（可视化直观指标卡）
    for wkey in ["weights", "track_priority_weights"] {
        if let Some(wmap) = obj.get(wkey).and_then(Value::as_object) {
            root = root.child(section_title_bar(&human_key_label(wkey), p));
            let mut grid = div()
                .rounded(px(9.))
                .bg(c(p.surface))
                .border_1()
                .border_color(c(p.border))
                .p(px(12.))
                .v_flex()
                .gap(px(8.));
            for (k, v) in wmap {
                let val_str = match v.as_f64() {
                    Some(f) if f <= 1.0 && wkey == "weights" => format!("{:.0}%", f * 100.0),
                    Some(f) => format!("{f:.2} 倍"),
                    None => v.to_string(),
                };
                grid = grid.child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(div().text_size(px(12.5)).text_color(c(p.ink)).child(human_key_label(k)))
                        .child(badge_pill(&val_str, p.accent_soft, p.accent, p.accent_border)),
                );
            }
            root = root.child(grid);
        }
    }

    // 6. 专门优化：评分问题与标准卡（hook_question / transfer_question）
    for qkey in ["hook_question", "transfer_question"] {
        if let Some(qobj) = obj.get(qkey).and_then(Value::as_object) {
            root = root.child(section_title_bar(&human_key_label(qkey), p));
            let mut qcard = div()
                .rounded(px(9.))
                .bg(c(p.surface))
                .border_1()
                .border_color(c(p.border))
                .p(px(14.))
                .v_flex()
                .gap(px(8.));
            if let Some(inst) = qobj.get("instructions").and_then(Value::as_str) {
                qcard = qcard.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(19.))
                        .text_color(c(p.ink_secondary))
                        .child(inst.to_owned()),
                );
            }
            if let Some(crits) = qobj.get("criteria").and_then(Value::as_array) {
                for (ci, cr) in crits.iter().enumerate() {
                    if let Some(ct) = cr.as_str() {
                        qcard = qcard.child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(6.))
                                .bg(c(p.recess))
                                .h_flex()
                                .items_start()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_size(px(11.5))
                                        .font_semibold()
                                        .text_color(c(if ci >= 2 { p.accent } else { p.ink_muted }))
                                        .child(format!("{ci} 档")),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .line_height(px(18.))
                                        .text_color(c(p.ink))
                                        .child(ct.to_owned()),
                                ),
                        );
                    }
                }
            }
            root = root.child(qcard);
        }
    }

    // 7. 其余未专门处理的标量/小对象字段（自动过滤技术元数据 schema / ssh_key 等）
    let mut extra_rows: Vec<(String, String)> = Vec::new();
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "schema"
                | "note"
                | "description"
                | "summary"
                | "items"
                | "tracks"
                | "redlines_human_list"
                | "hard_block_keywords"
                | "weights"
                | "track_priority_weights"
                | "hook_question"
                | "transfer_question"
                | "redline_instructions"
                | "visual_redline_instructions"
                | "vps_probe"
        ) {
            continue;
        }
        let lbl = human_key_label(k);
        match v {
            Value::String(s) if !s.trim().is_empty() => {
                extra_rows.push((lbl, human_scalar_value(k, s, None)));
            }
            Value::Number(n) => {
                let s = if k.contains("threshold") {
                    format!("{:.0}%", n.as_f64().unwrap_or(0.0) * 100.0)
                } else {
                    n.to_string()
                };
                extra_rows.push((lbl, s));
            }
            Value::Bool(b) => extra_rows.push((lbl, if *b { "已开启".into() } else { "未开启".into() })),
            Value::Array(arr) => {
                if !arr.is_empty() {
                    extra_rows.push((lbl, format!("共 {} 条配置项", arr.len())));
                }
            }
            _ => {}
        }
    }

    if !extra_rows.is_empty() {
        root = root.child(section_title_bar("核心参数配置", p));
        let mut kv_box = div()
            .rounded(px(9.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .p(px(12.))
            .v_flex()
            .gap(px(8.));
        for (k, v) in extra_rows {
            kv_box = kv_box.child(
                div()
                    .h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(div().text_size(px(12.5)).text_color(c(p.ink_muted)).child(k))
                    .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(v)),
            );
        }
        root = root.child(kv_box);
    }

    // 8. 通用数组兜底（如 sources.json 的 sources 列表）
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "items" | "tracks" | "redlines_human_list" | "hard_block_keywords"
        ) {
            continue;
        }
        if let Some(arr) = v.as_array().filter(|a| !a.is_empty()) {
            root = root.child(section_title_bar(&format!("{}（{} 项）", human_key_label(k), arr.len()), p));
            for (i, item) in arr.iter().take(30).enumerate() {
                root = root.child(render_generic_item_card(id_prefix, i, item, p));
            }
        }
    }

    root
}

fn section_title_bar(title: &str, p: CfPalette) -> Div {
    div()
        .mt(px(2.))
        .h_flex()
        .items_center()
        .gap(px(6.))
        .child(div().w(px(3.)).h(px(13.)).rounded_full().bg(c(p.accent)))
        .child(
            div()
                .text_size(px(13.))
                .font_semibold()
                .text_color(c(p.ink))
                .child(title.to_owned()),
        )
}

fn badge_pill(text: &str, bg: u32, fg: u32, border: u32) -> Div {
    div()
        .px(px(8.))
        .py(px(2.5))
        .rounded(px(5.))
        .bg(c(bg))
        .border_1()
        .border_color(c(border))
        .text_size(px(11.))
        .font_medium()
        .text_color(c(fg))
        .child(text.to_owned())
}

fn render_chip_group(title: &str, items: &[String], p: CfPalette) -> Div {
    div()
        .v_flex()
        .gap(px(5.))
        .child(
            div()
                .text_size(px(11.5))
                .font_medium()
                .text_color(c(p.ink_muted))
                .child(title.to_owned()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(items.iter().map(|s| {
                    div()
                        .px(px(8.))
                        .py(px(3.5))
                        .rounded(px(6.))
                        .bg(c(p.slot_bg))
                        .border_1()
                        .border_color(c(p.border))
                        .text_size(px(11.5))
                        .text_color(c(p.ink))
                        .child(s.clone())
                })),
        )
}

fn render_empty_vault_card(hint: &str, p: CfPalette) -> Div {
    div()
        .rounded(px(10.))
        .bg(c(p.surface))
        .border_1()
        .border_color(c(p.border))
        .px(px(20.))
        .py(px(28.))
        .v_flex()
        .items_center()
        .gap(px(8.))
        .child(lucide_icon("sparkles", 20.0, p.accent))
        .child(
            div()
                .text_size(px(13.5))
                .font_semibold()
                .text_color(c(p.ink))
                .child("当前队列是空的"),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(12.5))
                .line_height(px(20.))
                .text_color(c(p.ink_secondary))
                .child(hint.to_owned()),
        )
}

fn render_generic_item_card(_id_prefix: &str, idx: usize, item: &Value, p: CfPalette) -> Div {
    if let Some(card) = parse_item_card(item) {
        return div()
            .rounded(px(9.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .px(px(14.))
            .py(px(10.))
            .v_flex()
            .gap(px(5.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .font_semibold()
                            .text_color(c(p.ink))
                            .child(format!("{}. {}", idx + 1, card.title)),
                    )
                    .when(!card.badge.is_empty(), |d| {
                        d.child(badge_pill(&card.badge, p.recess, p.ink_secondary, p.border))
                    }),
            )
            .when(!card.subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(c(p.ink_secondary))
                        .child(card.subtitle),
                )
            })
            .when(!card.url.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(p.accent))
                        .child(card.url),
                )
            });
    }
    let fallback_txt = if let Some(obj) = item.as_object() {
        obj.iter()
            .take(5)
            .filter_map(|(k, v)| match v {
                Value::String(s) if !s.trim().is_empty() => Some(format!("{}：{}", human_key_label(k), s.trim())),
                Value::Number(n) => Some(format!("{}：{n}", human_key_label(k))),
                Value::Bool(b) => Some(format!("{}：{}", human_key_label(k), if *b { "是" } else { "否" })),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("  ·  ")
    } else {
        item.as_str().map(str::to_owned).unwrap_or_default()
    };
    div()
        .rounded(px(8.))
        .bg(c(p.surface))
        .border_1()
        .border_color(c(p.border))
        .px(px(12.))
        .py(px(9.))
        .text_size(px(12.5))
        .text_color(c(p.ink_secondary))
        .child(SharedString::from(format!("{}. {fallback_txt}", idx + 1)))
}
