//! C3a 卡带编排与导出 · 连接入口：组合卡带规则校验(C1)、整包检查(C2a)、安全路径(B4)与轨迹(B5)，
//! 为作者开发台提供实时草稿校验与一键导出便携目录卡带包（带 C2a 闭环整包复验）。

#[path = "../code/impl.rs"]
mod actual;

use crate::{card_rules, pkg_inspect, safe_fs, telemetry::TraceCollector};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub use actual::{DraftPackageSpec, DraftViewInput, DraftViewOutput};

const CODE_PATH: &str = "studio/author_desk/author_studio/code/impl.rs";
static EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);

/// 实时校验作者在可视化编排器中编辑的卡带草稿（复用 C1 校验规则与 C2a 公开视图边界规则）。
pub fn validate_draft(spec: &DraftPackageSpec, trace: Option<&TraceCollector>) -> Value {
    if let Some(t) = trace {
        t.enter(
            "C3a",
            CODE_PATH,
            json!({"action": "validate_draft", "card_id": spec.card["id"]}),
        );
    }
    let card_bytes = match serde_json::to_vec_pretty(&spec.card) {
        Ok(b) => b,
        Err(e) => {
            if let Some(t) = trace {
                t.fail("C3a", CODE_PATH, "C3a", "draft.serialize", &e.to_string());
            }
            return json!({"valid": false, "error": {"code": "draft.serialize", "message": e.to_string()}});
        }
    };
    let card_val = match card_rules::validate_card_bytes(&card_bytes, trace) {
        Ok(card) => card.validation_json(),
        Err(err) => err.public_response(),
    };
    if card_val["valid"] != true {
        if let Some(t) = trace {
            t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "C1"}));
        }
        return json!({
            "valid": false,
            "stage": "card_rules",
            "card_validation": card_val,
            "error": card_val["error"],
        });
    }

    let view = match actual::build_view_object(&spec.card, &spec.view_inputs, &spec.view_outputs) {
        Ok(v) => v,
        Err(msg) => {
            if let Some(t) = trace {
                t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "view"}));
            }
            return json!({
                "valid": false,
                "stage": "view",
                "error": {"code": "view.invalid", "message": msg},
            });
        }
    };

    if let Err(err) = pkg_inspect::validate_desktop_view(&view, &spec.card) {
        if let Some(t) = trace {
            t.exit("C3a", CODE_PATH, json!({"valid": false, "stage": "view_contract"}));
        }
        return json!({
            "valid": false,
            "stage": "view",
            "error": {"code": err.code, "message": err.internal_reason},
        });
    }

    if let Some(t) = trace {
        t.exit(
            "C3a",
            CODE_PATH,
            json!({"valid": true, "digest": card_val["digest"], "plan": card_val["plan"]}),
        );
    }
    json!({
        "valid": true,
        "digest": card_val["digest"],
        "plan": card_val["plan"],
        "view": view,
        "card_validation": card_val,
    })
}

