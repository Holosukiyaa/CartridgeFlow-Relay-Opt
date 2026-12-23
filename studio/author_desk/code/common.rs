//! C3 作者开发台 · 公共路径守卫、外挂仓定位、本机文件打开与配置摘要同步辅助。

use serde_json::{Value, json};
use std::{
    env,
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const WINDOW_LABEL: &str = "author";

pub(super) static MEDIA_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn is_allowed_author_path(path: &str) -> bool {
    matches!(path, "/author.html" | "/runtime.html")
}

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}

pub fn is_safe_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && !s.starts_with('_')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn is_safe_rel_path(s: &str) -> bool {
    if s.is_empty() || s.len() > 240 || s.starts_with('/') || s.starts_with('\\') || s.contains('\0') {
        return false;
    }
    for part in s.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return false;
        }
    }
    true
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn resolve_under_root(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let decoded = percent_decode(rel.trim_start_matches('/'));
    if !is_safe_rel_path(&decoded) {
        return Err("非法相对路径".into());
    }
    let canon_root = root.canonicalize().map_err(|_| "目录不存在".to_owned())?;
    let target = root.join(&decoded);
    let canon_target = target.canonicalize().map_err(|_| "文件不存在".to_owned())?;
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return Err("拒绝越界访问".into());
    }
    Ok(canon_target)
}

fn resolve_card_dir(cards_root: &Path, card_id: &str) -> Option<PathBuf> {
    let sub = cards_root.join(card_id);
    if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        return Some(sub);
    }
    if cards_root.join("slots.json").is_file() || cards_root.join("card.json").is_file() {
        return Some(cards_root.to_path_buf());
    }
    None
}

pub(super) fn find_vault_spec(cards_root: &Path, card_id: &str, vault_id: &str) -> Result<(PathBuf, Value), String> {
    if !is_safe_slug(card_id) || !is_safe_slug(vault_id) {
        return Err("外挂仓标识不合法".into());
    }
    let card_dir = resolve_card_dir(cards_root, card_id).ok_or_else(|| "未找到卡带目录".to_owned())?;
    let raw = fs::read_to_string(card_dir.join("slots.json"))
        .map_err(|_| "该卡带未声明 slots.json".to_owned())?;
    let doc: Value = serde_json::from_str(&raw).map_err(|_| "slots.json 无效".to_owned())?;
    let arr = doc["attached_vaults"]
        .as_array()
        .ok_or_else(|| "该卡带未声明 attached_vaults".to_owned())?;
    for v in arr {
        if v["id"].as_str() == Some(vault_id) {
            return Ok((card_dir, v.clone()));
        }
    }
    Err("未找到对应外挂仓声明".into())
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(super) fn strip_win_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

pub(super) fn resolve_workspace_root(cards_root: &Path, workspace_hint: &Path) -> PathBuf {
    let c_cards = cards_root.canonicalize().unwrap_or_else(|_| cards_root.to_path_buf());
    let c_hint = workspace_hint.canonicalize().unwrap_or_else(|_| workspace_hint.to_path_buf());
    if c_cards.starts_with(&c_hint) {
        return strip_win_verbatim(&c_hint);
    }
    if let Some(parent) = c_cards.parent() {
        return strip_win_verbatim(parent);
    }
    strip_win_verbatim(&c_cards)
}

pub(super) fn resolve_jailed_rel_path(base_dir: &Path, rel: &str, jail_root: &Path) -> Result<PathBuf, String> {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.len() > 260 || trimmed.contains('\0') {
        return Err("路径配置不合法".into());
    }
    let raw_p = Path::new(trimmed);
    if raw_p.is_absolute() || trimmed.contains(':') {
        return Err("外挂数据仓仅允许工作区内的相对路径".into());
    }
    let canon_base = strip_win_verbatim(&base_dir.canonicalize().unwrap_or_else(|_| base_dir.to_path_buf()));
    let canon_jail = strip_win_verbatim(&jail_root.canonicalize().unwrap_or_else(|_| jail_root.to_path_buf()));
    let candidate = normalize_lexical(&canon_base.join(raw_p));
    // Verify canonicalized nearest existing ancestor stays inside jail_root
    let mut probe = candidate.as_path();
    let mut suffix_parts = Vec::new();
    while !probe.exists() {
        let Some(name) = probe.file_name() else {
            return Err("路径超出工作区范围".into());
        };
        suffix_parts.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return Err("路径超出工作区范围".into());
        };
        probe = parent;
    }
    let canon_existing = strip_win_verbatim(&probe.canonicalize().map_err(|_| "路径解析失败".to_owned())?);
    if !canon_existing.starts_with(&canon_jail) {
        return Err("拒绝越界访问工作区外文件".into());
    }
    let mut rebuilt = canon_existing;
    for part in suffix_parts.into_iter().rev() {
        rebuilt.push(part);
    }
    if !rebuilt.starts_with(&canon_jail) {
        return Err("拒绝越界访问工作区外文件".into());
    }
    Ok(rebuilt)
}

// ==================== 会话本机媒体路径安全解析与系统打开（防越界、防可执行注入） ====================

pub(super) fn parse_local_file_reference(raw: &str) -> Option<PathBuf> {
    let mut s = raw.trim();
    if s.is_empty() || s.contains('\0') {
        return None;
    }
    if let Some((head, _)) = s.split_once('#') {
        s = head;
    }
    if let Some((head, _)) = s.split_once('?') {
        s = head;
    }
    let decoded = if let Some(rest) = s
        .strip_prefix("file:///")
        .or_else(|| s.strip_prefix("FILE:///"))
    {
        let dec = percent_decode(rest);
        // Windows: file:///C:/foo -> C:/foo ; Unix: file:///home/foo -> /home/foo
        if dec.len() >= 2 && dec.as_bytes()[0].is_ascii_alphabetic() && dec.as_bytes()[1] == b':' {
            dec
        } else if cfg!(windows) {
            dec
        } else {
            format!("/{dec}")
        }
    } else if let Some(rest) = s
        .strip_prefix("file://")
        .or_else(|| s.strip_prefix("FILE://"))
    {
        percent_decode(rest)
    } else {
        s.to_owned()
    };
    let t = decoded.trim();
    if t.is_empty() {
        return None;
    }
    Some(PathBuf::from(t))
}

