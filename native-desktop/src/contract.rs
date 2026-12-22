//! L1 契约对账中心：锁定运行台 39 个 op（DesktopHost 30 + ClientDesk 9）、设计台 58 个 op、14 种实时事件、
//! 方案 B 纵向地铁蓝图 + 跨房共享插槽解析、以及用户偏好本地持久化（零功能丢失硬保障）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

/// 客户运行台全量后端 op（DesktopHost 30 + ClientDesk 9 = 39）。
pub const RUNTIME_REQUIRED_OPS: &[&str] = &[
    // DesktopHost 核心 30 项
    "catalog",
    "inspect",
    "start",
    "read",
    "cancel",
    "instance_list",
    "instance_create",
    "instance_update_inputs",
    "instance_toggle",
    "instance_wake",
    "instance_resolve_missed",
    "instance_detail",
    "instance_update_trigger",
    "instance_update_watchdog",
    "instance_run_reflection",
    "instance_delete",
    "steward_ask",
    "steward_history",
    "steward_confirm_proposal",
    "steward_ack_briefing",
    "fleet_overview",
    "fleet_ask",
    "steward_engine_get",
    "steward_engine_save",
    "steward_engine_test",
    "usage_overview",
    "budget_update",
    "card_releases_list",
    "card_hot_reload",
    "card_rollback_release",
    // ClientDesk 扩展 9 项
    "runtime_vault_list",
    "runtime_vault_read",
    "runtime_input_preview",
    "runtime_vault_curate",
    "runtime_supply_chain",
    "runtime_env_health",
    "runtime_env_save_keys",
    "runtime_resolve_media",
    "runtime_reveal_media",
];

/// 作者设计台全量显式后端 op（AuthorDesk 58 项）。
pub const AUTHOR_REQUIRED_OPS: &[&str] = &[
    "catalog",
    "inspect",
    "author_validate_draft",
    "author_export_package",
    "author_deploy_to_runtime",
    "author_card_scaffold",
    "author_card_delete",
    "author_vault_open",
    "author_docs_vault_read",
    "author_resolve_local_media",
    "author_open_local_file",
    "author_media_vault_list",
    "author_media_vault_save",
    "author_media_vault_mutate",
    "author_relay_read",
    "author_relay_scan_downloads",
    "author_relay_submit_item",
    "author_datastore_query",
    "author_datastore_mutate",
    "author_datastore_fetch_now",
    "author_xray",
    "author_presets_list",
    "author_preset_compile",
    "author_preset_upsert",
    "author_preset_delete",
    "author_read_code_file",
    "author_agent_status",
    "author_slot_upsert",
    "author_sync_draft",
    "author_step_trial",
    "author_trial_list",
    "author_trial_read",
    "author_trial_annotate",
    "author_trial_promote",
    "agent_drivers_list",
    "agent_driver_save_custom",
    "agent_driver_delete_custom",
    "agent_session_list",
    "agent_session_read",
    "agent_session_start",
    "agent_session_resume",
    "agent_session_fork",
    "agent_session_restore_branch",
    "agent_session_switch_driver",
    "agent_session_set_permission",
    "agent_session_stop",
    "agent_session_delete",
    "agent_prompt_send",
    "agent_checkpoint_list",
    "agent_checkpoint_save",
    "agent_checkpoint_restore",
    "agent_prompt_cancel",
    "agent_permission_reply",
    "agent_terminal_launch",
    "agent_commands_list",
    "agent_slash_exec",
    "agent_session_set_config",
    "agent_session_attach_native",
];

/// `relay:event` 推送事件枚举（6 种）。
pub const RUNTIME_PUSH_EVENTS: &[&str] = &[
    "instance_updated",
    "instance_running",
    "instance_step",
    "step",
    "settled",
    "recovery_error",
];

/// `relay:agent_event` 推送事件枚举（8 种）。
pub const AGENT_PUSH_EVENTS: &[&str] = &[
    "session_state_changed",
    "message_delta",
    "tool_call_update",
    "permission_requested",
    "turn_completed",
    "session_disconnected",
    "bridge_updated",
    "session_meta_updated",
];

