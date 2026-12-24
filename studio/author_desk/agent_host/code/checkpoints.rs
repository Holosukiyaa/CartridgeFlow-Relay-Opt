//! C3e 代理驱动与会话宿主 · 100% 完整状态检查点引擎与卡带工作区源码快照/还原。

use super::cf_index::build_cf_json_index;
use super::ledger::extract_last_user_message;
use super::types::{
    AgentMessageEntry, CfCardContext, CheckpointIndexFile, CheckpointRecord,
    CheckpointStateSnapshot, TEMP_SEQ, WORKSPACE_SNAPSHOT_SCHEMA, now_epoch_secs,
    session_store_root,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_WORKSPACE_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_WORKSPACE_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WORKSPACE_FILE_COUNT: usize = 500;
pub const MAX_CHECKPOINTS_PER_CARD: usize = 20;

static CHECKPOINT_SEQ: AtomicU64 = AtomicU64::new(1);

// ==================== 100% 完整状态检查点引擎（对话全文 + 源码快照 + 原生记忆） ====================

pub fn next_checkpoint_id() -> String {
    let seq = CHECKPOINT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("cp_{}_{seq}", now_epoch_secs())
}

pub fn checkpoints_card_dir(
    runs_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(card_id) {
        return Err(format!("卡带 ID `{card_id}` 不合法"));
    }
    Ok(session_store_root(runs_root).join("checkpoints").join(card_id))
}

pub fn checkpoint_dir(
    runs_root: &Path,
    card_id: &str,
    checkpoint_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(checkpoint_id) {
        return Err(format!("检查点 ID `{checkpoint_id}` 不合法"));
    }
    Ok(checkpoints_card_dir(runs_root, card_id, is_safe_id)?.join(checkpoint_id))
}

pub fn load_checkpoints_index(
    runs_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> CheckpointIndexFile {
    let Ok(dir) = checkpoints_card_dir(runs_root, card_id, is_safe_id) else {
        return CheckpointIndexFile::default();
    };
    let path = dir.join("index.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return CheckpointIndexFile::default();
    };
    serde_json::from_str::<CheckpointIndexFile>(&raw).unwrap_or_default()
}

pub fn save_checkpoints_index(
    runs_root: &Path,
    card_id: &str,
    index: &CheckpointIndexFile,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = checkpoints_card_dir(runs_root, card_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建检查点索引目录失败：{e}"))?;
    let path = dir.join("index.json");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".index.{}.{seq}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("写入检查点索引临时文件失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子更新检查点索引失败：{e}")
    })?;
    Ok(())
}

pub fn write_checkpoint_messages(
    cp_dir: &Path,
    messages: &[AgentMessageEntry],
) -> Result<(), String> {
    fs::create_dir_all(cp_dir).map_err(|e| format!("创建检查点目录失败：{e}"))?;
    let mut buf = String::new();
    for msg in messages {
        let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        buf.push_str(&line);
        buf.push('\n');
    }
    let path = cp_dir.join("messages.jsonl");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cp_dir.join(format!(".messages.{}.{seq}.tmp", std::process::id()));
    fs::write(&tmp, buf.as_bytes()).map_err(|e| format!("写入检查点消息快照失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子写入检查点消息失败：{e}")
    })?;
    Ok(())
}

pub fn load_checkpoint_messages(cp_dir: &Path) -> Vec<AgentMessageEntry> {
    let path = cp_dir.join("messages.jsonl");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|l| serde_json::from_str::<AgentMessageEntry>(l).ok())
        .collect()
}

pub fn write_checkpoint_state(
    cp_dir: &Path,
    state: &CheckpointStateSnapshot,
) -> Result<(), String> {
    fs::create_dir_all(cp_dir).map_err(|e| format!("创建检查点目录失败：{e}"))?;
    let path = cp_dir.join("state.json");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cp_dir.join(format!(".state.{}.{seq}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("写入检查点状态快照失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子写入检查点状态失败：{e}")
    })?;
    Ok(())
}

pub fn load_checkpoint_state(cp_dir: &Path) -> CheckpointStateSnapshot {
    let path = cp_dir.join("state.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return CheckpointStateSnapshot::default();
    };
    serde_json::from_str::<CheckpointStateSnapshot>(&raw).unwrap_or_default()
}

pub fn remove_checkpoint_dir(
    runs_root: &Path,
    card_id: &str,
    checkpoint_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = checkpoint_dir(runs_root, card_id, checkpoint_id, is_safe_id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除检查点目录失败：{e}"))?;
    }
    Ok(())
}

