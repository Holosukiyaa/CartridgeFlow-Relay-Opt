//! C3a 一键热部署到本机运行台工作区（不可变版本槽归档与在途零停机切换）。

use super::{DraftPackageSpec, EXPORT_SEQ, actual, validate_draft};
use crate::{card_rules, telemetry::TraceCollector};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{SystemTime, UNIX_EPOCH},
};

fn is_runtime_live(runs_root: &Path) -> bool {
    let lock_path = runs_root.join("lock");
    if !lock_path.is_file() {
        return false;
    }
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&lock_path) else {
        return false;
    };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

fn remap_role_spec_to_target(
    role_spec: &Value,
    source_card_dir: &Path,
    target_card_dir: &Path,
) -> Value {
    let mut out = role_spec.clone();
    let src_clean = source_card_dir
        .canonicalize()
        .unwrap_or_else(|_| source_card_dir.to_path_buf())
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let src_raw = source_card_dir
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let dst_clean = target_card_dir
        .canonicalize()
        .unwrap_or_else(|_| target_card_dir.to_path_buf())
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let remap_one = |raw: &str| -> String {
        let norm = raw.trim_start_matches(r"\\?\").replace('\\', "/");
        for prefix in [&src_clean, &src_raw] {
            let p = prefix.trim_end_matches('/');
            if p.is_empty() {
                continue;
            }
            let eq = if cfg!(windows) {
                norm.to_ascii_lowercase().starts_with(&(p.to_ascii_lowercase() + "/"))
            } else {
                norm.starts_with(&(p.to_owned() + "/"))
            };
            if eq {
                let tail = &norm[p.len() + 1..];
                return PathBuf::from(&dst_clean)
                    .join(tail)
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_owned();
            }
        }
        raw.to_owned()
    };
    if let Some(arr) = out.get_mut("args").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if let Some(s) = item.as_str() {
                let mapped = remap_one(s);
                if mapped != s {
                    *item = Value::String(mapped);
                }
            }
        }
    }
    if let Some(cmd) = out.get("command").and_then(Value::as_str) {
        let mapped = remap_one(cmd);
        if mapped != cmd {
            out["command"] = Value::String(mapped);
        }
    }
    out
}

fn is_protected_runtime_rel(rel: &str) -> bool {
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
        || trimmed == "_releases"
        || trimmed.starts_with("_releases/")
        || trimmed.ends_with(".db")
        || trimmed.ends_with(".db-wal")
        || trimmed.ends_with(".db-shm")
        || trimmed.ends_with(".local.json")
        || trimmed.ends_with(".env")
        || trimmed.ends_with(".pem")
        || trimmed.contains("probe_token")
        || trimmed.contains("vps_probe")
}

