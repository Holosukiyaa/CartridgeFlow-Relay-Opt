//! C3e 代理驱动与会话宿主 · 连接入口：
//! 装配 C3c（透视与 MCP 桥）、C3d（试跑血缘/批注/Base64）、B4（安全路径与标识符校验）与 B5（诊断日志），
//! 向 C3 作者开发台提供可插拔代理引擎、零污染会话特调、ACP/NDJSON 实时流、断点续接、分叉与跨引擎交接单。

#[path = "../code/impl.rs"]
pub(super) mod actual;

use crate::{author_agent, author_trial, safe_fs, telemetry};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

pub use actual::{
    AcpLiveMeta, AgentDriverManifest, AgentMessageEntry, AgentSessionRecord, AgentUiEvent,
    BuiltinLlmOverride, CfCardContext, CheckpointRecord, CheckpointStateSnapshot, DriverKind,
    DriverProbeStatus, McpInjectionMode, PermissionProfile, PromptAttachment,
    SaveCheckpointRequest, SendPromptRequest, SystemPromptMode, build_cf_json_index,
    build_cf_system_adaptation, build_handoff_brief, builtin_drivers, is_host_slash_command,
    parse_slash_input, session_store_root,
};

pub(super) const CODE_PATH: &str = "studio/author_desk/agent_host/code/impl.rs";

pub(super) fn is_safe_host_id(id: &str) -> bool {
    safe_fs::is_valid_identifier(id, false) && !safe_fs::is_windows_device_name(id)
}

pub(super) fn discover_cli_exe_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["cartridgeflow-relay.exe", "cartridgeflow-relay"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return cand.to_string_lossy().into_owned();
                }
            }
        }
    }
    "cartridgeflow-relay".to_owned()
}

#[derive(Clone)]
pub struct AgentHost {
    pub(super) inner: Arc<HostState>,
}

pub(super) struct HostState {
    pub(super) config_path: PathBuf,
    pub(super) cards_root: PathBuf,
    pub(super) runs_root: PathBuf,
    pub(super) io_lock: Mutex<()>,
    pub(super) live_acp: tokio::sync::Mutex<HashMap<String, Arc<actual::AcpLiveSession>>>,
    pub(super) events_tx: broadcast::Sender<AgentUiEvent>,
}


#[path = "branch_ops.rs"]
mod branch_ops;
#[path = "checkpoint_ops.rs"]
mod checkpoint_ops;
#[path = "prompt_ops.rs"]
mod prompt_ops;
#[path = "session_ops.rs"]
mod session_ops;
#[path = "slash_ops.rs"]
mod slash_ops;

