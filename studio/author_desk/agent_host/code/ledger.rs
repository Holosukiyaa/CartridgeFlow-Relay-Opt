//! C3e 代理驱动与会话宿主 · 会话账本持久化、消息切片与交接单生成。

use super::cf_index::build_cf_json_index;
use super::types::{
    AgentMessageEntry, AgentSessionRecord, CfCardContext, SessionsIndexFile, TEMP_SEQ,
    atomic_write_json, now_epoch_secs, session_store_root,
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_STORED_MESSAGES: usize = 400;
static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
static MSG_SEQ: AtomicU64 = AtomicU64::new(1);

// ==================== 会话账本（Session Ledger） ====================

pub fn load_sessions_index(runs_root: &Path) -> SessionsIndexFile {
    let path = session_store_root(runs_root).join("sessions.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<SessionsIndexFile>(&s).ok())
        .unwrap_or_default()
}

pub fn save_sessions_index(runs_root: &Path, index: &SessionsIndexFile) -> Result<(), String> {
    let path = session_store_root(runs_root).join("sessions.json");
    atomic_write_json(&path, index)
}

pub fn session_dir(runs_root: &Path, session_id: &str, is_safe_id: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
    if !is_safe_id(session_id) {
        return Err(format!("会话 ID `{session_id}` 不合法"));
    }
    Ok(session_store_root(runs_root).join(session_id))
}

pub fn append_session_message(
    runs_root: &Path,
    session_id: &str,
    msg: &AgentMessageEntry,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话消息目录失败：{e}"))?;
    let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("messages.jsonl"))
        .map_err(|e| format!("打开会话消息文件失败：{e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("写入会话消息失败：{e}"))?;
    Ok(())
}

pub fn load_session_messages(
    runs_root: &Path,
    session_id: &str,
    limit: usize,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Vec<AgentMessageEntry> {
    let Ok(dir) = session_dir(runs_root, session_id, is_safe_id) else {
        return Vec::new();
    };
    let path = dir.join("messages.jsonl");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut items: Vec<AgentMessageEntry> = raw
        .lines()
        .filter_map(|l| serde_json::from_str::<AgentMessageEntry>(l).ok())
        .collect();
    let cap = limit.min(MAX_STORED_MESSAGES);
    if items.len() > cap {
        items = items.split_off(items.len() - cap);
    }
    items
}

/// 原子覆盖写入某会话的完整消息列表（用于分支回切时创建严格截断至目标检查点的上下文快照）。
pub fn write_session_messages_all(
    runs_root: &Path,
    session_id: &str,
    messages: &[AgentMessageEntry],
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话消息目录失败：{e}"))?;
    let mut buf = String::new();
    for msg in messages {
        let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        buf.push_str(&line);
        buf.push('\n');
    }
    let path = dir.join("messages.jsonl");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".messages.{}.{seq}.tmp", std::process::id()));
    fs::write(&tmp, buf.as_bytes()).map_err(|e| format!("写入临时会话消息失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子更新会话消息失败：{e}")
    })?;
    Ok(())
}

/// 安全删除单个会话目录（严格经 `is_safe_id` 门禁校验，绝不越出 `<runs_root>-sessions/`）。
pub fn remove_session_dir(
    runs_root: &Path,
    session_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除会话目录失败：{e}"))?;
    }
    Ok(())
}