/// 一键导出标准便携目录卡带包（relay.package/1），写盘后立即调用 C2a 整包检查做闭环复验。
pub fn export_portable_package(
    spec: &DraftPackageSpec,
    source_cards_root: &Path,
    exports_parent_dir: &Path,
    trace: Option<&TraceCollector>,
) -> Result<Value, String> {
    if let Some(t) = trace {
        t.enter(
            "C3a",
            CODE_PATH,
            json!({"action": "export_portable_package", "card_id": spec.card["id"]}),
        );
    }

    let validation = validate_draft(spec, trace);
    if validation["valid"] != true {
        let msg = validation["error"]["message"]
            .as_str()
            .unwrap_or("草稿校验未通过");
        if let Some(t) = trace {
            t.fail("C3a", CODE_PATH, "C3a", "draft.invalid", msg);
        }
        return Err(format!("导出中止：{msg}"));
    }

    let plan: Vec<String> = validation["plan"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let view = &validation["view"];

    let companions = actual::collect_companion_files(source_cards_root);
    let manifest = actual::build_manifest_json(&spec.card, view, &companions)?;
    let readme = actual::build_readme_markdown(
        &spec.card,
        &plan,
        view,
        spec.steward_note.as_deref(),
    );

    let card_bytes = serde_json::to_vec_pretty(&spec.card).map_err(|e| e.to_string())?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;

    let raw_slug = spec
        .export_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| spec.card["id"].as_str())
        .unwrap_or("exported-card");
    let slug = actual::sanitize_export_slug(raw_slug);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seq = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let folder_name = format!("{slug}-{ts}-{seq}");
    if !safe_fs::is_valid_request_id(&folder_name) {
        return Err("生成的导出目录名不合法".into());
    }
    let export_dir: PathBuf = exports_parent_dir.join(&folder_name);

    let files = actual::write_portable_package_dir(
        &export_dir,
        &card_bytes,
        &manifest_bytes,
        &readme,
        &companions,
    )?;

    // 导出后立即走 C2a 整包检查做闭环复验，确保拿到真实可分发的 sha256 整包摘要
    let inspected = pkg_inspect::package_inspect_traced(&export_dir, trace);
    if inspected["ok"] != true {
        let _ = std::fs::remove_dir_all(&export_dir);
        let msg = inspected["error"]["message"]
            .as_str()
            .unwrap_or("C2a 整包复验失败");
        if let Some(t) = trace {
            t.fail("C3a", CODE_PATH, "C2a", "package.verify_failed", msg);
        }
        return Err(format!("导出后的便携包未通过 C2a 整包复验：{msg}"));
    }

    let pkg_digest = inspected["digest"].as_str().unwrap_or("").to_owned();
    let card_digest = inspected["card_digest"].as_str().unwrap_or("").to_owned();
    let clean_export_dir = export_dir
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    if let Some(t) = trace {
        t.exit(
            "C3a",
            CODE_PATH,
            json!({
                "ok": true,
                "export_dir": clean_export_dir,
                "package_digest": pkg_digest,
                "files": files.len()
            }),
        );
    }

    Ok(json!({
        "ok": true,
        "export_dir": clean_export_dir,
        "folder_name": folder_name,
        "package_digest": pkg_digest,
        "card_digest": card_digest,
        "plan": plan,
        "files": files,
        "c2a_verified": true,
        "c2a_inspect": inspected,
    }))
}