impl AgentHost {
    pub fn open(config_path: PathBuf, cards_root: PathBuf, runs_root: PathBuf) -> Self {
        let (events_tx, _) = broadcast::channel(256);
        let host = Self {
            inner: Arc::new(HostState {
                config_path,
                cards_root,
                runs_root,
                io_lock: Mutex::new(()),
                live_acp: tokio::sync::Mutex::new(HashMap::new()),
                events_tx,
            }),
        };
        // 启动时将上次进程残留的 running/ready 状态诚实归位为 disconnected（可一键断点续接）
        host.reconcile_stale_sessions_on_open();
        host
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AgentUiEvent> {
        self.inner.events_tx.subscribe()
    }

    pub fn emit_bridge_update(
        &self,
        revision: u64,
        card_id: &str,
        highlighted_step_id: Option<String>,
        latest_trial_id: Option<String>,
        latest_trial_step_id: Option<String>,
    ) {
        let _ = self.inner.events_tx.send(AgentUiEvent::BridgeUpdated {
            revision,
            card_id: card_id.to_owned(),
            highlighted_step_id,
            latest_trial_id,
            latest_trial_step_id,
        });
    }

    pub(super) fn reconcile_stale_sessions_on_open(&self) {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut idx = actual::load_sessions_index(&self.inner.runs_root);
        let mut changed = false;
        for s in &mut idx.sessions {
            if matches!(s.status.as_str(), "starting" | "ready" | "running") {
                s.status = if s.driver_id == "cf-builtin" {
                    "idle".into()
                } else {
                    "disconnected".into()
                };
                if s.status == "disconnected" && s.last_error.is_none() {
                    s.last_error = Some("上次设计台会话已关闭或中断，可一键断点续接。".into());
                }
                changed = true;
            }
        }
        if changed {
            let _ = actual::save_sessions_index(&self.inner.runs_root, &idx);
        }
    }

    pub fn build_card_context(
        &self,
        card_json: Value,
        active_step_id: Option<String>,
        branch_name: Option<String>,
    ) -> CfCardContext {
        let card_id = card_json["id"].as_str().unwrap_or("card").to_owned();
        let card_title = card_json["title"].as_str().unwrap_or(&card_id).to_owned();
        let card_dir = actual::resolve_card_workspace_dir(
            &self.inner.cards_root,
            &card_id,
            &is_safe_host_id,
        )
        .unwrap_or_else(|_| self.inner.cards_root.clone());
        let xray = Some(author_agent::inspect_card_xray(&card_dir, &card_json));
        let recent_trials = author_trial::list_trials_summary(&self.inner.runs_root, None, 8);
        let unresolved_annotations =
            author_trial::read_trial_feedback(&self.inner.runs_root, None, None, true);
        CfCardContext {
            card_id,
            card_title,
            cards_root: self.inner.cards_root.clone(),
            author_config_path: self.inner.config_path.clone(),
            cli_exe_path: discover_cli_exe_path(),
            active_step_id,
            branch_name: branch_name.unwrap_or_else(|| "main".into()),
            card_json,
            xray,
            recent_trials,
            unresolved_annotations,
        }
    }

    pub fn list_drivers(&self) -> Value {
        let drivers = actual::list_probed_drivers(&self.inner.runs_root);
        let recommended = drivers
            .iter()
            .find(|d| d.manifest.id == "antigravity" && d.available)
            .or_else(|| drivers.iter().find(|d| d.available && d.supports_agent_ui))
            .map(|d| d.manifest.id.clone())
            .unwrap_or_else(|| "cf-builtin".into());
        json!({
            "ok": true,
            "recommended_driver_id": recommended,
            "drivers": drivers,
            "driver_schema": actual::DRIVER_SCHEMA,
        })
    }

    pub fn save_custom_driver(&self, manifest: AgentDriverManifest) -> Result<Value, String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let saved_path = actual::save_custom_driver(&self.inner.runs_root, &manifest, &is_safe_host_id)?;
        let drivers = actual::list_probed_drivers(&self.inner.runs_root);
        Ok(json!({
            "ok": true,
            "saved_path": saved_path.to_string_lossy(),
            "drivers": drivers,
        }))
    }