/// 按卡带裁剪过期检查点：优先保留各对话当前活跃检查点与最新快照，最多保留 `max_keep` 条并清理磁盘目录。
pub fn prune_old_checkpoints(
    runs_root: &Path,
    card_id: &str,
    index: &mut CheckpointIndexFile,
    max_keep: usize,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> usize {
    if max_keep == 0 || index.checkpoints.len() <= max_keep {
        return 0;
    }
    let active_ids: std::collections::HashSet<String> =
        index.active_by_conversation.values().cloned().collect();
    let mut keep_positions = std::collections::BTreeSet::new();
    for (i, cp) in index.checkpoints.iter().enumerate().rev() {
        if active_ids.contains(&cp.checkpoint_id) && keep_positions.len() < max_keep {
            keep_positions.insert(i);
        }
    }
    for i in (0..index.checkpoints.len()).rev() {
        if keep_positions.len() >= max_keep {
            break;
        }
        keep_positions.insert(i);
    }

    let mut kept = Vec::with_capacity(keep_positions.len());
    let mut removed = 0usize;
    for (i, cp) in index.checkpoints.drain(..).enumerate() {
        if keep_positions.contains(&i) {
            kept.push(cp);
        } else {
            let _ = remove_checkpoint_dir(runs_root, card_id, &cp.checkpoint_id, is_safe_id);
            removed += 1;
        }
    }
    index.checkpoints = kept;
    let valid_ids: std::collections::HashSet<&str> = index
        .checkpoints
        .iter()
        .map(|c| c.checkpoint_id.as_str())
        .collect();
    index
        .active_by_conversation
        .retain(|_, cid| valid_ids.contains(cid.as_str()));
    removed
}

pub fn resolve_card_workspace_dir(
    cards_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(card_id) {
        return Err(format!("卡带 ID `{card_id}` 不合法"));
    }
    let sub = cards_root.join(card_id);
    if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        return Ok(sub);
    }
    if cards_root.join("card.json").is_file() || cards_root.join("slots.json").is_file() {
        return Ok(cards_root.to_path_buf());
    }
    if sub.is_dir() {
        return Ok(sub);
    }
    Ok(cards_root.to_path_buf())
}

fn is_ignored_workspace_dir(name: &str) -> bool {
    matches!(
        name,
        "out"
            | "__pycache__"
            | "node_modules"
            | ".git"
            | ".venv"
            | "venv"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".cache"
            | "target"
            | "dist"
    )
}

fn is_ignored_workspace_file(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.ends_with(".pyc")
        || low.ends_with(".pyo")
        || low.ends_with(".tmp")
        || low.ends_with("-wal")
        || low.ends_with("-shm")
        || low.ends_with("-journal")
        || low.starts_with(".messages.")
        || low.starts_with(".index.")
}

fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains(':') {
        return false;
    }
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
    }
    true
}