/// 从消息列表中提取用户发送的最后一条消息作为会话可读标题（去掉拾取前缀并压缩为单行摘要）。
pub fn extract_last_user_message(messages: &[AgentMessageEntry]) -> Option<String> {
    for msg in messages.iter().rev() {
        if msg.role != "user" {
            continue;
        }
        let raw = msg.text.trim();
        if raw.is_empty() {
            continue;
        }
        let cleaned = if raw.starts_with("[🎯") {
            raw.split_once('\n')
                .map(|(_, rest)| rest.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or(raw)
        } else {
            raw
        };
        let one_line: String = cleaned
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if one_line.is_empty() {
            continue;
        }
        let chars: Vec<char> = one_line.chars().collect();
        if chars.len() > 100 {
            let head: String = chars.into_iter().take(99).collect();
            return Some(format!("{head}…"));
        }
        return Some(one_line);
    }
    None
}

/// 将消息序列截断至指定的 `cutoff_message_id`（含该条）；若传入 `"__empty__"` 则仅保留首条系统欢迎消息（不含任何用户/助手轮次）。
pub fn slice_messages_up_to(
    messages: &[AgentMessageEntry],
    cutoff_message_id: &str,
) -> Option<Vec<AgentMessageEntry>> {
    let trimmed = cutoff_message_id.trim();
    if trimmed == "__empty__" {
        let kept: Vec<AgentMessageEntry> = messages
            .iter()
            .take_while(|m| m.role == "system")
            .cloned()
            .collect();
        return Some(kept);
    }
    let idx = messages.iter().position(|m| m.id == trimmed)?;
    Some(messages[..=idx].to_vec())
}

/// 生成分支切换时的结构化上下文交接单：严格仅携带该分支检查点及之前的对话历史与回退后的流程索引，剥离后续其他分支内容。
pub fn build_branch_handoff_brief(
    prev: &AgentSessionRecord,
    checkpoint_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
    branch_summary: Option<&str>,
) -> String {
    let recent_lines: Vec<String> = checkpoint_messages
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| {
            let body: String = m.text.chars().take(260).collect();
            format!("- [{} / {}]: {}", m.role, m.sender, body.replace('\n', " "))
        })
        .collect();
    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    let summary_line = branch_summary
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n- 该分支节点说明：{s}"))
        .unwrap_or_default();
    format!(
        "【CF 设计台分支上下文切换交接单】\n\
         - 已切换至分支「{}」（来源会话：{}，已剥离该检查点之后其他分支的对话与流程改动）{}\n\
         - 目标卡带：{}（{}），当前聚焦步骤：{}\n\
         - 该分支检查点截止时的历史对话：\n{}\n\
         - 该分支对应的卡带一跳 JSON 索引：{}\n\
         请严格基于以上该分支的历史对话与卡带状态继续协助用户，绝不混入后续已回退分支的内容。",
        ctx.branch_name,
        prev.session_id,
        summary_line,
        ctx.card_id,
        ctx.card_title,
        ctx.active_step_id.as_deref().unwrap_or("无"),
        if recent_lines.is_empty() {
            "- （该分支检查点时尚无用户对话，处于初始底稿状态）".to_owned()
        } else {
            recent_lines.join("\n")
        },
        idx
    )
}

pub fn next_session_id() -> String {
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("sess_{}_{seq}", now_epoch_secs())
}

pub fn next_message_id() -> String {
    let seq = MSG_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("msg_{}_{seq}", now_epoch_secs())
}

/// 生成跨引擎切换或断线恢复时的结构化交接单（Handoff Brief）。
pub fn build_handoff_brief(
    prev: &AgentSessionRecord,
    prev_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
) -> String {
    let recent_lines: Vec<String> = prev_messages
        .iter()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| {
            let body: String = m.text.chars().take(240).collect();
            format!("- [{} / {}]: {}", m.role, m.sender, body.replace('\n', " "))
        })
        .collect();
    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    format!(
        "【CF 设计台跨引擎/断点交接单】\n\
         - 原会话：{}（驱动：{}，原状态：{}，最近步骤：{}，最近试跑：{}）\n\
         - 目标卡带：{}（{}），当前分支：{}\n\
         - 最近对话摘要：\n{}\n\
         - 最新一跳索引 JSON：{}\n\
         请先消化以上状态，无需重复寒暄，直接承接用户接下来的指令。",
        prev.session_id,
        prev.driver_id,
        prev.status,
        prev.last_step_id.as_deref().unwrap_or("无"),
        prev.last_trial_id.as_deref().unwrap_or("无"),
        ctx.card_id,
        ctx.card_title,
        ctx.branch_name,
        if recent_lines.is_empty() {
            "- （原会话尚无对话记录）".to_owned()
        } else {
            recent_lines.join("\n")
        },
        idx
    )
}
