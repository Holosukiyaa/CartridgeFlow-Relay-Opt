//! R4 运行实例与管家 · 不可变版本槽热更新与金丝雀自动回滚原语（严禁覆盖 data/ 与 *.db）。

use super::DesktopCard;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

// =========================================================================
// 不可变版本槽热更新与金丝雀自动回滚原语（纯本房内部实现，严禁覆盖 data/ 与 *.db）
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseHistoryItem {
    pub rev_id: String,
    pub digest: String,
    pub released_at_epoch: u64,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleasePointer {
    pub schema: String,
    pub card_id: String,
    pub current_rev: String,
    #[serde(default)]
    pub previous_rev: Option<String>,
    pub digest: String,
    #[serde(default = "default_canary_healthy")]
    pub canary_status: String, // "verifying" | "healthy" | "rolled_back"
    #[serde(default)]
    pub canary_failures: u32,
    #[serde(default = "default_canary_max_failures")]
    pub canary_max_failures: u32,
    #[serde(default)]
    pub released_at_epoch: u64,
    #[serde(default)]
    pub rollback_reason: Option<String>,
    #[serde(default)]
    pub history: Vec<ReleaseHistoryItem>,
}

fn default_canary_healthy() -> String {
    "healthy".into()
}

fn default_canary_max_failures() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingReleaseRecord {
    pub schema: String,
    pub card_id: String,
    pub target_rev: String,
    pub digest: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub requested_at_epoch: u64,
    #[serde(default)]
    pub note: String,
}

pub fn is_protected_runtime_rel(rel: &str) -> bool {
    let norm = rel.replace('\\', "/").to_ascii_lowercase();
    let trimmed = norm.trim_start_matches("./").trim_start_matches('/');
    trimmed == "data"
        || trimmed.starts_with("data/")
        || trimmed == "out"
        || trimmed.starts_with("out/")
        || trimmed == "cache"
        || trimmed.starts_with("cache/")
        || trimmed == "releases"
        || trimmed.starts_with("releases/")
        || trimmed.ends_with(".db")
        || trimmed.ends_with(".db-wal")
        || trimmed.ends_with(".db-shm")
        || trimmed.ends_with(".local.json")
        || trimmed.ends_with(".env")
        || trimmed.ends_with(".pem")
        || trimmed.contains("probe_token")
        || trimmed.contains("vps_probe")
}

fn is_safe_release_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 240 || rel.starts_with('/') || rel.starts_with('\\') || rel.contains('\0') {
        return false;
    }
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(':') {
            return false;
        }
    }
    true
}

pub fn releases_dir_for_card(cards_root: &Path, card_id: &str) -> PathBuf {
    cards_root.join("_releases").join(card_id)
}

pub fn read_release_pointer(cards_root: &Path, card_id: &str) -> Option<ReleasePointer> {
    let p = releases_dir_for_card(cards_root, card_id).join("active_release.json");
    let raw = std::fs::read(&p).ok()?;
    serde_json::from_slice::<ReleasePointer>(&raw).ok()
}

pub fn write_release_pointer(
    cards_root: &Path,
    ptr: &ReleasePointer,
    write_atomic: &dyn Fn(&Path, &[u8]) -> Result<(), String>,
) -> Result<(), String> {
    let p = releases_dir_for_card(cards_root, &ptr.card_id).join("active_release.json");
    let bytes = serde_json::to_vec_pretty(ptr).map_err(|e| e.to_string())?;
    write_atomic(&p, &bytes)
}

pub fn read_pending_release(cards_root: &Path, card_id: &str) -> Option<PendingReleaseRecord> {
    let p = releases_dir_for_card(cards_root, card_id).join("pending_release.json");
    let raw = std::fs::read(&p).ok()?;
    serde_json::from_slice::<PendingReleaseRecord>(&raw).ok()
}

pub fn list_pending_release_card_ids(cards_root: &Path) -> Vec<String> {
    let base = cards_root.join("_releases");
    let Ok(rd) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() && p.join("pending_release.json").is_file() {
            if let Some(cid) = p.file_name().and_then(|s| s.to_str()) {
                out.push(cid.to_owned());
            }
        }
    }
    out.sort();
    out
}