    pub fn delete_custom_driver(&self, driver_id: &str) -> Result<Value, String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let removed = actual::delete_custom_driver(&self.inner.runs_root, driver_id, &is_safe_host_id)?;
        let drivers = actual::list_probed_drivers(&self.inner.runs_root);
        Ok(json!({
            "ok": true,
            "removed": removed,
            "drivers": drivers,
        }))
    }

    pub fn list_sessions(&self, card_id: Option<&str>) -> Value {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut idx = actual::load_sessions_index(&self.inner.runs_root);
        let mut backfilled = false;
        for s in &mut idx.sessions {
            if card_id.is_some_and(|cid| s.card_id != cid) {
                continue;
            }
            if s.last_user_message.is_none() {
                let msgs = actual::load_session_messages(
                    &self.inner.runs_root,
                    &s.session_id,
                    200,
                    &is_safe_host_id,
                );
                if let Some(last_u) = actual::extract_last_user_message(&msgs) {
                    s.last_user_message = Some(last_u);
                    if msgs.len() > s.message_count {
                        s.message_count = msgs.len();
                    }
                    backfilled = true;
                }
            }
        }
        if backfilled {
            let _ = actual::save_sessions_index(&self.inner.runs_root, &idx);
        }
        let sessions: Vec<AgentSessionRecord> = idx
            .sessions
            .iter()
            .filter(|s| card_id.is_none_or(|cid| s.card_id == cid))
            .cloned()
            .collect();
        let active_session_id = card_id
            .and_then(|cid| idx.active_by_card.get(cid).cloned())
            .or_else(|| sessions.first().map(|s| s.session_id.clone()));
        let active_messages = active_session_id
            .as_deref()
            .map(|sid| actual::load_session_messages(&self.inner.runs_root, sid, 80, &is_safe_host_id))
            .unwrap_or_default();
        json!({
            "ok": true,
            "active_session_id": active_session_id,
            "sessions": sessions,
            "messages": active_messages,
        })
    }

    pub fn read_session_messages(&self, session_id: &str, limit: usize) -> Result<Value, String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let idx = actual::load_sessions_index(&self.inner.runs_root);
        let mut session = idx
            .sessions
            .iter()
            .find(|s| s.session_id == session_id)
            .cloned()
            .ok_or_else(|| format!("未找到会话 `{session_id}`"))?;
        let messages =
            actual::load_session_messages(&self.inner.runs_root, session_id, limit, &is_safe_host_id);
        if session.last_user_message.is_none() {
            session.last_user_message = actual::extract_last_user_message(&messages);
        }
        Ok(json!({
            "ok": true,
            "session": session,
            "messages": messages,
        }))
    }

    pub async fn shutdown_all(&self) {
        let live_list: Vec<(String, Arc<actual::AcpLiveSession>)> = {
            let mut map = self.inner.live_acp.lock().await;
            map.drain().collect()
        };
        for (sid, live) in live_list {
            live.shutdown().await;
            if let Ok(mut rec) = self.get_session_record(&sid) {
                if matches!(rec.status.as_str(), "ready" | "running" | "starting") {
                    rec.status = "disconnected".into();
                    rec.updated_at_epoch = actual::now_epoch_secs();
                    let _ = self.upsert_session_record(&rec, false);
                }
            }
        }
    }

    pub(super) fn get_session_record(&self, session_id: &str) -> Result<AgentSessionRecord, String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let idx = actual::load_sessions_index(&self.inner.runs_root);
        idx.sessions
            .into_iter()
            .find(|s| s.session_id == session_id)
            .ok_or_else(|| format!("未找到会话 `{session_id}`"))
    }

    pub(super) fn upsert_session_record(
        &self,
        record: &AgentSessionRecord,
        set_active: bool,
    ) -> Result<(), String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut idx = actual::load_sessions_index(&self.inner.runs_root);
        if let Some(slot) = idx
            .sessions
            .iter_mut()
            .find(|s| s.session_id == record.session_id)
        {
            *slot = record.clone();
        } else {
            idx.sessions.insert(0, record.clone());
            if idx.sessions.len() > 64 {
                idx.sessions.truncate(64);
            }
        }
        if set_active {
            idx.active_by_card
                .insert(record.card_id.clone(), record.session_id.clone());
        }
        actual::save_sessions_index(&self.inner.runs_root, &idx)
    }

    pub(super) fn emit_session_state(&self, rec: &AgentSessionRecord) {
        let _ = self.inner.events_tx.send(AgentUiEvent::SessionStateChanged {
            session_id: rec.session_id.clone(),
            card_id: rec.card_id.clone(),
            driver_id: rec.driver_id.clone(),
            status: rec.status.clone(),
            native_session_id: rec.native_session_id.clone(),
            error: rec.last_error.clone(),
        });
    }

    pub fn update_session_permission(
        &self,
        session_id: &str,
        profile: PermissionProfile,
    ) -> Result<Value, String> {
        let mut rec = self.get_session_record(session_id)?;
        rec.permission_profile = profile;
        rec.updated_at_epoch = actual::now_epoch_secs();
        self.upsert_session_record(&rec, false)?;
        self.emit_session_state(&rec);
        Ok(json!({ "ok": true, "session": rec }))
    }

    pub fn update_session_checkpoint(
        &self,
        session_id: &str,
        step_id: Option<String>,
        trial_id: Option<String>,
    ) {
        if let Ok(mut rec) = self.get_session_record(session_id) {
            if step_id.is_some() {
                rec.last_step_id = step_id;
            }
            if trial_id.is_some() {
                rec.last_trial_id = trial_id;
            }
            rec.updated_at_epoch = actual::now_epoch_secs();
            let _ = self.upsert_session_record(&rec, false);
        }
    }

    pub fn runs_root(&self) -> &Path {
        &self.inner.runs_root
    }

}