/// 一句话从零新建可真实试跑的卡带骨架（写 card.json + slots.json + 零依赖 Python MCP server.py，
/// 自动更新 author.json 与 bindings.json，无需重启设计台即可真跑并交由左侧 AI 代理继续演进）。
pub fn scaffold_starter_card(
    author_config_path: &Path,
    cards_root: &Path,
    existing_bindings_path: Option<&Path>,
    raw_card_id: Option<&str>,
    raw_title: &str,
    goal: &str,
) -> Result<Value, String> {
    let title = raw_title.trim();
    let final_title = if title.is_empty() {
        let clipped: String = goal.trim().chars().take(24).collect();
        if clipped.is_empty() {
            "新创作卡带".to_owned()
        } else {
            clipped
        }
    } else {
        title.to_owned()
    };

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seq = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let base_slug = raw_card_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(actual::sanitize_export_slug)
        .unwrap_or_else(|| {
            let from_title = actual::sanitize_export_slug(&final_title);
            if from_title == "exported-card" {
                format!("card-{ts}-{seq}")
            } else {
                format!("{from_title}-{seq}")
            }
        });
    let card_id = if safe_fs::is_valid_request_id(&base_slug) {
        base_slug
    } else {
        format!("card-{ts}-{seq}")
    };

    let card_dir = cards_root.join(&card_id);
    if card_dir.exists() {
        return Err(format!("卡带目录已存在：{}", card_dir.display()));
    }
    std::fs::create_dir_all(&card_dir).map_err(|e| format!("创建卡带目录失败：{e}"))?;

    let (card, slots, view) = actual::build_starter_card_and_slots(&card_id, &final_title, goal);
    let card_bytes = serde_json::to_vec_pretty(&card).map_err(|e| e.to_string())?;
    let validated = card_rules::validate_card_bytes(&card_bytes, None)
        .map_err(|e| format!("生成的骨架卡带未通过 C1 规则校验：{}", e.internal_reason))?;
    let val_json = validated.validation_json();
    let digest = val_json["digest"]
        .as_str()
        .ok_or_else(|| "无法计算骨架卡带摘要".to_owned())?
        .to_owned();

    let server_py_path = card_dir.join("server.py");
    let server_py = actual::build_starter_mcp_server_py(&card_id, &final_title, goal);
    actual::atomic_write_bytes(&card_dir.join("card.json"), &card_bytes)?;
    actual::atomic_write_bytes(
        &card_dir.join("slots.json"),
        &serde_json::to_vec_pretty(&slots).map_err(|e| e.to_string())?,
    )?;
    actual::atomic_write_bytes(&server_py_path, server_py.as_bytes())?;

    // 自动更新或创建 bindings.json，确保新建卡带立即可真跑
    let cfg_parent = author_config_path.parent().unwrap_or_else(|| Path::new("."));
    let mut final_bindings_path = existing_bindings_path.map(Path::to_path_buf);
    if let Some(py_exe) = actual::resolve_python_executable() {
        let b_path = existing_bindings_path
            .map(Path::to_path_buf)
            .unwrap_or_else(|| cfg_parent.join("bindings.json"));
        let mut b_doc: Value = std::fs::read_to_string(&b_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|v: &Value| v.is_object() && v["roles"].is_object())
            .unwrap_or_else(|| {
                json!({
                    "schema": "relay.bindings/1",
                    "timeout_ms": 60000,
                    "roles": {}
                })
            });
        let role = actual::sanitize_role_ident(&card_id);
        let abs_server = server_py_path
            .canonicalize()
            .unwrap_or_else(|_| server_py_path.clone());
        let clean_server = abs_server
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let clean_py = py_exe
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        if let Some(roles_map) = b_doc["roles"].as_object_mut() {
            roles_map.insert(
                role,
                json!({
                    "command": clean_py,
                    "args": ["-u", "-B", clean_server],
                    "tools": ["collect_source", "build_result"],
                    "pass_env": []
                }),
            );
        }
        actual::atomic_write_bytes(
            &b_path,
            &serde_json::to_vec_pretty(&b_doc).map_err(|e| e.to_string())?,
        )?;
        final_bindings_path = Some(b_path);
    }

    // 同步写入 author.json，确保重启后依然可见
    let rel_card_path = format!("{card_id}/card.json");
    let card_entry = json!({
        "id": card_id,
        "title": final_title,
        "path": rel_card_path,
        "digest": digest,
        "inputs": view["inputs"],
        "fixed_inputs": view["fixed_inputs"],
        "outputs": view["outputs"],
    });
    if let Ok(raw_cfg) = std::fs::read_to_string(author_config_path) {
        if let Ok(mut cfg_doc) = serde_json::from_str::<Value>(&raw_cfg) {
            if let Some(cards_arr) = cfg_doc["cards"].as_array_mut() {
                cards_arr.retain(|c| c["id"].as_str() != Some(card_id.as_str()));
                cards_arr.push(card_entry.clone());
            }
            if cfg_doc["bindings"].is_null() {
                if let Some(ref bp) = final_bindings_path {
                    let clean_bp = bp.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
                    cfg_doc["bindings"] = json!(clean_bp);
                }
            }
            let _ = actual::atomic_write_bytes(
                author_config_path,
                &serde_json::to_vec_pretty(&cfg_doc).unwrap_or_default(),
            );
        }
    }

    Ok(json!({
        "ok": true,
        "card_id": card_id,
        "title": final_title,
        "path": rel_card_path,
        "digest": digest,
        "card_dir": card_dir.to_string_lossy().trim_start_matches(r"\\?\"),
        "bindings_path": final_bindings_path.as_ref().map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned()),
        "card": card,
        "card_entry": card_entry,
        "validation": val_json,
    }))
}