pub fn list_card_releases(cards_root: &Path, cards: &[DesktopCard], filter_card_id: Option<&str>) -> Value {
    let mut items = Vec::new();
    for c in cards {
        if let Some(f) = filter_card_id
            && c.id != f
        {
            continue;
        }
        let ptr = read_release_pointer(cards_root, &c.id);
        let pending = read_pending_release(cards_root, &c.id);
        let mut available_revs = Vec::new();
        let rdir = releases_dir_for_card(cards_root, &c.id);
        if let Ok(rd) = std::fs::read_dir(&rdir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() && p.join("card.json").is_file() {
                    if let Some(rn) = p.file_name().and_then(|s| s.to_str()) {
                        let meta_path = p.join("release_meta.json");
                        let meta = std::fs::read_to_string(&meta_path)
                            .ok()
                            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
                        available_revs.push(json!({
                            "rev_id": rn,
                            "digest": meta.as_ref().and_then(|m| m["digest"].as_str()).unwrap_or(""),
                            "created_at_epoch": meta.as_ref().and_then(|m| m["created_at_epoch"].as_u64()).unwrap_or(0),
                            "note": meta.as_ref().and_then(|m| m["note"].as_str()).unwrap_or(""),
                        }));
                    }
                }
            }
        }
        available_revs.sort_by(|a, b| {
            b["created_at_epoch"]
                .as_u64()
                .unwrap_or(0)
                .cmp(&a["created_at_epoch"].as_u64().unwrap_or(0))
                .then_with(|| b["rev_id"].as_str().unwrap_or("").cmp(a["rev_id"].as_str().unwrap_or("")))
        });
        items.push(json!({
            "card_id": c.id,
            "title": c.title,
            "active_digest": c.digest,
            "current_rev": ptr.as_ref().map(|p| p.current_rev.clone()),
            "previous_rev": ptr.as_ref().and_then(|p| p.previous_rev.clone()),
            "canary_status": ptr.as_ref().map(|p| p.canary_status.clone()).unwrap_or_else(|| "legacy".into()),
            "canary_failures": ptr.as_ref().map(|p| p.canary_failures).unwrap_or(0),
            "canary_max_failures": ptr.as_ref().map(|p| p.canary_max_failures).unwrap_or(2),
            "released_at_epoch": ptr.as_ref().map(|p| p.released_at_epoch).unwrap_or(0),
            "rollback_reason": ptr.as_ref().and_then(|p| p.rollback_reason.clone()),
            "pending_release": pending,
            "history": ptr.as_ref().map(|p| p.history.clone()).unwrap_or_default(),
            "available_revs": available_revs,
        }));
    }
    json!({
        "ok": true,
        "releases": items,
    })
}

fn collect_non_protected_files_under(base: &Path, cur: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(rd) = std::fs::read_dir(cur) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with('.') || name == "__pycache__" || name == "release_meta.json" {
            continue;
        }
        let Ok(rel) = p.strip_prefix(base) else { continue };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if is_protected_runtime_rel(&rel_str) {
            continue;
        }
        if p.is_dir() {
            collect_non_protected_files_under(base, &p, out);
        } else if p.is_file() {
            if let Ok(bytes) = std::fs::read(&p) {
                if bytes.len() <= 16 * 1024 * 1024 {
                    out.push((rel_str, bytes));
                }
            }
        }
    }
}