fn def_fleet_w() -> f32 { 356.0 }
fn def_steward_w() -> f32 { 344.0 }
fn def_agent_w() -> f32 { 372.0 }
fn def_dock_h() -> f32 { 250.0 }
fn def_true() -> bool { true }

/// 双台 UI 偏好持久化（默认深邃曜黑 Obsidian、管家/AI 代理默认收起 0px、无 macOS 三点、托盘驻留保护默认开启）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiPreferences {
    pub theme: String,
    #[serde(default)]
    pub ui_schema_version: u32,
    pub runtime_steward_open: bool,
    pub runtime_fleet_open: bool,
    pub runtime_rounds_width: f32,
    #[serde(default = "def_fleet_w")]
    pub runtime_fleet_width: f32,
    #[serde(default = "def_steward_w")]
    pub runtime_steward_width: f32,
    #[serde(default)]
    pub runtime_onboarding_done: bool,
    #[serde(default = "def_true")]
    pub runtime_minimize_to_tray: bool,
    pub author_agent_open: bool,
    #[serde(default = "def_agent_w")]
    pub author_agent_width: f32,
    #[serde(default = "def_dock_h")]
    pub author_dock_height: f32,
    pub author_metro_width: f32,
    pub author_logs_height: f32,
    pub author_logs_collapsed: bool,
    pub author_auto_retrial: bool,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            ui_schema_version: 6,
            runtime_steward_open: false,
            runtime_fleet_open: false,
            runtime_rounds_width: 276.0,
            runtime_fleet_width: def_fleet_w(),
            runtime_steward_width: def_steward_w(),
            runtime_onboarding_done: false,
            runtime_minimize_to_tray: true,
            author_agent_open: false,
            author_agent_width: def_agent_w(),
            author_dock_height: def_dock_h(),
            author_metro_width: 340.0,
            author_logs_height: 156.0,
            author_logs_collapsed: true,
            author_auto_retrial: true,
        }
    }
}

impl UiPreferences {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("CartridgeFlow-Native").join("ui_prefs.json")
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let mut prefs = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default();
        if prefs.ui_schema_version < 6 {
            prefs.theme = "dark".into();
            prefs.runtime_fleet_open = false;
            prefs.runtime_steward_open = false;
            prefs.author_agent_open = false;
            prefs.author_dock_height = def_dock_h();
            prefs.author_logs_collapsed = true;
            prefs.ui_schema_version = 6;
            let _ = prefs.save_to(path);
        }
        prefs
    }

    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, body).map_err(|e| e.to_string())
    }
}

/// 解析逗号/顿号分隔的多词关键词插槽（如 `AI短片,脑洞反转,微电影,微观奇观,悬疑故事,Google Flow多镜头`）。
pub fn parse_keyword_tags(raw: &str) -> Vec<String> {
    raw.split(|c| c == ',' || c == '，' || c == '、' || c == ';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// 卡片表面胶囊截断逻辑：展示前 `max_visible` 枚核心词 + 折叠计数 `hidden_count`。
pub fn compact_keyword_chips(raw: &str, max_visible: usize) -> (Vec<String>, usize) {
    let tags = parse_keyword_tags(raw);
    if tags.len() <= max_visible {
        return (tags, 0);
    }
    let hidden = tags.len() - max_visible;
    (tags.into_iter().take(max_visible).collect(), hidden)
}

/// 方案 B 纵向地铁蓝图节点模型（供设计台渲染与 L1 单元测试复用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetroStepNode {
    pub index: usize,
    pub id: String,
    pub label: String,
    pub freedom: String,
    pub vault_badges: Vec<String>,
    pub bound_input_keys: Vec<String>,
    pub has_pause_gate: bool,
    pub last_duration_ms: Option<u64>,
}

/// 跨节点共享插槽联动弧（如 `focus_keywords` 同时连接 `[01]` 与 `[03]`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedSlotArc {
    pub input_key: String,
    pub step_indices: Vec<usize>,
}