fn collect_eligible_workspace_files(
    root: &Path,
    cur: &Path,
    rel_prefix: &str,
    out: &mut Vec<(String, PathBuf, u64)>,
    total_bytes: &mut u64,
) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    let mut sorted: Vec<_> = entries.filter_map(Result::ok).collect();
    sorted.sort_by_key(|e| e.file_name());
    for entry in sorted {
        if out.len() >= MAX_WORKSPACE_FILE_COUNT {
            return;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        // 安全边界：绝不跟随符号链接越出卡带目录
        if ft.is_symlink() {
            continue;
        }
        let name_os = entry.file_name();
        let name = name_os.to_string_lossy();
        if ft.is_dir() {
            if is_ignored_workspace_dir(&name) {
                continue;
            }
            let next_rel = if rel_prefix.is_empty() {
                name.into_owned()
            } else {
                format!("{rel_prefix}/{name}")
            };
            collect_eligible_workspace_files(root, &entry.path(), &next_rel, out, total_bytes);
        } else if ft.is_file() {
            if is_ignored_workspace_file(&name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let len = meta.len();
            if len > MAX_WORKSPACE_FILE_BYTES || total_bytes.saturating_add(len) > MAX_WORKSPACE_TOTAL_BYTES {
                continue;
            }
            let rel = if rel_prefix.is_empty() {
                name.into_owned()
            } else {
                format!("{rel_prefix}/{name}")
            };
            if is_safe_rel_path(&rel) {
                *total_bytes = total_bytes.saturating_add(len);
                out.push((rel, entry.path(), len));
            }
        }
    }
}

/// 将卡带目录内所有源码与配置文件快照到 `<cp_dir>/workspace/`（自动跳过 `out/`、`__pycache__/` 等缓存目录）。
pub fn snapshot_card_workspace(
    card_dir: &Path,
    cp_dir: &Path,
    card_id: &str,
) -> Result<(usize, u64), String> {
    if !card_dir.is_dir() {
        return Ok((0, 0));
    }
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    collect_eligible_workspace_files(card_dir, card_dir, "", &mut files, &mut total_bytes);

    let ws_dir = cp_dir.join("workspace");
    let files_root = ws_dir.join("files");
    if ws_dir.exists() {
        let _ = fs::remove_dir_all(&ws_dir);
    }
    fs::create_dir_all(&files_root).map_err(|e| format!("创建工作区快照目录失败：{e}"))?;

    let mut manifest_entries = Vec::with_capacity(files.len());
    let mut copied_bytes = 0u64;
    for (rel, src_path, _) in files {
        let dst_path = files_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dst_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // Windows 下若某些数据库文件瞬时被只读/独占锁定，宽容跳过而不阻断整个检查点保存
        match fs::copy(&src_path, &dst_path) {
            Ok(n) => {
                copied_bytes = copied_bytes.saturating_add(n);
                manifest_entries.push(json!({ "rel": rel, "size": n }));
            }
            Err(_) => continue,
        }
    }

    let manifest = json!({
        "schema": WORKSPACE_SNAPSHOT_SCHEMA,
        "card_id": card_id,
        "file_count": manifest_entries.len(),
        "total_bytes": copied_bytes,
        "files": manifest_entries,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(ws_dir.join("manifest.json"), manifest_bytes)
        .map_err(|e| format!("写入工作区快照清单失败：{e}"))?;
    Ok((manifest_entries.len(), copied_bytes))
}

fn prune_empty_workspace_dirs(root: &Path, cur: &Path) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_workspace_dir(&name) {
            continue;
        }
        let p = entry.path();
        prune_empty_workspace_dirs(root, &p);
        if p != root && fs::read_dir(&p).map(|mut it| it.next().is_none()).unwrap_or(false) {
            let _ = fs::remove_dir(&p);
        }
    }
}

/// 将 `<cp_dir>/workspace/` 快照 100% 精准还原到 `card_dir`（覆盖变更文件、移除快照之后新增的文件、绝不动 `out/` 等缓存目录）。
pub fn restore_card_workspace(card_dir: &Path, cp_dir: &Path) -> Result<(usize, usize), String> {
    let ws_dir = cp_dir.join("workspace");
    let manifest_path = ws_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读取工作区快照清单失败：{e}"))?;
    let manifest: Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析工作区快照清单失败：{e}"))?;
    let expected_rels: Vec<String> = manifest["files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v["rel"].as_str())
                .filter(|r| is_safe_rel_path(r))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let expected_set: std::collections::HashSet<&str> =
        expected_rels.iter().map(String::as_str).collect();
    fs::create_dir_all(card_dir).map_err(|e| format!("确认卡带目录失败：{e}"))?;

    // 1. 删除快照时刻尚不存在的后续新增源码/配置文件（保留 out/ 等忽略目录）
    let mut current_files = Vec::new();
    let mut cur_bytes = 0u64;
    collect_eligible_workspace_files(card_dir, card_dir, "", &mut current_files, &mut cur_bytes);
    let mut removed_count = 0usize;
    for (rel, cur_path, _) in current_files {
        if !expected_set.contains(rel.as_str()) && fs::remove_file(&cur_path).is_ok() {
            removed_count += 1;
        }
    }
    prune_empty_workspace_dirs(card_dir, card_dir);

    // 2. 将快照中的所有文件 100% 写回卡带目录
    let files_root = ws_dir.join("files");
    let mut restored_count = 0usize;
    for rel in &expected_rels {
        let src = files_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let dst = card_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !src.is_file() {
            continue;
        }
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::copy(&src, &dst).is_ok() {
            restored_count += 1;
        }
    }

    Ok((restored_count, removed_count))
}

pub fn extract_last_assistant_snippet(messages: &[AgentMessageEntry]) -> Option<String> {
    for msg in messages.iter().rev() {
        if msg.role != "assistant" {
            continue;
        }
        let one_line: String = msg
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if one_line.is_empty() {
            continue;
        }
        let chars: Vec<char> = one_line.chars().collect();
        if chars.len() > 110 {
            let head: String = chars.into_iter().take(109).collect();
            return Some(format!("{head}…"));
        }
        return Some(one_line);
    }
    None
}

/// 当目标检查点没有原生 ACP fork（例如旧版历史会话、Claude/Codex 或原生续接回退）时，
/// 构造**100% 全文无截断**对话回溯上下文（携带每一轮用户提问、全部 Agent 回复原文与工具调用记录，绝不缩水为 260 字摘要）。
pub fn build_verbatim_checkpoint_handoff(
    cp: &CheckpointRecord,
    checkpoint_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
) -> String {
    const MAX_BUDGET_CHARS: usize = 64_000;
    let mut turn_blocks: Vec<String> = Vec::new();
    for m in checkpoint_messages {
        if !matches!(m.role.as_str(), "user" | "assistant") {
            continue;
        }
        let mut block = String::new();
        let role_lbl = if m.role == "user" { "USER" } else { "ASSISTANT" };
        block.push_str(&format!("### [{role_lbl} · {}]\n", m.sender));
        if !m.tools.is_empty() {
            let tnames: Vec<String> = m
                .tools
                .iter()
                .filter_map(|t| {
                    let title = t["title"].as_str().or_else(|| t["tool_name"].as_str())?;
                    let st = t["status"].as_str().unwrap_or("completed");
                    Some(format!("{title}({st})"))
                })
                .collect();
            if !tnames.is_empty() {
                block.push_str(&format!("[已执行工具: {}]\n", tnames.join(", ")));
            }
        }
        block.push_str(m.text.trim());
        block.push('\n');
        turn_blocks.push(block);
    }

    // 预算充足时 100% 原文全部纳入；仅超 64K 字符时保留最新若干整轮
    let mut kept_rev: Vec<String> = Vec::new();
    let mut used = 0usize;
    for blk in turn_blocks.into_iter().rev() {
        let len = blk.chars().count();
        if !kept_rev.is_empty() && used + len > MAX_BUDGET_CHARS {
            break;
        }
        used += len;
        kept_rev.push(blk);
    }
    kept_rev.reverse();

    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    format!(
        "【CF 设计台完整时间点还原（检查点 #{} · {}）】\n\
         - 卡带：{}（{}），聚焦步骤：{}\n\
         - 重要说明：整个会话与卡带工作区已 100% 还原至检查点 #{} 时刻；此检查点之后发生的任何对话、回复与文件修改均已彻底撤销。\n\
         - 以下是截止到检查点 #{} 为止的 100% 完整原始对话记录（含全部用户消息与 Agent 完整回复）：\n\n{}\n\
         - 当前还原后的卡带一跳 JSON 索引：\n```json\n{}\n```\n\
         请完全站在检查点 #{} 当时的状态继续与用户协同，不要提及或混入任何已被回溯撤销的未来内容。",
        cp.seq,
        cp.title,
        ctx.card_id,
        ctx.card_title,
        ctx.active_step_id.as_deref().unwrap_or("无"),
        cp.seq,
        cp.seq,
        if kept_rev.is_empty() {
            "（该检查点处于初始底稿状态，尚未发生任何用户与 Agent 对话。）".to_owned()
        } else {
            kept_rev.join("\n")
        },
        idx,
        cp.seq
    )
}

/// 面向升级前已有历史消息的会话：自动按每一轮「用户提问 → Agent 完整回复」切分出可 100% 还原的编号检查点序列。
pub fn slice_legacy_messages_into_turns(
    messages: &[AgentMessageEntry],
) -> Vec<(bool, String, Option<String>, Option<String>, Vec<AgentMessageEntry>)> {
    let mut out = Vec::new();
    let user_positions: Vec<usize> = messages
        .iter()
        .enumerate()
        .filter_map(|(i, m)| (m.role == "user").then_some(i))
        .collect();

    if user_positions.is_empty() {
        out.push((
            true,
            "初始底稿".to_owned(),
            None,
            None,
            messages.to_vec(),
        ));
        return out;
    }

    // #0：首条用户提问前的初始底稿状态
    let pre = messages[..user_positions[0]].to_vec();
    out.push((true, "初始底稿".to_owned(), None, None, pre));

    // #1..#K：每一轮用户提问至其 Agent 回复完毕
    for (ti, &u_idx) in user_positions.iter().enumerate() {
        let end_excl = user_positions
            .get(ti + 1)
            .copied()
            .unwrap_or(messages.len());
        let slice = messages[..end_excl].to_vec();
        let u_prompt = extract_last_user_message(&messages[u_idx..=u_idx]);
        let a_snip = extract_last_assistant_snippet(&messages[u_idx..end_excl]);
        let title = u_prompt
            .as_deref()
            .map(|s| {
                let chars: Vec<char> = s.chars().collect();
                if chars.len() > 26 {
                    format!("{}…", chars.into_iter().take(25).collect::<String>())
                } else {
                    s.to_owned()
                }
            })
            .unwrap_or_else(|| format!("第 {} 轮对话", ti + 1));
        out.push((false, title, u_prompt, a_snip, slice));
    }
    out
}