/// 清理生产卡带目录中已从目标版本移除的陈旧非受保护文件，严格不动 `data/`、`*.db` 与隐藏文件。
fn remove_stale_non_protected_files(base: &Path, cur: &Path, keep_rels: &BTreeSet<String>) {
    let Ok(rd) = std::fs::read_dir(cur) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with('.') || name == "__pycache__" || name == "release_meta.json" {
            continue;
        }
        let Ok(rel) = p.strip_prefix(base) else { continue };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if is_protected_runtime_rel(&rel_str) {
            continue;
        }
        if p.is_dir() {
            remove_stale_non_protected_files(base, &p, keep_rels);
            if std::fs::read_dir(&p)
                .ok()
                .is_some_and(|mut it| it.next().is_none())
            {
                let _ = std::fs::remove_dir(&p);
            }
        } else if p.is_file() && !keep_rels.contains(&rel_str) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// 清理 `_releases/<card_id>/` 下过旧的 `rev-*` 目录：始终保留 `current_rev`、`previous_rev`、`pending_release` 以及最近 `max_keep` 个版本槽。
pub fn prune_old_release_revs(cards_root: &Path, card_id: &str, max_keep: usize) {
    let rdir = releases_dir_for_card(cards_root, card_id);
    let Ok(rd) = std::fs::read_dir(&rdir) else { return };

    let mut keep = BTreeSet::new();
    if let Some(ptr) = read_release_pointer(cards_root, card_id) {
        keep.insert(ptr.current_rev);
        if let Some(prev) = ptr.previous_rev {
            keep.insert(prev);
        }
    }
    if let Some(pending) = read_pending_release(cards_root, card_id) {
        keep.insert(pending.target_rev);
    }

    let mut rev_dirs: Vec<(u64, String, PathBuf)> = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if !name.starts_with("rev-") {
            continue;
        }
        let created = std::fs::read_to_string(p.join("release_meta.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|m| m["created_at_epoch"].as_u64())
            .unwrap_or(0);
        rev_dirs.push((created, name.to_owned(), p));
    }

    rev_dirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, name, _) in rev_dirs.iter().take(max_keep) {
        keep.insert(name.clone());
    }
    for (_, name, path) in rev_dirs {
        if !keep.contains(&name) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// 将不可变版本槽 `_releases/<card_id>/<target_rev>/` 原子激活至生产目录 `<cards_root>/<card_id>/`、
/// 同步 `bindings.json`、`runtime.json` 与 `active_release.json`，严禁触碰 `data/` 与 `*.db`。
#[allow(clippy::too_many_arguments)]
pub fn activate_release_rev_on_disk(
    config_path: &Path,
    cards_root: &Path,
    card_id: &str,
    target_rev: &str,
    is_rollback: bool,
    rollback_reason: Option<&str>,
    now_epoch: u64,
    validate_card_fn: &dyn Fn(&[u8]) -> Result<String, String>,
    write_atomic: &dyn Fn(&Path, &[u8]) -> Result<(), String>,
) -> Result<ReleasePointer, String> {
    if !is_safe_release_rel(card_id) || card_id.contains('/') || !is_safe_release_rel(target_rev) || target_rev.contains('/') {
        return Err("卡带 ID 或版本号非法".into());
    }
    let releases_card_root = releases_dir_for_card(cards_root, card_id);
    let rev_dir = releases_card_root.join(target_rev);
    let rev_card_path = rev_dir.join("card.json");
    if !rev_card_path.is_file() {
        return Err(format!("目标版本槽 `{target_rev}` 不存在或缺少 card.json"));
    }
    let card_bytes = std::fs::read(&rev_card_path).map_err(|e| format!("读取目标版本 card.json 失败：{e}"))?;
    let verified_digest = validate_card_fn(&card_bytes)?;
    let card_doc: Value = serde_json::from_slice(&card_bytes).map_err(|e| format!("解析目标版本 card.json 失败：{e}"))?;
    let rev_meta: Value = std::fs::read_to_string(rev_dir.join("release_meta.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));

    let target_card_dir = cards_root.join(card_id);
    let mut existing_ptr = read_release_pointer(cards_root, card_id);

    // 若尚无版本指针且生产目录已存在旧版，自动备份为 baseline 以保障随时可回滚
    if existing_ptr.is_none() && target_card_dir.join("card.json").is_file() {
        let base_rev = format!("rev-baseline-{now_epoch}");
        let base_dir = releases_card_root.join(&base_rev);
        if std::fs::create_dir_all(&base_dir).is_ok() {
            let mut old_files = Vec::new();
            collect_non_protected_files_under(&target_card_dir, &target_card_dir, &mut old_files);
            let mut rel_names = Vec::new();
            for (rel, bytes) in old_files {
                if write_atomic(&base_dir.join(&rel), &bytes).is_ok() {
                    rel_names.push(rel);
                }
            }
            let old_digest = std::fs::read(&target_card_dir.join("card.json"))
                .ok()
                .and_then(|b| validate_card_fn(&b).ok())
                .unwrap_or_default();
            let old_rt: Value = std::fs::read_to_string(config_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({}));
            let old_card_entry = old_rt["cards"]
                .as_array()
                .and_then(|arr| arr.iter().find(|c| c["id"].as_str() == Some(card_id)));
            let old_view = old_card_entry
                .map(|c| json!({
                    "inputs": c.get("inputs").cloned().unwrap_or_else(|| json!([])),
                    "fixed_inputs": c.get("fixed_inputs").cloned().unwrap_or_else(|| json!({})),
                    "outputs": c.get("outputs").cloned().unwrap_or_else(|| json!([])),
                }))
                .unwrap_or_else(|| json!({"inputs": [], "fixed_inputs": {}, "outputs": []}));
            let mut old_roles_snap = Map::new();
            if let Some(b_str) = old_rt["bindings"].as_str() {
                let bp = PathBuf::from(b_str);
                let b_path = if bp.is_absolute() { bp } else { config_path.parent().unwrap_or_else(|| Path::new(".")).join(bp) };
                if let Ok(raw_b) = std::fs::read_to_string(&b_path)
                    && let Ok(b_doc) = serde_json::from_str::<Value>(&raw_b)
                    && let Some(roles) = b_doc["roles"].as_object()
                    && let Ok(old_c_doc) = std::fs::read(&target_card_dir.join("card.json")).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
                    && let Some(tools) = old_c_doc["tools"].as_object()
                {
                    for t in tools.values() {
                        if let Some(rn) = t["role"].as_str()
                            && let Some(spec) = roles.get(rn)
                        {
                            old_roles_snap.insert(rn.to_owned(), spec.clone());
                        }
                    }
                }
            }
            let base_meta = json!({
                "schema": "relay.release-meta/1",
                "rev_id": base_rev,
                "card_id": card_id,
                "title": old_card_entry.and_then(|c| c["title"].as_str()).unwrap_or(card_id),
                "digest": old_digest,
                "view": old_view,
                "files": rel_names,
                "bindings_roles": Value::Object(old_roles_snap),
                "created_at_epoch": now_epoch,
                "note": "热更新前自动归档基线",
            });
            let _ = write_atomic(
                &base_dir.join("release_meta.json"),
                &serde_json::to_vec_pretty(&base_meta).unwrap_or_default(),
            );
            existing_ptr = Some(ReleasePointer {
                schema: "relay.release-pointer/1".into(),
                card_id: card_id.to_owned(),
                current_rev: base_rev.clone(),
                previous_rev: None,
                digest: old_digest.clone(),
                canary_status: "healthy".into(),
                canary_failures: 0,
                canary_max_failures: 2,
                released_at_epoch: now_epoch,
                rollback_reason: None,
                history: vec![ReleaseHistoryItem {
                    rev_id: base_rev,
                    digest: old_digest,
                    released_at_epoch: now_epoch,
                    note: "热更新前自动归档基线".into(),
                    status: "healthy".into(),
                }],
            });
        }
    }

    // 同步版本槽内所有非运行态文件到 `<cards_root>/<card_id>/`（严格不动 data/ 与 *.db），并清理旧版遗留的非受保护文件
    std::fs::create_dir_all(&target_card_dir).map_err(|e| format!("创建生产卡带目录失败：{e}"))?;
    let mut rev_files = Vec::new();
    collect_non_protected_files_under(&rev_dir, &rev_dir, &mut rev_files);
    let mut keep_rels = BTreeSet::new();
    for (rel, bytes) in &rev_files {
        if !is_safe_release_rel(rel) || is_protected_runtime_rel(rel) {
            continue;
        }
        write_atomic(&target_card_dir.join(rel), bytes)?;
        keep_rels.insert(rel.clone());
    }
    remove_stale_non_protected_files(&target_card_dir, &target_card_dir, &keep_rels);

    // 读取并原子更新 runtime.json 与 bindings.json
    let runtime_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    let raw_rt = std::fs::read_to_string(config_path).map_err(|e| format!("读取 runtime.json 失败：{e}"))?;
    let mut rt_doc: Value = serde_json::from_str(&raw_rt).map_err(|e| format!("解析 runtime.json 失败：{e}"))?;

    if let Some(roles_obj) = rev_meta.get("bindings_roles").and_then(Value::as_object)
        && !roles_obj.is_empty()
    {
        let dst_b_path = rt_doc["bindings"]
            .as_str()
            .map(|s| {
                let p = PathBuf::from(s);
                if p.is_absolute() { p } else { runtime_dir.join(p) }
            })
            .unwrap_or_else(|| runtime_dir.join("bindings.json"));
        let mut dst_b_doc: Value = std::fs::read_to_string(&dst_b_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|v: &Value| v.is_object() && v["roles"].is_object())
            .unwrap_or_else(|| {
                json!({
                    "schema": "relay.bindings/1",
                    "timeout_ms": rev_meta["bindings_timeout_ms"].as_u64().unwrap_or(60000),
                    "roles": {}
                })
            });
        if let Some(dst_roles) = dst_b_doc["roles"].as_object_mut() {
            for (k, v) in roles_obj {
                dst_roles.insert(k.clone(), v.clone());
            }
        }
        write_atomic(
            &dst_b_path,
            &serde_json::to_vec_pretty(&dst_b_doc).map_err(|e| e.to_string())?,
        )?;
        let clean_b = dst_b_path.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
        rt_doc["bindings"] = json!(clean_b);
    }

    let existing_entry = rt_doc["cards"]
        .as_array()
        .and_then(|arr| arr.iter().find(|c| c["id"].as_str() == Some(card_id)))
        .cloned();
    let title = rev_meta["title"]
        .as_str()
        .or_else(|| card_doc["title"].as_str())
        .or_else(|| existing_entry.as_ref().and_then(|e| e["title"].as_str()))
        .unwrap_or(card_id)
        .to_owned();
    let view_obj = rev_meta.get("view").filter(|v| v.is_object());
    let inputs = view_obj
        .and_then(|v| v.get("inputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("inputs")).cloned())
        .unwrap_or_else(|| json!([]));
    let fixed_inputs = view_obj
        .and_then(|v| v.get("fixed_inputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("fixed_inputs")).cloned())
        .unwrap_or_else(|| json!({}));
    let outputs = view_obj
        .and_then(|v| v.get("outputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("outputs")).cloned())
        .unwrap_or_else(|| json!([]));

    let new_entry = json!({
        "id": card_id,
        "title": title,
        "path": format!("{card_id}/card.json"),
        "digest": verified_digest,
        "inputs": inputs,
        "fixed_inputs": fixed_inputs,
        "outputs": outputs,
    });
    if !rt_doc["cards"].is_array() {
        rt_doc["cards"] = json!([]);
    }
    if let Some(arr) = rt_doc["cards"].as_array_mut() {
        if let Some(slot) = arr.iter_mut().find(|c| c["id"].as_str() == Some(card_id)) {
            *slot = new_entry;
        } else {
            arr.push(new_entry);
        }
    }
    write_atomic(
        config_path,
        &serde_json::to_vec_pretty(&rt_doc).map_err(|e| e.to_string())?,
    )?;

    let prev_rev = existing_ptr
        .as_ref()
        .map(|p| p.current_rev.clone())
        .filter(|r| r != target_rev);
    let mut history = existing_ptr.as_ref().map(|p| p.history.clone()).unwrap_or_default();
    let canary_status = if is_rollback {
        "rolled_back".to_owned()
    } else if prev_rev.is_some() {
        "verifying".to_owned()
    } else {
        "healthy".to_owned()
    };
    let note = if is_rollback {
        rollback_reason
            .map(|r| format!("回滚至此版本（原因：{r}）"))
            .unwrap_or_else(|| "手动回滚至此版本".into())
    } else {
        rev_meta["note"].as_str().unwrap_or("热更新上线").to_owned()
    };
    history.push(ReleaseHistoryItem {
        rev_id: target_rev.to_owned(),
        digest: verified_digest.clone(),
        released_at_epoch: now_epoch,
        note,
        status: canary_status.clone(),
    });
    if history.len() > 24 {
        let excess = history.len() - 24;
        history.drain(0..excess);
    }

    let next_ptr = ReleasePointer {
        schema: "relay.release-pointer/1".into(),
        card_id: card_id.to_owned(),
        current_rev: target_rev.to_owned(),
        previous_rev: prev_rev,
        digest: verified_digest,
        canary_status,
        canary_failures: 0,
        canary_max_failures: existing_ptr.as_ref().map(|p| p.canary_max_failures).unwrap_or(2),
        released_at_epoch: now_epoch,
        rollback_reason: if is_rollback {
            rollback_reason.map(str::to_owned)
        } else {
            None
        },
        history,
    };
    write_release_pointer(cards_root, &next_ptr, write_atomic)?;
    let _ = std::fs::remove_file(releases_card_root.join("pending_release.json"));
    prune_old_release_revs(cards_root, card_id, 10);
    Ok(next_ptr)
}

/// 远程/脚本推送文件包写入不可变版本槽并登记 `pending_release.json`（供 Linux B6 `POST /api/deploy-release` 调用）。
#[allow(clippy::too_many_arguments)]
pub fn stage_remote_bundle_release(
    cards_root: &Path,
    card_id: &str,
    files: &[(String, Vec<u8>)],
    view: Option<&Value>,
    note: Option<&str>,
    now_epoch: u64,
    validate_card_fn: &dyn Fn(&[u8]) -> Result<String, String>,
    write_atomic: &dyn Fn(&Path, &[u8]) -> Result<(), String>,
) -> Result<PendingReleaseRecord, String> {
    if !is_safe_release_rel(card_id) || card_id.contains('/') {
        return Err("卡带 ID 非法".into());
    }
    let card_bytes = files
        .iter()
        .find(|(rel, _)| rel.replace('\\', "/") == "card.json")
        .map(|(_, b)| b.as_slice())
        .ok_or_else(|| "发布包缺少 card.json".to_owned())?;
    let digest = validate_card_fn(card_bytes)?;
    let card_doc: Value = serde_json::from_slice(card_bytes).map_err(|e| format!("解析 card.json 失败：{e}"))?;
    let declared_id = card_doc["id"].as_str().unwrap_or("");
    if declared_id != card_id {
        return Err(format!("card.json 声明的 id `{declared_id}` 与目标 `{card_id}` 不一致"));
    }
    let title = card_doc["title"].as_str().unwrap_or(card_id).to_owned();
    let rev_id = format!(
        "rev-{now_epoch}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_millis())
            .unwrap_or(0)
    );
    let releases_card_root = releases_dir_for_card(cards_root, card_id);
    let rev_dir = releases_card_root.join(&rev_id);
    std::fs::create_dir_all(&rev_dir).map_err(|e| format!("创建版本槽目录失败：{e}"))?;
    let mut written_files = Vec::new();
    for (rel, data) in files {
        let clean_rel = rel.replace('\\', "/");
        if !is_safe_release_rel(&clean_rel) || is_protected_runtime_rel(&clean_rel) {
            continue;
        }
        write_atomic(&rev_dir.join(&clean_rel), data)?;
        written_files.push(clean_rel);
    }
    let meta = json!({
        "schema": "relay.release-meta/1",
        "rev_id": rev_id,
        "card_id": card_id,
        "title": title,
        "digest": digest,
        "view": view.cloned().unwrap_or(Value::Null),
        "files": written_files,
        "bindings_roles": {},
        "created_at_epoch": now_epoch,
        "note": note.unwrap_or("远程热更新推送"),
    });
    write_atomic(
        &rev_dir.join("release_meta.json"),
        &serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?,
    )?;
    let pending = PendingReleaseRecord {
        schema: "relay.pending-release/1".into(),
        card_id: card_id.to_owned(),
        target_rev: rev_id,
        digest,
        title,
        requested_at_epoch: now_epoch,
        note: note.unwrap_or("远程热更新推送").to_owned(),
    };
    write_atomic(
        &releases_card_root.join("pending_release.json"),
        &serde_json::to_vec_pretty(&pending).map_err(|e| e.to_string())?,
    )?;
    prune_old_release_revs(cards_root, card_id, 10);
    Ok(pending)
}