/// 一键部署当前草稿到本机运行台工作区（不可变版本槽归档 + 在途运行台自动走 pending_release 零停机切换，绝不覆盖 data/ 持久化库）。
pub fn deploy_draft_to_runtime(
    spec: &DraftPackageSpec,
    source_card_dir: &Path,
    author_config_path: &Path,
    author_bindings_path: Option<&Path>,
    explicit_runtime_config: Option<&Path>,
    trace: Option<&TraceCollector>,
) -> Result<Value, String> {
    let validation = validate_draft(spec, trace);
    if validation["valid"] != true {
        let msg = validation["error"]["message"]
            .as_str()
            .unwrap_or("草稿校验未通过");
        return Err(format!("部署中止：{msg}"));
    }

    let card_id = spec.card["id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "卡带缺少有效 id".to_owned())?
        .to_owned();
    let card_title = spec.card["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&card_id)
        .to_owned();
    let digest = validation["digest"]
        .as_str()
        .ok_or_else(|| "无法获取卡带指纹".to_owned())?
        .to_owned();
    let plan: Vec<String> = validation["plan"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let view = &validation["view"];

    // 定位目标运行台配置：优先显式路径 -> 同级 runtime-desk / runtime-gui / live-runtime -> target/live-runtime -> 自动创建同级 runtime-desk/
    let author_dir = author_config_path.parent().unwrap_or_else(|| Path::new("."));
    let workspace_parent = author_dir.parent().unwrap_or(author_dir);
    let runtime_cfg_path = if let Some(explicit) = explicit_runtime_config {
        explicit.to_path_buf()
    } else {
        let sibling_desk = workspace_parent.join("runtime-desk").join("runtime.json");
        let sibling_gui = workspace_parent.join("runtime-gui").join("runtime.json");
        let sibling_live = workspace_parent.join("live-runtime").join("runtime.json");
        let ws_live_rt = workspace_parent
            .join("target")
            .join("live-runtime")
            .join("runtime.json");
        let author_live_rt = author_dir
            .join("target")
            .join("live-runtime")
            .join("runtime.json");
        if sibling_desk.is_file() {
            sibling_desk
        } else if sibling_gui.is_file() {
            sibling_gui
        } else if sibling_live.is_file() {
            sibling_live
        } else if ws_live_rt.is_file() {
            ws_live_rt
        } else if author_live_rt.is_file() {
            author_live_rt
        } else {
            sibling_desk
        }
    };
    let runtime_dir = runtime_cfg_path.parent().unwrap_or(workspace_parent).to_path_buf();
    std::fs::create_dir_all(&runtime_dir).map_err(|e| format!("创建运行台目录失败：{e}"))?;

    // 读取或初始化 runtime.json
    let mut rt_doc: Value = std::fs::read_to_string(&runtime_cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &Value| v.is_object())
        .unwrap_or_else(|| {
            let cards_r = runtime_dir.join("payload");
            let runs_r = runtime_dir.join("runs");
            json!({
                "schema": "relay.desktop/1",
                "cards_root": cards_r.to_string_lossy().trim_start_matches(r"\\?\"),
                "runs_root": runs_r.to_string_lossy().trim_start_matches(r"\\?\"),
                "bindings": Value::Null,
                "cards": []
            })
        });

    let rt_cards_root = rt_doc["cards_root"]
        .as_str()
        .map(|s| {
            let p = PathBuf::from(s);
            if p.is_absolute() { p } else { runtime_dir.join(p) }
        })
        .unwrap_or_else(|| runtime_dir.join("payload"));
    let rt_runs_root = rt_doc["runs_root"]
        .as_str()
        .map(|s| {
            let p = PathBuf::from(s);
            if p.is_absolute() { p } else { runtime_dir.join(p) }
        })
        .unwrap_or_else(|| runtime_dir.join("runs"));
    std::fs::create_dir_all(&rt_cards_root).map_err(|e| format!("创建运行台卡带目录失败：{e}"))?;
    std::fs::create_dir_all(&rt_runs_root).map_err(|e| format!("创建运行台记录目录失败：{e}"))?;

    let target_card_dir = rt_cards_root.join(&card_id);
    let releases_card_root = rt_cards_root.join("_releases").join(&card_id);
    std::fs::create_dir_all(&releases_card_root)
        .map_err(|e| format!("创建版本槽目录失败：{e}"))?;

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seq = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let rev_id = format!("rev-{now_ts}-{seq}");
    let rev_dir = releases_card_root.join(&rev_id);
    std::fs::create_dir_all(&rev_dir).map_err(|e| format!("创建不可变版本快照目录失败：{e}"))?;

    // 收集并校验新版本快照（严格排除 data/ 等运行态持久化路径）
    let companions: Vec<(String, Vec<u8>)> = actual::collect_companion_files(source_card_dir)
        .into_iter()
        .filter(|(rel, _)| !is_protected_runtime_rel(rel))
        .collect();
    let manifest = actual::build_manifest_json(&spec.card, view, &companions)?;
    let readme = actual::build_readme_markdown(&spec.card, &plan, view, spec.steward_note.as_deref());
    let card_bytes = serde_json::to_vec_pretty(&spec.card).map_err(|e| e.to_string())?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;

    actual::atomic_write_bytes(&rev_dir.join("card.json"), &card_bytes)?;
    actual::atomic_write_bytes(&rev_dir.join("manifest.json"), &manifest_bytes)?;
    actual::atomic_write_bytes(&rev_dir.join("README.md"), readme.as_bytes())?;
    let mut deployed_files = vec!["README.md".to_owned(), "card.json".to_owned(), "manifest.json".to_owned()];
    for (rel, data) in &companions {
        let dst = rev_dir.join(rel);
        actual::atomic_write_bytes(&dst, data)?;
        deployed_files.push(rel.clone());
    }

    // 构造本卡带所需角色绑定快照（将指向作者开发目录的脚本路径重定向至生产目录，彻底物理隔离开发与生产）
    let mut card_roles_map = serde_json::Map::new();
    let mut bindings_timeout_ms: u64 = 60000;
    if let Some(src_b) = author_bindings_path.filter(|p| p.is_file()) {
        if let Ok(raw_b) = std::fs::read_to_string(src_b) {
            if let Ok(src_b_doc) = serde_json::from_str::<Value>(&raw_b) {
                bindings_timeout_ms = src_b_doc["timeout_ms"].as_u64().unwrap_or(60000);
                if let Some(src_roles) = src_b_doc["roles"].as_object() {
                    let needed_roles: std::collections::BTreeSet<String> = spec.card["tools"]
                        .as_object()
                        .map(|m| {
                            m.values()
                                .filter_map(|t| t["role"].as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    for role_name in needed_roles {
                        if let Some(role_spec) = src_roles.get(&role_name) {
                            let remapped = remap_role_spec_to_target(
                                role_spec,
                                source_card_dir,
                                &target_card_dir,
                            );
                            card_roles_map.insert(role_name, remapped);
                        }
                    }
                }
            }
        }
    }

    let release_meta = json!({
        "schema": "relay.release-meta/1",
        "rev_id": rev_id,
        "card_id": card_id,
        "title": card_title,
        "digest": digest,
        "view": view,
        "files": deployed_files,
        "bindings_roles": Value::Object(card_roles_map.clone()),
        "bindings_timeout_ms": bindings_timeout_ms,
        "created_at_epoch": now_ts,
        "note": spec.steward_note.as_deref().unwrap_or("作者设计台一键热发布"),
    });
    actual::atomic_write_bytes(
        &rev_dir.join("release_meta.json"),
        &serde_json::to_vec_pretty(&release_meta).map_err(|e| e.to_string())?,
    )?;

    let already_in_runtime = rt_doc["cards"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|c| c["id"].as_str() == Some(card_id.as_str())));
    let runtime_live = is_runtime_live(&rt_runs_root);

    // 情况 1：运行台正在 24h 活跃运行 -> 一律写 pending_release.json（无论在役更新还是全新卡带），
    // 绝不原地覆写正在执行的生产代码；由运行台 DesktopHost 在空闲或下一轮次边界原子切槽并热重载。
    if runtime_live {
        let pending = json!({
            "schema": "relay.pending-release/1",
            "card_id": card_id,
            "target_rev": rev_id,
            "digest": digest,
            "title": card_title,
            "requested_at_epoch": now_ts,
            "note": spec.steward_note.as_deref().unwrap_or("作者设计台一键热发布（待轮次边界无感切换）"),
        });
        actual::atomic_write_bytes(
            &releases_card_root.join("pending_release.json"),
            &serde_json::to_vec_pretty(&pending).map_err(|e| e.to_string())?,
        )?;
        let base_total = rt_doc["cards"].as_array().map(|a| a.len()).unwrap_or(0);
        let cards_total = if already_in_runtime { base_total } else { base_total + 1 };
        return Ok(json!({
            "ok": true,
            "card_id": card_id,
            "card_title": card_title,
            "digest": digest,
            "release_rev": rev_id,
            "deploy_mode": "staged_hot_update",
            "pending_activation": true,
            "files_count": deployed_files.len(),
            "cards_total": cards_total,
            "runtime_config": runtime_cfg_path.to_string_lossy().trim_start_matches(r"\\?\"),
            "runtime_dir": runtime_dir.to_string_lossy().trim_start_matches(r"\\?\"),
            "deployed_card_dir": target_card_dir.to_string_lossy().trim_start_matches(r"\\?\"),
            "release_dir": rev_dir.to_string_lossy().trim_start_matches(r"\\?\"),
        }));
    }

    // 情况 2：首次部署或运行台当前未运行 -> 先为旧版留存 baseline 回滚快照（若有），再直接落地生产槽并写 active_release.json
    let active_ptr_path = releases_card_root.join("active_release.json");
    let mut prev_rev: Option<String> = None;
    let mut history: Vec<Value> = Vec::new();
    if active_ptr_path.is_file() {
        if let Ok(raw_ptr) = std::fs::read_to_string(&active_ptr_path) {
            if let Ok(ptr_doc) = serde_json::from_str::<Value>(&raw_ptr) {
                prev_rev = ptr_doc["current_rev"].as_str().map(str::to_owned);
                if let Some(arr) = ptr_doc["history"].as_array() {
                    history = arr.clone();
                }
            }
        }
    } else if target_card_dir.join("card.json").is_file() {
        // 首次纳入版本槽管理：先将旧生产目录归档为 baseline，确保随时可一键回滚
        let base_rev = format!("rev-baseline-{now_ts}");
        let base_dir = releases_card_root.join(&base_rev);
        if std::fs::create_dir_all(&base_dir).is_ok() {
            let old_companions: Vec<(String, Vec<u8>)> = actual::collect_companion_files(&target_card_dir)
                .into_iter()
                .filter(|(rel, _)| !is_protected_runtime_rel(rel))
                .collect();
            let mut base_files = Vec::new();
            for fixed in ["card.json", "manifest.json", "README.md"] {
                let fp = target_card_dir.join(fixed);
                if let Ok(bytes) = std::fs::read(&fp) {
                    let _ = actual::atomic_write_bytes(&base_dir.join(fixed), &bytes);
                    base_files.push(fixed.to_owned());
                }
            }
            for (rel, data) in old_companions {
                if actual::atomic_write_bytes(&base_dir.join(&rel), &data).is_ok() {
                    base_files.push(rel);
                }
            }
            let old_digest = std::fs::read(&target_card_dir.join("card.json"))
                .ok()
                .and_then(|b| card_rules::validate_card_bytes(&b, None).ok())
                .and_then(|v| v.validation_json()["digest"].as_str().map(str::to_owned))
                .unwrap_or_default();
            let old_view = rt_doc["cards"]
                .as_array()
                .and_then(|arr| arr.iter().find(|c| c["id"].as_str() == Some(card_id.as_str())))
                .map(|c| json!({
                    "inputs": c.get("inputs").cloned().unwrap_or_else(|| json!([])),
                    "fixed_inputs": c.get("fixed_inputs").cloned().unwrap_or_else(|| json!({})),
                    "outputs": c.get("outputs").cloned().unwrap_or_else(|| json!([])),
                }))
                .unwrap_or_else(|| view.clone());
            let mut baseline_roles_map = serde_json::Map::new();
            let mut baseline_timeout_ms = bindings_timeout_ms;
            let rt_b_path = rt_doc["bindings"]
                .as_str()
                .map(|s| {
                    let p = PathBuf::from(s);
                    if p.is_absolute() { p } else { runtime_dir.join(p) }
                })
                .unwrap_or_else(|| runtime_dir.join("bindings.json"));
            if let Ok(raw_rt_b) = std::fs::read_to_string(&rt_b_path)
                && let Ok(rt_b_doc) = serde_json::from_str::<Value>(&raw_rt_b)
            {
                baseline_timeout_ms = rt_b_doc["timeout_ms"].as_u64().unwrap_or(bindings_timeout_ms);
                if let Some(rt_roles) = rt_b_doc["roles"].as_object() {
                    let old_card_doc: Value = std::fs::read_to_string(target_card_dir.join("card.json"))
                        .ok()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or(Value::Null);
                    let old_needed_roles: std::collections::BTreeSet<String> = old_card_doc["tools"]
                        .as_object()
                        .map(|m| {
                            m.values()
                                .filter_map(|t| t["role"].as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default();
                    for role_name in old_needed_roles {
                        if let Some(role_spec) = rt_roles.get(&role_name) {
                            baseline_roles_map.insert(role_name, role_spec.clone());
                        }
                    }
                }
            }
            let base_meta = json!({
                "schema": "relay.release-meta/1",
                "rev_id": base_rev,
                "card_id": card_id,
                "title": card_title,
                "digest": old_digest,
                "view": old_view,
                "files": base_files,
                "bindings_roles": Value::Object(baseline_roles_map),
                "bindings_timeout_ms": baseline_timeout_ms,
                "created_at_epoch": now_ts,
                "note": "历史基线自动归档",
            });
            let _ = actual::atomic_write_bytes(
                &base_dir.join("release_meta.json"),
                &serde_json::to_vec_pretty(&base_meta).unwrap_or_default(),
            );
            history.push(json!({
                "rev_id": base_rev,
                "digest": old_digest,
                "released_at_epoch": now_ts,
                "note": "历史基线自动归档",
                "status": "archived",
            }));
            prev_rev = Some(base_rev);
        }
    }

    std::fs::create_dir_all(&target_card_dir).map_err(|e| format!("创建部署卡带目录失败：{e}"))?;
    actual::atomic_write_bytes(&target_card_dir.join("card.json"), &card_bytes)?;
    actual::atomic_write_bytes(&target_card_dir.join("manifest.json"), &manifest_bytes)?;
    actual::atomic_write_bytes(&target_card_dir.join("README.md"), readme.as_bytes())?;
    for (rel, data) in &companions {
        let dst = target_card_dir.join(rel);
        actual::atomic_write_bytes(&dst, data)?;
    }

    // 合并 bindings.json（使用重定向到生产目录的角色快照）
    if !card_roles_map.is_empty() {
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
                    "timeout_ms": bindings_timeout_ms,
                    "roles": {}
                })
            });
        if let Some(dst_roles) = dst_b_doc["roles"].as_object_mut() {
            for (role_name, role_spec) in &card_roles_map {
                dst_roles.insert(role_name.clone(), role_spec.clone());
            }
        }
        actual::atomic_write_bytes(
            &dst_b_path,
            &serde_json::to_vec_pretty(&dst_b_doc).map_err(|e| e.to_string())?,
        )?;
        let clean_b = dst_b_path.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
        rt_doc["bindings"] = json!(clean_b);
    }

    // 原子更新 runtime.json 的 cards 条目
    let rel_card_path = format!("{card_id}/card.json");
    let new_entry = json!({
        "id": card_id,
        "title": card_title,
        "path": rel_card_path,
        "digest": digest,
        "inputs": view["inputs"],
        "fixed_inputs": view["fixed_inputs"],
        "outputs": view["outputs"],
    });
    if !rt_doc["cards"].is_array() {
        rt_doc["cards"] = json!([]);
    }
    let cards_total = if let Some(arr) = rt_doc["cards"].as_array_mut() {
        if let Some(existing) = arr.iter_mut().find(|c| c["id"].as_str() == Some(card_id.as_str())) {
            *existing = new_entry;
        } else {
            arr.push(new_entry);
        }
        arr.len()
    } else {
        1
    };

    actual::atomic_write_bytes(
        &runtime_cfg_path,
        &serde_json::to_vec_pretty(&rt_doc).map_err(|e| e.to_string())?,
    )?;

    let canary_status = if prev_rev.is_some() { "verifying" } else { "healthy" };
    history.push(json!({
        "rev_id": rev_id,
        "digest": digest,
        "released_at_epoch": now_ts,
        "note": spec.steward_note.as_deref().unwrap_or("作者设计台一键发布"),
        "status": canary_status,
    }));
    if history.len() > 20 {
        let excess = history.len() - 20;
        history.drain(0..excess);
    }
    let active_ptr = json!({
        "schema": "relay.release-pointer/1",
        "card_id": card_id,
        "current_rev": rev_id,
        "previous_rev": prev_rev,
        "digest": digest,
        "canary_status": canary_status,
        "canary_failures": 0,
        "canary_max_failures": 2,
        "released_at_epoch": now_ts,
        "rollback_reason": Value::Null,
        "history": history,
    });
    actual::atomic_write_bytes(
        &active_ptr_path,
        &serde_json::to_vec_pretty(&active_ptr).map_err(|e| e.to_string())?,
    )?;
    let _ = std::fs::remove_file(releases_card_root.join("pending_release.json"));

    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "card_title": card_title,
        "digest": digest,
        "release_rev": rev_id,
        "previous_rev": prev_rev,
        "deploy_mode": "direct_applied",
        "pending_activation": false,
        "files_count": deployed_files.len(),
        "cards_total": cards_total,
        "runtime_config": runtime_cfg_path.to_string_lossy().trim_start_matches(r"\\?\"),
        "runtime_dir": runtime_dir.to_string_lossy().trim_start_matches(r"\\?\"),
        "deployed_card_dir": target_card_dir.to_string_lossy().trim_start_matches(r"\\?\"),
        "release_dir": rev_dir.to_string_lossy().trim_start_matches(r"\\?\"),
    }))
}