/// 从 `card.json` / `xray` 结构自动构建方案 B 纵向地铁节点序列与共享插槽联动弧。
pub fn build_metro_topology(card: &Value, xray: Option<&Value>, pause_steps: &HashSet<String>) -> (Vec<MetroStepNode>, Vec<SharedSlotArc>) {
    let steps_arr = card["steps"].as_array().cloned().unwrap_or_default();
    let slots_steps = xray
        .and_then(|x| x.get("steps"))
        .filter(|v| v.is_object())
        .or_else(|| xray.and_then(|x| x.get("slots")).and_then(|s| s.get("steps")));
    let vaults_arr = xray
        .and_then(|x| x.get("attached_vaults"))
        .and_then(Value::as_array)
        .or_else(|| xray.and_then(|x| x.get("vaults")).and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();

    let mut nodes = Vec::with_capacity(steps_arr.len());
    let mut input_consumers: BTreeMap<String, Vec<usize>> = BTreeMap::new();

    for (idx, st) in steps_arr.iter().enumerate() {
        let id = st["id"].as_str().unwrap_or("").to_owned();
        let meta = slots_steps.and_then(|m| m.get(&id));
        let label = meta
            .and_then(|m| m["label"].as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&id)
            .to_owned();
        let freedom = meta
            .and_then(|m| m["freedom"].as_str())
            .unwrap_or("locked")
            .to_owned();

        // 解析该步骤引用的输入绑定插槽（兼容 `{"input":"key"}`、`"/inputs/key"` 与 `{"from":"/inputs/key"}`）
        let mut bound_keys = Vec::new();
        let mut seen = HashSet::new();
        collect_input_refs(&st["args"], &mut seen, &mut bound_keys);
        for k in &bound_keys {
            input_consumers.entry(k.clone()).or_default().push(idx);
        }

        // 解析挂载在本步骤的外挂仓徽章（兼容 `attached_to_step`、`step_id`、`step_ids`）
        let mut vault_badges = Vec::new();
        for v in &vaults_arr {
            let matches_step = v["attached_to_step"].as_str() == Some(id.as_str())
                || v["step_id"].as_str() == Some(id.as_str())
                || v["step_ids"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id.as_str())));
            if matches_step {
                let title = v["title"]
                    .as_str()
                    .or_else(|| v["id"].as_str())
                    .unwrap_or("外挂仓");
                vault_badges.push(title.to_owned());
            }
        }

        nodes.push(MetroStepNode {
            index: idx,
            id: id.clone(),
            label,
            freedom,
            vault_badges,
            bound_input_keys: bound_keys,
            has_pause_gate: pause_steps.contains(&id),
            last_duration_ms: None,
        });
    }

    let arcs = input_consumers
        .into_iter()
        .filter(|(_, indices)| indices.len() >= 2)
        .map(|(input_key, step_indices)| SharedSlotArc {
            input_key,
            step_indices,
        })
        .collect();

    (nodes, arcs)
}

fn collect_input_refs(val: &Value, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    match val {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix("/inputs/") {
                let key = rest.split('/').next().unwrap_or("").trim();
                if !key.is_empty() && seen.insert(key.to_owned()) {
                    out.push(key.to_owned());
                }
            }
        }
        Value::Object(map) => {
            if let Some(inp) = map.get("input").and_then(Value::as_str) {
                let key = inp.trim();
                if !key.is_empty() && seen.insert(key.to_owned()) {
                    out.push(key.to_owned());
                }
            }
            if let Some(from) = map.get("from").and_then(Value::as_str) {
                if let Some(rest) = from.strip_prefix("/inputs/") {
                    let key = rest.split('/').next().unwrap_or("").trim();
                    if !key.is_empty() && seen.insert(key.to_owned()) {
                        out.push(key.to_owned());
                    }
                }
            }
            for v in map.values() {
                collect_input_refs(v, seen, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_input_refs(v, seen, out);
            }
        }
        _ => {}
    }
}