pub(super) fn allowed_local_roots(cards_root: &Path, workspace_root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for p in [workspace_root.to_path_buf(), cards_root.to_path_buf(), env::temp_dir()] {
        if let Ok(c) = p.canonicalize() {
            roots.push(strip_win_verbatim(&c));
        }
    }
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from);
    if let Some(h) = home {
        for sub in [".gemini", ".claude", ".codex", "Downloads"] {
            let cand = h.join(sub);
            if let Ok(c) = cand.canonicalize() {
                roots.push(strip_win_verbatim(&c));
            }
        }
    }
    roots
}

pub(super) fn resolve_allowed_local_file(
    cards_root: &Path,
    workspace_root: &Path,
    card_id: Option<&str>,
    raw: &str,
) -> Option<PathBuf> {
    let parsed = parse_local_file_reference(raw)?;
    let candidate = if parsed.is_absolute() {
        parsed
    } else {
        let rel = raw.trim().trim_start_matches("./").trim_start_matches('/');
        if !is_safe_rel_path(rel) {
            return None;
        }
        let mut tries = Vec::new();
        if let Some(cid) = card_id.filter(|c| is_safe_slug(c)) {
            if let Some(cdir) = resolve_card_dir(cards_root, cid) {
                tries.push(cdir.join(rel));
            }
        }
        tries.push(cards_root.join(rel));
        tries.push(workspace_root.join(rel));
        tries.into_iter().find(|p| p.is_file())?
    };
    let canon = candidate.canonicalize().ok()?;
    if !canon.is_file() {
        return None;
    }
    let clean = strip_win_verbatim(&canon);
    let roots = allowed_local_roots(cards_root, workspace_root);
    if roots.iter().any(|r| clean.starts_with(r)) {
        Some(canon)
    } else {
        None
    }
}

pub fn open_local_file_in_os(
    cards_root: &Path,
    runs_root: &Path,
    card_id: Option<&str>,
    raw_path: &str,
    reveal: bool,
) -> Result<Value, String> {
    let ws_hint = runs_root.parent().unwrap_or(runs_root);
    let workspace_root = resolve_workspace_root(cards_root, ws_hint);
    let canon = resolve_allowed_local_file(cards_root, &workspace_root, card_id, raw_path)
        .ok_or_else(|| "文件不存在或不在允许打开的工作区/临时目录范围内".to_owned())?;
    let clean = strip_win_verbatim(&canon);

    if !reveal {
        let ext = clean
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(
            ext.as_str(),
            "exe" | "bat" | "cmd" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "wsh" | "msi"
                | "msp" | "com" | "scr" | "hta" | "cpl" | "pif" | "reg" | "sh" | "command" | "app"
        ) {
            return Err("安全限制：禁止通过聊天链接直接执行脚本或可执行文件（请使用「打开所在文件夹」查看）".into());
        }
    }

    #[cfg(windows)]
    {
        let mut cmd = Command::new("explorer.exe");
        if reveal {
            cmd.arg(format!("/select,{}", clean.display()));
        } else {
            cmd.arg(&clean);
        }
        cmd.spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        if reveal {
            cmd.arg("-R");
        }
        cmd.arg(&clean);
        cmd.spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let target = if reveal {
            clean.parent().unwrap_or(&clean).to_path_buf()
        } else {
            clean.clone()
        };
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("调起系统文件查看器失败：{e}"))?;
    }

    Ok(json!({
        "ok": true,
        "path": clean.to_string_lossy(),
        "reveal": reveal,
    }))
}

pub(super) fn now_epoch_secs_local() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub(super) fn atomic_write_json_local(path: &Path, val: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| format!("序列化 JSON 失败：{e}"))?;
    let tmp = path.with_extension(format!("json.tmp.{}", MEDIA_SEQ.fetch_add(1, Ordering::Relaxed)));
    fs::write(&tmp, &bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            fs::write(path, &bytes).map_err(|e| format!("写入目标文件失败：{e}"))?;
        }
    }
    Ok(())
}

/// 当作者、AI 管家或检查点回溯合法修改了卡带 `card.json` 后，同步刷新 `author.json` 中的该卡带摘要，
/// 防止重启开发台时误报 `card.changed` 导致画布空白。
pub fn sync_card_digest_in_config(config_path: &Path, card_id: &str, new_digest: &str) -> bool {
    if card_id.trim().is_empty() || new_digest.trim().is_empty() {
        return false;
    }
    let Ok(raw) = fs::read_to_string(config_path) else {
        return false;
    };
    let Ok(mut doc) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    let mut changed = false;
    if let Some(arr) = doc.get_mut("cards").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if item["id"].as_str() == Some(card_id) {
                if item["digest"].as_str() != Some(new_digest) {
                    item["digest"] = Value::String(new_digest.to_owned());
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return false;
    }
    let Ok(bytes) = serde_json::to_vec_pretty(&doc) else {
        return false;
    };
    let tmp = config_path.with_extension(format!("json.tmp.{}", std::process::id()));
    if fs::write(&tmp, &bytes).is_ok() {
        if fs::rename(&tmp, config_path).is_err() {
            let _ = fs::remove_file(&tmp);
            return fs::write(config_path, &bytes).is_ok();
        }
        return true;
    }
    false
}