/// 彻底安全删除工作区内的指定卡带：
/// 1. 严校验 `card_id` 合法性（拒目录穿越与 Windows 设备名），绝不删 `cards_root` 本身；
/// 2. 从 `author.json` 移除该卡带条目并原子写盘；
/// 3. 清理 `bindings.json` 中仅归属该卡带、未被其他剩余卡带复用的独占角色；
/// 4. 若存在子目录 `cards_root/<card_id>/`（且经规范路径确认严格位于 `cards_root` 内部），递归删除之。
pub fn delete_card_from_workspace(
    author_config_path: &Path,
    cards_root: &Path,
    existing_bindings_path: Option<&Path>,
    card_id: &str,
) -> Result<Value, String> {
    let cid = card_id.trim();
    if !safe_fs::is_valid_identifier(cid, false) || safe_fs::is_windows_device_name(cid) {
        return Err(format!("卡带 ID `{card_id}` 不合法"));
    }

    // 1. 删除前先提取该卡带声明的工具角色，用于后续精确清理独占绑定
    let candidate_dir = cards_root.join(cid);
    let mut doomed_roles: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    doomed_roles.insert(actual::sanitize_role_ident(cid));
    if let Ok(raw_card) = std::fs::read_to_string(candidate_dir.join("card.json"))
        && let Ok(card_doc) = serde_json::from_str::<Value>(&raw_card)
        && let Some(tools) = card_doc["tools"].as_object()
    {
        for tool in tools.values() {
            if let Some(role) = tool["role"].as_str().filter(|s| !s.trim().is_empty()) {
                doomed_roles.insert(role.to_owned());
            }
        }
    }

    // 2. 更新 author.json：移除该卡带并统计剩余卡带仍在引用的角色
    let mut removed_from_config = false;
    let mut remaining_cards = 0usize;
    let mut kept_roles: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if let Ok(raw_cfg) = std::fs::read_to_string(author_config_path)
        && let Ok(mut cfg_doc) = serde_json::from_str::<Value>(&raw_cfg)
    {
        if let Some(arr) = cfg_doc["cards"].as_array_mut() {
            let before = arr.len();
            arr.retain(|c| c["id"].as_str() != Some(cid));
            removed_from_config = arr.len() < before;
            remaining_cards = arr.len();
            for entry in arr.iter() {
                if let Some(rel) = entry["path"].as_str() {
                    let other_path = cards_root.join(rel);
                    if let Ok(other_raw) = std::fs::read_to_string(&other_path)
                        && let Ok(other_doc) = serde_json::from_str::<Value>(&other_raw)
                        && let Some(tools) = other_doc["tools"].as_object()
                    {
                        for tool in tools.values() {
                            if let Some(r) = tool["role"].as_str() {
                                kept_roles.insert(r.to_owned());
                            }
                        }
                    }
                }
            }
        }
        if removed_from_config {
            actual::atomic_write_bytes(
                author_config_path,
                &serde_json::to_vec_pretty(&cfg_doc).map_err(|e| e.to_string())?,
            )?;
        }
    }

    // 3. 清理 bindings.json 中仅属于被删卡带的孤儿角色（绝不破坏其他卡带）
    let mut removed_roles: Vec<String> = Vec::new();
    if let Some(b_path) = existing_bindings_path.filter(|p| p.is_file())
        && let Ok(raw_b) = std::fs::read_to_string(b_path)
        && let Ok(mut b_doc) = serde_json::from_str::<Value>(&raw_b)
        && let Some(roles_map) = b_doc["roles"].as_object_mut()
    {
        for role in &doomed_roles {
            if !kept_roles.contains(role) && roles_map.remove(role).is_some() {
                removed_roles.push(role.clone());
            }
        }
        if !removed_roles.is_empty() {
            actual::atomic_write_bytes(
                b_path,
                &serde_json::to_vec_pretty(&b_doc).map_err(|e| e.to_string())?,
            )?;
        }
    }

    // 4. 安全删除子目录 cards_root/<card_id>/（绝不误删 cards_root 本身或符号链接越界目标）
    let mut deleted_dir = false;
    if candidate_dir.is_dir() {
        let meta = std::fs::symlink_metadata(&candidate_dir)
            .map_err(|e| format!("检查卡带目录失败：{e}"))?;
        if meta.file_type().is_symlink() {
            return Err("安全拦截：拒绝删除符号链接卡带目录".into());
        }
        let canon_root = safe_fs::canonical_existing_dir(cards_root)
            .map_err(|e| format!("解析卡带根目录失败：{e}"))?;
        let canon_target = safe_fs::canonical_existing_dir(&candidate_dir)
            .map_err(|e| format!("解析目标卡带目录失败：{e}"))?;
        if canon_target == canon_root || !canon_target.starts_with(&canon_root) {
            return Err("安全拦截：目标目录不在卡带根目录内".into());
        }
        std::fs::remove_dir_all(&canon_target).map_err(|e| format!("删除卡带目录失败：{e}"))?;
        deleted_dir = true;
    }

    if !removed_from_config && !deleted_dir {
        return Err(format!("未找到卡带 `{cid}`"));
    }

    Ok(json!({
        "ok": true,
        "card_id": cid,
        "deleted_dir": deleted_dir,
        "removed_from_config": removed_from_config,
        "removed_roles": removed_roles,
        "remaining_cards": remaining_cards,
    }))
}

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

    // 定位目标运行台配置：优先显式路径 -> 同级 runtime-desk/runtime.json -> 自动创建同级 runtime-desk/
    let author_dir = author_config_path.parent().unwrap_or_else(|| Path::new("."));
    let workspace_parent = author_dir.parent().unwrap_or(author_dir);
    let runtime_cfg_path = if let Some(explicit) = explicit_runtime_config {
        explicit.to_path_buf()
    } else {
        let sibling_desk = workspace_parent.join("runtime-desk").join("runtime.json");
        let sibling_gui = workspace_parent.join("runtime-gui").join("runtime.json");
        if sibling_desk.is_file() {
            sibling_desk
        } else if sibling_gui.is_file() {
            sibling_gui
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

    // 情况 1：运行台正在 24h 活跃运行且该卡带已在服役 -> 只写 pending_release.json，绝不原地覆写正在执行的生产代码！
    // 由运行台 DesktopHost 在空闲或下一轮次边界原子切槽并热重载，保证在途轮次零撕裂。
    if runtime_live && already_in_runtime {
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
        let cards_total = rt_doc["cards"].as_array().map(|a| a.len()).unwrap_or(1);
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
            let base_meta = json!({
                "schema": "relay.release-meta/1",
                "rev_id": base_rev,
                "card_id": card_id,
                "title": card_title,
                "digest": old_digest,
                "view": old_view,
                "files": base_files,
                "bindings_roles": {},
                "bindings_timeout_ms": bindings_timeout_ms,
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

/// 在作者开发台读取并实时校验磁盘上的最新 `card.json`（用于检查点回溯或管家改卡后的免卡死自愈）。
pub fn inspect_live_card_file(card_path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(card_path).map_err(|e| format!("读取卡带文件失败：{e}"))?;
    let card: Value = serde_json::from_slice(&bytes).map_err(|e| format!("解析卡带 JSON 失败：{e}"))?;
    let validation = match card_rules::validate_card_bytes(&bytes, None) {
        Ok(valid) => valid.validation_json(),
        Err(err) => err.public_response(),
    };
    if validation["valid"] != true {
        return Err(validation["error"]["message"]
            .as_str()
            .unwrap_or("卡带规则校验未通过")
            .to_owned());
    }
    let digest = validation["digest"].as_str().unwrap_or("").to_owned();
    Ok(json!({
        "card": card,
        "validation": validation,
        "digest": digest,
        "path": card_path.to_string_lossy().trim_start_matches(r"\\?\"),
    }))
}
