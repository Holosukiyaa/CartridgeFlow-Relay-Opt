//! 客户运行台状态模型、格式化工具与多文档/SRT/媒体分类解析。

use crate::pkg_archive::{PackageImportOutcome, PackageInspectPreview};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimePage {
    Dashboard,
    Room,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomTab {
    Outputs,
    Materials,
    Settings,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashFilter {
    All,
    Active,
    Paused,
    Attention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundFilter {
    All,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Error,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatastoreFilter {
    All,
    Fresh24h,
    Unbroadcast,
    Pinned,
    Aired,
    Ignored,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeModal {
    None,
    Onboarding,
    ImportPackage {
        preview: Option<PackageInspectPreview>,
        error: Option<String>,
        importing: bool,
        installed: Option<PackageImportOutcome>,
    },
    CreateInstance,
    EnvHealth,
    OpsControl,
    StewardEngine,
    ThemeSettings,
    ImageLightbox {
        title: String,
        path: String,
    },
    MaterialPreview {
        card_id: String,
        input_key: String,
        for_create: bool,
        title: String,
        subtitle: String,
        active_rel: String,
        content: String,
        datastore_summary: Option<String>,
        available_files: Vec<Value>,
    },
}

#[derive(Debug, Clone)]
pub struct ParsedMediaItem {
    pub label: String,
    pub path: String,
    pub kind: String, // "image" | "video" | "audio"
    pub size_label: String,
}

#[derive(Debug, Clone)]
pub struct ParsedDocItem {
    pub label: String,
    pub path: String,
    pub body: String,
    pub kind: String, // "markdown" | "srt" | "json" | "text"
    pub size_label: String,
}

#[derive(Debug, Clone)]
pub struct ParsedRoundView {
    pub headline: String,
    pub submeta: String,
    pub images: Vec<ParsedMediaItem>,
    pub videos_audio: Vec<ParsedMediaItem>,
    pub docs: Vec<ParsedDocItem>,
    pub scalars: Vec<(String, String)>,
}

pub fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn format_duration_ms(ms: u64) -> String {
    if ms < 1000 {
        return format!("{ms}ms");
    }
    let secs = ms / 1000;
    if secs < 60 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        let m = secs / 60;
        let s = secs % 60;
        format!("{m}m {s:02}s")
    }
}

pub fn format_epoch_short(epoch: u64) -> String {
    if epoch == 0 {
        return "—".into();
    }
    use chrono::{Local, TimeZone};
    Local
        .timestamp_opt(epoch as i64, 0)
        .single()
        .map(|dt| dt.format("%m/%d %H:%M").to_string())
        .unwrap_or_else(|| "—".into())
}

pub fn format_trigger_short(trigger: &Value) -> String {
    match trigger["kind"].as_str().unwrap_or("manual") {
        "interval" => {
            let secs = trigger["interval_secs"].as_u64().unwrap_or(60);
            if secs < 60 {
                format!("每 {secs} 秒")
            } else if secs < 3600 {
                format!("每 {} 分钟", secs / 60)
            } else {
                format!("每 {} 小时", secs / 3600)
            }
        }
        "daily_at" => format!("每日 {}", trigger["daily_time"].as_str().unwrap_or("08:00")),
        _ => "手动触发".into(),
    }
}

pub fn format_countdown(target_epoch: u64) -> String {
    let now = now_epoch_secs();
    if target_epoch <= now {
        return "即将到期".into();
    }
    let diff = target_epoch - now;
    if diff < 60 {
        format!("剩 {diff}s")
    } else if diff < 3600 {
        format!("剩 {}m", diff / 60)
    } else {
        format!("剩 {}h {}m", diff / 3600, (diff % 3600) / 60)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// 从 `runtime_supply_chain` 快照里提取指定卡带的供应链余粮摘要：`(24h新料, 待播总数, 必讲置顶, 够出期数)`。
pub fn supply_chain_for_card(supply_chain: &Value, card_id: &str) -> Option<(u64, u64, u64, u64)> {
    let check_entry = |entry: &Value| -> Option<(u64, u64, u64, u64)> {
        let probe = entry.get("probe").filter(|v| v.is_object()).unwrap_or(entry);
        let fresh = probe["fresh_24h_unbroadcast"]
            .as_u64()
            .or_else(|| entry["fresh_24h_unbroadcast"].as_u64())
            .or_else(|| entry["fresh_24h"].as_u64())?;
        let unbroad = probe["unbroadcast_count"]
            .as_u64()
            .or_else(|| entry["unbroadcast_count"].as_u64())
            .unwrap_or(fresh);
        let pinned = probe["pinned_count"]
            .as_u64()
            .or_else(|| entry["pinned_count"].as_u64())
            .unwrap_or(0);
        let eps = entry["episodes_possible"]
            .as_u64()
            .or_else(|| probe["episodes_possible"].as_u64())
            .unwrap_or_else(|| {
                let per = entry["items_per_episode"].as_u64().unwrap_or(5).max(1);
                fresh / per
            });
        Some((fresh, unbroad, pinned, eps))
    };

    if let Some(by_card) = supply_chain.get("by_card").and_then(Value::as_object) {
        if let Some(v) = by_card.get(card_id) {
            if let Some(res) = check_entry(v) {
                return Some(res);
            }
        }
    }
    if let Some(stores) = supply_chain
        .get("stores")
        .or_else(|| supply_chain.get("datastores"))
        .or_else(|| supply_chain.get("vaults"))
        .and_then(Value::as_array)
    {
        for s in stores {
            let matches_card = s["card_id"].as_str() == Some(card_id)
                || s["producer_card"].as_str() == Some(card_id)
                || s["consumer_cards"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(card_id)))
                || s["cards"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(card_id)));
            if matches_card {
                if let Some(res) = check_entry(s) {
                    return Some(res);
                }
            }
        }
    }
    None
}

pub fn extract_round_headline(round: &Value) -> String {
    if let Some(arr) = round["outputs_summary"].as_array() {
        for item in arr {
            let lbl = item["label"].as_str().unwrap_or("");
            let val = item["value"].as_str().unwrap_or("").trim();
            if !val.is_empty()
                && !is_file_path_str(val)
                && (lbl.contains("标题") || lbl.contains("主标题") || lbl.contains("选题"))
            {
                return val.to_owned();
            }
        }
        for item in arr {
            let val = item["value"].as_str().unwrap_or("").trim();
            if !val.is_empty() && !is_file_path_str(val) && val.chars().count() >= 6 {
                return val.to_owned();
            }
        }
    }
    if let Some(note) = round["note"].as_str().filter(|s| !s.trim().is_empty()) {
        return note.trim().to_owned();
    }
    let st = round["status"].as_str().unwrap_or("unknown");
    match st {
        "succeeded" => "本轮执行成功".into(),
        "unknown" => "状态未知（已停止）".into(),
        "failed" => round["error_message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("本轮执行异常")
            .to_owned(),
        other => format!("轮次状态：{other}"),
    }
}

pub fn extract_round_score_tag(round: &Value) -> String {
    if let Some(arr) = round["outputs_summary"].as_array() {
        for item in arr {
            let lbl = item["label"].as_str().unwrap_or("");
            let val = item["value"].as_str().unwrap_or("").trim();
            if !val.is_empty() && (lbl.contains("分") || lbl.contains("评级") || lbl.contains("价值")) {
                return val.chars().take(28).collect();
            }
        }
    }
    String::new()
}

pub fn is_file_path_str(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 4 {
        return false;
    }
    let looks_win = t.as_bytes().get(1) == Some(&b':') && (t.contains('\\') || t.contains('/'));
    let looks_unix = t.starts_with('/') && t.contains('.');
    looks_win || looks_unix
}

pub fn classify_media_kind(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
        || lower.ends_with(".gif")
    {
        "image"
    } else if lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov") {
        "video"
    } else if lower.ends_with(".mp3")
        || lower.ends_with(".wav")
        || lower.ends_with(".m4a")
        || lower.ends_with(".ogg")
    {
        "audio"
    } else if lower.ends_with(".srt") || lower.ends_with(".vtt") {
        "srt"
    } else if lower.ends_with(".json") {
        "json"
    } else if lower.ends_with(".md") {
        "markdown"
    } else if lower.ends_with(".txt") || lower.ends_with(".csv") || lower.ends_with(".yaml") || lower.ends_with(".yml") {
        "text"
    } else {
        "file"
    }
}

/// 计算单轮产出视图的轻量缓存键（零磁盘 IO；避免 1s 秒表触发 render() 时每秒重读磁盘与重解析 JSON/MD）。
pub fn round_view_cache_key(round: &Value) -> (String, u64) {
    use std::hash::{Hash, Hasher};
    let rid = round["round_id"]
        .as_str()
        .unwrap_or("round")
        .to_owned();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    round["status"].as_str().unwrap_or("").hash(&mut hasher);
    round["timestamp_epoch"].as_u64().unwrap_or(0).hash(&mut hasher);
    round["duration_ms"].as_u64().unwrap_or(0).hash(&mut hasher);
    if let Some(arr) = round["outputs_summary"].as_array() {
        arr.len().hash(&mut hasher);
        for item in arr {
            item["label"].as_str().unwrap_or("").hash(&mut hasher);
            match &item["value"] {
                Value::String(s) => s.hash(&mut hasher),
                Value::Null => 0u8.hash(&mut hasher),
                other => other.to_string().hash(&mut hasher),
            }
        }
    }
    (rid, hasher.finish())
}

/// 完整解析单轮产出：保留全部图像、音视频、多份 Markdown/SRT/JSON 文档与标量指标，绝不丢弃第 2 份文档或标量！
pub fn parse_round_view(round: &Value) -> ParsedRoundView {
    let headline = extract_round_headline(round);
    let mut images = Vec::new();
    let mut videos_audio = Vec::new();
    let mut docs = Vec::new();
    let mut scalars = Vec::new();
    let mut submeta_parts = Vec::new();

    if let Some(arr) = round["outputs_summary"].as_array() {
        for item in arr {
            let lbl = item["label"].as_str().unwrap_or("产出").to_owned();
            let raw = match &item["value"] {
                Value::String(s) => s.trim().to_owned(),
                Value::Null => continue,
                other => other.to_string(),
            };
            if raw.is_empty() {
                continue;
            }
            if is_file_path_str(&raw) {
                let p = Path::new(&raw);
                let sz = std::fs::metadata(p).map(|m| format_bytes(m.len())).unwrap_or_default();
                let kind = classify_media_kind(&raw);
                match kind {
                    "image" if p.is_file() => {
                        images.push(ParsedMediaItem {
                            label: lbl,
                            path: raw,
                            kind: kind.into(),
                            size_label: sz,
                        });
                    }
                    "video" | "audio" => {
                        videos_audio.push(ParsedMediaItem {
                            label: lbl,
                            path: raw,
                            kind: kind.into(),
                            size_label: sz,
                        });
                    }
                    "markdown" | "srt" | "json" | "text" if p.is_file() => {
                        let body = std::fs::read_to_string(p).unwrap_or_default();
                        let pretty = if kind == "json" {
                            serde_json::from_str::<Value>(&body)
                                .ok()
                                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                                .unwrap_or(body)
                        } else {
                            body
                        };
                        docs.push(ParsedDocItem {
                            label: lbl,
                            path: raw,
                            body: pretty,
                            kind: kind.into(),
                            size_label: sz,
                        });
                    }
                    _ => scalars.push((lbl, raw)),
                }
            } else {
                let is_submeta = lbl.contains("评级")
                    || lbl.contains("价值")
                    || lbl.contains("链接")
                    || lbl.contains("储备");
                if is_submeta {
                    submeta_parts.push(format!("{lbl} {raw}"));
                } else if raw != headline {
                    scalars.push((lbl, raw));
                }
            }
        }
    }

    ParsedRoundView {
        headline,
        submeta: submeta_parts.join("  ·  "),
        images,
        videos_audio,
        docs,
        scalars,
    }
}

/// 跨平台安全打开本地文件或定位所在目录（Windows explorer / Linux xdg-open）。
pub fn reveal_path_in_os(path_str: &str, select_file: bool) {
    let p = PathBuf::from(path_str);
    #[cfg(windows)]
    {
        if select_file && p.is_file() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", p.display()))
                .spawn();
        } else {
            let dir = if p.is_file() {
                p.parent().unwrap_or(&p)
            } else {
                &p
            };
            let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let target = if select_file && p.is_file() {
            p.parent().unwrap_or(&p)
        } else {
            &p
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

pub fn open_file_in_os(path_str: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", path_str])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path_str).spawn();
    }
}
