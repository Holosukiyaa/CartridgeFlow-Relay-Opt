//! C3e 代理驱动与会话宿主 · 连接入口：
//! 装配 C3c（透视与 MCP 桥）、C3d（试跑血缘/批注/Base64）、B4（安全路径与标识符校验）与 B5（诊断日志），
//! 向 C3 作者开发台提供可插拔代理引擎、零污染会话特调、ACP/NDJSON 实时流、断点续接、分叉与跨引擎交接单。

#[path = "../code/impl.rs"]
mod actual;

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

const CODE_PATH: &str = "studio/author_desk/agent_host/code/impl.rs";

fn is_safe_host_id(id: &str) -> bool {
    safe_fs::is_valid_identifier(id, false) && !safe_fs::is_windows_device_name(id)
}

fn discover_cli_exe_path() -> String {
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
    inner: Arc<HostState>,
}

struct HostState {
    config_path: PathBuf,
    cards_root: PathBuf,
    runs_root: PathBuf,
    io_lock: Mutex<()>,
    live_acp: tokio::sync::Mutex<HashMap<String, Arc<actual::AcpLiveSession>>>,
    events_tx: broadcast::Sender<AgentUiEvent>,
}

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

    fn reconcile_stale_sessions_on_open(&self) {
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

    pub async fn start_session(
        &self,
        ctx: CfCardContext,
        driver_id: &str,
        profile: PermissionProfile,
        branch_id: Option<String>,
        handoff_from_session_id: Option<&str>,
    ) -> Result<Value, String> {
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        if !driver.available {
            return Err(format!(
                "驱动 `{}` 当前不可用：{}",
                driver.manifest.name, driver.status_hint
            ));
        }

        let handoff_brief = handoff_from_session_id.and_then(|old_sid| {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let idx = actual::load_sessions_index(&self.inner.runs_root);
            let prev = idx.sessions.iter().find(|s| s.session_id == old_sid)?;
            let msgs = actual::load_session_messages(&self.inner.runs_root, old_sid, 20, &is_safe_host_id);
            Some(actual::build_handoff_brief(prev, &msgs, &ctx))
        });

        let now = actual::now_epoch_secs();
        let session_id = actual::next_session_id();
        let mut record = AgentSessionRecord {
            schema: actual::SESSION_SCHEMA.into(),
            session_id: session_id.clone(),
            card_id: ctx.card_id.clone(),
            branch_id: branch_id.unwrap_or_else(|| ctx.branch_name.clone()),
            driver_id: driver.manifest.id.clone(),
            permission_profile: profile,
            view_mode: if driver.supports_agent_ui { "agent".into() } else { "cli".into() },
            native_session_id: None,
            status: "starting".into(),
            title: format!("{} · {}", driver.manifest.name, ctx.card_title),
            last_step_id: ctx.active_step_id.clone(),
            last_trial_id: None,
            last_error: None,
            handoff_from_session: handoff_from_session_id.map(str::to_owned),
            last_user_message: None,
            session_kind: Some("conversation".into()),
            root_conversation_id: None,
            created_at_epoch: now,
            updated_at_epoch: now,
            message_count: 0,
        };

        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            &session_id,
            &ctx,
            profile,
            &is_safe_host_id,
        )?;

        if driver.manifest.kind == DriverKind::Acp {
            match actual::AcpLiveSession::connect(
                session_id.clone(),
                &driver,
                &ctx,
                profile,
                None,
                handoff_brief.as_deref(),
                self.inner.events_tx.clone(),
            )
            .await
            {
                Ok(live) => {
                    record.native_session_id =
                        live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    record.status = "ready".into();
                    self.inner.live_acp.lock().await.insert(session_id.clone(), live);
                }
                Err(err) => {
                    telemetry::write_operator_diag(
                        "agent_host",
                        "C3e",
                        "C3e",
                        "agent.acp_connect",
                        CODE_PATH,
                        &err,
                    );
                    record.status = "error".into();
                    record.last_error = Some(err.clone());
                    self.upsert_session_record(&record, true)?;
                    return Err(err);
                }
            }
        } else {
            record.status = "ready".into();
        }

        let welcome_text = if let Some(ref hb) = handoff_brief {
            format!(
                "已切换至 **{}**（{}），零污染挂载 `author-mcp` 并注入跨引擎交接单。\n\n{}",
                driver.manifest.name,
                profile.display_label(),
                hb.lines().take(5).collect::<Vec<_>>().join("\n")
            )
        } else {
            format!(
                "已就绪：**{}**（{}），已自动挂载当前卡带一跳 JSON 索引与 `author-mcp` 10 工具。",
                driver.manifest.name,
                profile.display_label()
            )
        };
        let sys_msg = AgentMessageEntry {
            id: actual::next_message_id(),
            epoch: now,
            role: "system".into(),
            sender: "CF 适配宿主".into(),
            driver_id: driver.manifest.id.clone(),
            text: welcome_text,
            thinking: None,
            tool_call_id: None,
            tool_name: None,
            tool_status: None,
            tool_input: None,
            tool_output: None,
            tools: Vec::new(),
            step_id: ctx.active_step_id.clone(),
            trial_id: None,
            attachments: Vec::new(),
            rollback_ref: None,
            rich_card: None,
        };
        let _ = actual::append_session_message(&self.inner.runs_root, &session_id, &sys_msg, &is_safe_host_id);
        record.message_count = 1;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        // 为新对话自动保存 #0 初始底稿完整检查点（含卡带源码快照与初始消息，随时可 100% 回到起点）
        let baseline_cp = self
            .capture_checkpoint_internal(
                &record,
                &ctx,
                "baseline",
                "初始底稿",
                Some("会话起点时的原始卡带文件与空白对话状态"),
                None,
                None,
                None,
                false,
            )
            .await
            .ok();
        let all_cps = self.load_checkpoints_for_card_vec(&ctx.card_id);

        let session_meta = {
            let map = self.inner.live_acp.lock().await;
            map.get(&session_id).map(|l| l.meta_snapshot())
        };
        let terminal_spec =
            actual::build_terminal_launch_spec(&driver, &record, &ctx, &settings_path, &mcp_path);
        Ok(json!({
            "ok": true,
            "session": record,
            "messages": [sys_msg],
            "cf_index": actual::build_cf_json_index(&ctx),
            "terminal_spec": terminal_spec,
            "session_meta": session_meta,
            "checkpoint": baseline_cp,
            "checkpoints": all_cps,
            "active_checkpoint_id": baseline_cp.as_ref().map(|c| c.checkpoint_id.clone()),
        }))
    }

    pub async fn resume_session(
        &self,
        session_id: &str,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        self.resume_session_with_mode(session_id, ctx, false).await
    }

    pub async fn resume_session_with_mode(
        &self,
        session_id: &str,
        ctx: CfCardContext,
        silent: bool,
    ) -> Result<Value, String> {
        let mut record = self.get_session_record(session_id)?;
        let driver = actual::find_driver(&self.inner.runs_root, &record.driver_id)
            .ok_or_else(|| format!("驱动 `{}` 不存在", record.driver_id))?;
        if !driver.available {
            return Err(format!("驱动 `{}` 当前不可用", driver.manifest.name));
        }

        // 先释放旧连接（如有）
        if let Some(old) = self.inner.live_acp.lock().await.remove(session_id) {
            old.shutdown().await;
        }

        let prev_msgs =
            actual::load_session_messages(&self.inner.runs_root, session_id, 20, &is_safe_host_id);
        let handoff = actual::build_handoff_brief(&record, &prev_msgs, &ctx);

        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            session_id,
            &ctx,
            record.permission_profile,
            &is_safe_host_id,
        )?;

        if driver.manifest.kind == DriverKind::Acp {
            let live = actual::AcpLiveSession::connect(
                session_id.to_owned(),
                &driver,
                &ctx,
                record.permission_profile,
                record.native_session_id.as_deref(),
                Some(&handoff),
                self.inner.events_tx.clone(),
            )
            .await?;
            record.native_session_id =
                live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
            self.inner.live_acp.lock().await.insert(session_id.to_owned(), live);
        }

        record.status = "ready".into();
        record.last_error = None;
        record.updated_at_epoch = actual::now_epoch_secs();
        if !silent {
            let note = AgentMessageEntry {
                id: actual::next_message_id(),
                epoch: record.updated_at_epoch,
                role: "system".into(),
                sender: "断点续接".into(),
                driver_id: record.driver_id.clone(),
                text: format!(
                    "已无损续接会话（驱动：{}，原生会话 ID：{}）。",
                    driver.manifest.name,
                    record.native_session_id.as_deref().unwrap_or("local")
                ),
                thinking: None,
                tool_call_id: None,
                tool_name: None,
                tool_status: None,
                tool_input: None,
                tool_output: None,
                tools: Vec::new(),
                step_id: record.last_step_id.clone(),
                trial_id: record.last_trial_id.clone(),
                attachments: Vec::new(),
                rollback_ref: None,
                rich_card: None,
            };
            let _ = actual::append_session_message(&self.inner.runs_root, session_id, &note, &is_safe_host_id);
            record.message_count += 1;
        }
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        let session_meta = {
            let map = self.inner.live_acp.lock().await;
            map.get(session_id).map(|l| l.meta_snapshot())
        };
        let messages =
            actual::load_session_messages(&self.inner.runs_root, session_id, 80, &is_safe_host_id);
        let terminal_spec =
            actual::build_terminal_launch_spec(&driver, &record, &ctx, &settings_path, &mcp_path);
        Ok(json!({
            "ok": true,
            "session": record,
            "messages": messages,
            "terminal_spec": terminal_spec,
            "session_meta": session_meta,
        }))
    }

    pub async fn fork_session(
        &self,
        session_id: &str,
        new_branch_id: String,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        let source = self.get_session_record(session_id)?;
        let forked_native_id = {
            let live_opt = self.inner.live_acp.lock().await.get(session_id).cloned();
            if let Some(live) = live_opt {
                live.fork_native_session(&ctx).await.ok()
            } else {
                None
            }
        };

        if let Some(nid) = forked_native_id {
            // 原生 ACP fork 成功：复制来源会话历史并创建绑定新分支的检查点会话记录
            let now = actual::now_epoch_secs();
            let new_sid = actual::next_session_id();
            let src_msgs = actual::load_session_messages(
                &self.inner.runs_root,
                &source.session_id,
                200,
                &is_safe_host_id,
            );
            let _ = actual::write_session_messages_all(
                &self.inner.runs_root,
                &new_sid,
                &src_msgs,
                &is_safe_host_id,
            );
            let root_conv = source
                .root_conversation_id
                .clone()
                .unwrap_or_else(|| source.session_id.clone());
            let rec = AgentSessionRecord {
                schema: actual::SESSION_SCHEMA.into(),
                session_id: new_sid.clone(),
                card_id: ctx.card_id.clone(),
                branch_id: new_branch_id,
                driver_id: source.driver_id.clone(),
                permission_profile: source.permission_profile,
                view_mode: source.view_mode.clone(),
                native_session_id: Some(nid),
                status: "disconnected".into(),
                title: format!("↳ {} · 分支会话", source.title),
                last_step_id: source.last_step_id.clone(),
                last_trial_id: source.last_trial_id.clone(),
                last_error: None,
                handoff_from_session: Some(source.session_id.clone()),
                last_user_message: source
                    .last_user_message
                    .clone()
                    .or_else(|| actual::extract_last_user_message(&src_msgs)),
                session_kind: Some("branch_checkpoint".into()),
                root_conversation_id: Some(root_conv),
                created_at_epoch: now,
                updated_at_epoch: now,
                message_count: src_msgs.len(),
            };
            self.upsert_session_record(&rec, true)?;
            return self.resume_session_with_mode(&new_sid, ctx, true).await;
        }

        // 不支持原生 fork 或当前未拉起活跃进程：复制来源会话历史并派生嵌套分支检查点会话
        self.stop_other_live_sessions_for_card(&ctx.card_id, None)
            .await;
        let driver = actual::find_driver(&self.inner.runs_root, &source.driver_id)
            .ok_or_else(|| format!("驱动 `{}` 不存在", source.driver_id))?;
        let now = actual::now_epoch_secs();
        let new_sid = actual::next_session_id();
        let src_msgs = actual::load_session_messages(
            &self.inner.runs_root,
            &source.session_id,
            200,
            &is_safe_host_id,
        );
        actual::write_session_messages_all(
            &self.inner.runs_root,
            &new_sid,
            &src_msgs,
            &is_safe_host_id,
        )?;
        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            &new_sid,
            &ctx,
            source.permission_profile,
            &is_safe_host_id,
        )?;
        let root_conv = source
            .root_conversation_id
            .clone()
            .unwrap_or_else(|| source.session_id.clone());
        let handoff = actual::build_branch_handoff_brief(&source, &src_msgs, &ctx, None);
        let mut rec = AgentSessionRecord {
            schema: actual::SESSION_SCHEMA.into(),
            session_id: new_sid.clone(),
            card_id: ctx.card_id.clone(),
            branch_id: new_branch_id,
            driver_id: source.driver_id.clone(),
            permission_profile: source.permission_profile,
            view_mode: source.view_mode.clone(),
            native_session_id: None,
            status: "ready".into(),
            title: format!("{} · {}", driver.manifest.name, ctx.branch_name),
            last_step_id: ctx.active_step_id.clone().or(source.last_step_id.clone()),
            last_trial_id: source.last_trial_id.clone(),
            last_error: None,
            handoff_from_session: Some(source.session_id.clone()),
            last_user_message: source
                .last_user_message
                .clone()
                .or_else(|| actual::extract_last_user_message(&src_msgs)),
            session_kind: Some("branch_checkpoint".into()),
            root_conversation_id: Some(root_conv),
            created_at_epoch: now,
            updated_at_epoch: now,
            message_count: src_msgs.len(),
        };
        if driver.manifest.kind == DriverKind::Acp && driver.available {
            match actual::AcpLiveSession::connect(
                new_sid.clone(),
                &driver,
                &ctx,
                rec.permission_profile,
                None,
                Some(&handoff),
                self.inner.events_tx.clone(),
            )
            .await
            {
                Ok(live) => {
                    rec.native_session_id =
                        live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    rec.status = "ready".into();
                    self.inner.live_acp.lock().await.insert(new_sid.clone(), live);
                }
                Err(_) => {
                    rec.status = "stopped".into();
                }
            }
        }
        self.upsert_session_record(&rec, true)?;
        self.emit_session_state(&rec);
        let session_meta = {
            let map = self.inner.live_acp.lock().await;
            map.get(&new_sid).map(|l| l.meta_snapshot())
        };
        let terminal_spec =
            actual::build_terminal_launch_spec(&driver, &rec, &ctx, &settings_path, &mcp_path);
        Ok(json!({
            "ok": true,
            "session": rec,
            "messages": src_msgs,
            "session_meta": session_meta,
            "terminal_spec": terminal_spec,
        }))
    }

    /// 切换流程分支时同步切换 AI 对话上下文：
    /// - 若目标检查点早于源会话当前进度（存在后续其他分支的新消息），则派生独立分支检查点会话，
    ///   严格截断 `messages.jsonl` 并以“剥离后续分支”的交接单启动干净上下文（源会话保持原样以便随时切回）；
    /// - 若目标会话已处于该分支独立进度，则直接切换活跃会话并静默续接其自身原生上下文。
    pub async fn restore_branch_context(
        &self,
        branch_id: &str,
        target_session_id: Option<&str>,
        source_session_id: Option<&str>,
        cutoff_message_id: Option<&str>,
        branch_summary: Option<&str>,
        force_isolate: bool,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        let base_rec_opt = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let idx = actual::load_sessions_index(&self.inner.runs_root);
            target_session_id
                .and_then(|sid| idx.sessions.iter().find(|s| s.session_id == sid).cloned())
                .or_else(|| {
                    source_session_id
                        .and_then(|sid| idx.sessions.iter().find(|s| s.session_id == sid).cloned())
                })
                .or_else(|| {
                    idx.active_by_card
                        .get(&ctx.card_id)
                        .and_then(|sid| idx.sessions.iter().find(|s| &s.session_id == sid).cloned())
                })
        };

        let Some(mut base_rec) = base_rec_opt else {
            return Ok(json!({
                "ok": true,
                "switched": false,
                "created_checkpoint_session": false,
                "session": Value::Null,
                "messages": [],
            }));
        };

        let driver = actual::find_driver(&self.inner.runs_root, &base_rec.driver_id)
            .ok_or_else(|| format!("驱动 `{}` 不存在", base_rec.driver_id))?;
        let full_msgs = actual::load_session_messages(
            &self.inner.runs_root,
            &base_rec.session_id,
            200,
            &is_safe_host_id,
        );

        let cutoff = cutoff_message_id.map(str::trim).filter(|s| !s.is_empty());
        let truncated_msgs = cutoff.and_then(|cut| {
            let sliced = actual::slice_messages_up_to(&full_msgs, cut)?;
            if sliced.len() < full_msgs.len() {
                let dropped_has_turn = full_msgs[sliced.len()..]
                    .iter()
                    .any(|m| matches!(m.role.as_str(), "user" | "assistant"));
                if dropped_has_turn {
                    return Some(sliced);
                }
            }
            None
        });

        let isolated_msgs = truncated_msgs.or_else(|| {
            if force_isolate {
                Some(
                    cutoff
                        .and_then(|cut| actual::slice_messages_up_to(&full_msgs, cut))
                        .unwrap_or_else(|| full_msgs.clone()),
                )
            } else {
                None
            }
        });

        // 情况 A：需要回退截断历史，或当前分支与其它分支共用源会话需派生专属隔离检查点 -> 保留源会话无损，创建该分支专属会话
        if let Some(sliced) = isolated_msgs {
            self.stop_other_live_sessions_for_card(&ctx.card_id, None).await;
            let now = actual::now_epoch_secs();
            let new_sid = actual::next_session_id();
            let root_conv = base_rec
                .root_conversation_id
                .clone()
                .unwrap_or_else(|| base_rec.session_id.clone());
            let last_u = actual::extract_last_user_message(&sliced);

            actual::write_session_messages_all(
                &self.inner.runs_root,
                &new_sid,
                &sliced,
                &is_safe_host_id,
            )?;
            let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
                &self.inner.runs_root,
                &new_sid,
                &ctx,
                base_rec.permission_profile,
                &is_safe_host_id,
            )?;

            let handoff = actual::build_branch_handoff_brief(
                &base_rec,
                &sliced,
                &ctx,
                branch_summary,
            );
            let mut record = AgentSessionRecord {
                schema: actual::SESSION_SCHEMA.into(),
                session_id: new_sid.clone(),
                card_id: ctx.card_id.clone(),
                branch_id: branch_id.to_owned(),
                driver_id: base_rec.driver_id.clone(),
                permission_profile: base_rec.permission_profile,
                view_mode: base_rec.view_mode.clone(),
                native_session_id: None,
                status: "starting".into(),
                title: format!("{} · {}", driver.manifest.name, ctx.branch_name),
                last_step_id: ctx.active_step_id.clone().or(base_rec.last_step_id.clone()),
                last_trial_id: base_rec.last_trial_id.clone(),
                last_error: None,
                handoff_from_session: Some(base_rec.session_id.clone()),
                last_user_message: last_u,
                session_kind: Some("branch_checkpoint".into()),
                root_conversation_id: Some(root_conv),
                created_at_epoch: now,
                updated_at_epoch: now,
                message_count: sliced.len(),
            };

            if driver.manifest.kind == DriverKind::Acp && driver.available {
                match actual::AcpLiveSession::connect(
                    new_sid.clone(),
                    &driver,
                    &ctx,
                    record.permission_profile,
                    None, // 故意不复用源原生会话，彻底隔绝后续分支上下文
                    Some(&handoff),
                    self.inner.events_tx.clone(),
                )
                .await
                {
                    Ok(live) => {
                        record.native_session_id =
                            live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        record.status = "ready".into();
                        self.inner.live_acp.lock().await.insert(new_sid.clone(), live);
                    }
                    Err(_) => {
                        // 即使外部 CLI 瞬时建连失败，仍保留截断后的独立分支会话，下条消息自动建连
                        record.status = "stopped".into();
                    }
                }
            } else {
                record.status = "ready".into();
            }

            self.upsert_session_record(&record, true)?;
            self.emit_session_state(&record);

            let session_meta = {
                let map = self.inner.live_acp.lock().await;
                map.get(&new_sid).map(|l| l.meta_snapshot())
            };
            let terminal_spec = actual::build_terminal_launch_spec(
                &driver,
                &record,
                &ctx,
                &settings_path,
                &mcp_path,
            );
            return Ok(json!({
                "ok": true,
                "switched": true,
                "created_checkpoint_session": true,
                "session": record,
                "messages": sliced,
                "session_meta": session_meta,
                "terminal_spec": terminal_spec,
            }));
        }

        // 情况 B：直接切回已有分支/会话，静默保持或续接其原生上下文
        let keep_sid = base_rec.session_id.clone();
        self.stop_other_live_sessions_for_card(&ctx.card_id, Some(&keep_sid))
            .await;

        let already_alive = {
            let map = self.inner.live_acp.lock().await;
            map.get(&keep_sid)
                .is_some_and(|l| l.alive.load(std::sync::atomic::Ordering::Acquire))
        };

        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            &keep_sid,
            &ctx,
            base_rec.permission_profile,
            &is_safe_host_id,
        )?;

        let mut acp_ok = true;
        if driver.manifest.kind == DriverKind::Acp && driver.available && !already_alive {
            let handoff = actual::build_branch_handoff_brief(
                &base_rec,
                &full_msgs,
                &ctx,
                branch_summary,
            );
            match actual::AcpLiveSession::connect(
                keep_sid.clone(),
                &driver,
                &ctx,
                base_rec.permission_profile,
                base_rec.native_session_id.as_deref(),
                Some(&handoff),
                self.inner.events_tx.clone(),
            )
            .await
            {
                Ok(live) => {
                    base_rec.native_session_id =
                        live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    self.inner.live_acp.lock().await.insert(keep_sid.clone(), live);
                }
                Err(_) => {
                    acp_ok = false;
                }
            }
        }

        if base_rec.last_user_message.is_none() {
            base_rec.last_user_message = actual::extract_last_user_message(&full_msgs);
        }
        base_rec.status = if acp_ok { "ready".into() } else { "stopped".into() };
        base_rec.last_error = None;
        if ctx.active_step_id.is_some() {
            base_rec.last_step_id = ctx.active_step_id.clone();
        }
        base_rec.updated_at_epoch = actual::now_epoch_secs();
        base_rec.message_count = full_msgs.len().max(base_rec.message_count);
        self.upsert_session_record(&base_rec, true)?;
        self.emit_session_state(&base_rec);

        let session_meta = {
            let map = self.inner.live_acp.lock().await;
            map.get(&keep_sid).map(|l| l.meta_snapshot())
        };
        let terminal_spec = actual::build_terminal_launch_spec(
            &driver,
            &base_rec,
            &ctx,
            &settings_path,
            &mcp_path,
        );
        Ok(json!({
            "ok": true,
            "switched": true,
            "created_checkpoint_session": false,
            "session": base_rec,
            "messages": full_msgs,
            "session_meta": session_meta,
            "terminal_spec": terminal_spec,
        }))
    }

    async fn stop_other_live_sessions_for_card(&self, card_id: &str, keep_session_id: Option<&str>) {
        let same_card_ids: Vec<String> = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            actual::load_sessions_index(&self.inner.runs_root)
                .sessions
                .into_iter()
                .filter(|s| s.card_id == card_id && keep_session_id != Some(s.session_id.as_str()))
                .map(|s| s.session_id)
                .collect()
        };
        let mut to_shutdown = Vec::new();
        {
            let mut map = self.inner.live_acp.lock().await;
            for sid in &same_card_ids {
                if let Some(live) = map.remove(sid) {
                    to_shutdown.push((sid.clone(), live));
                }
            }
        }
        for (sid, live) in to_shutdown {
            live.shutdown().await;
            if let Ok(mut rec) = self.get_session_record(&sid) {
                rec.status = "stopped".into();
                rec.updated_at_epoch = actual::now_epoch_secs();
                let _ = self.upsert_session_record(&rec, false);
                self.emit_session_state(&rec);
            }
        }
    }

    pub async fn switch_driver(
        &self,
        from_session_id: Option<&str>,
        next_driver_id: &str,
        profile: PermissionProfile,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        if let Some(old_sid) = from_session_id {
            self.stop_session(old_sid).await;
        }
        self.start_session(ctx, next_driver_id, profile, None, from_session_id)
            .await
    }

    pub async fn send_prompt(
        &self,
        req: SendPromptRequest,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        let mut record = self.get_session_record(&req.session_id)?;
        // 兜底安全网：若用户通过 send_prompt 直接发送了宿主级斜杠命令（如 /usage /sessions /login /logout /model），
        // 直接在宿主侧拦截执行，绝不把控制命令发给模型瞎回复。
        if req.picked_context.is_none()
            && req.attachments.is_empty()
            && req.annotation_ids.is_empty()
            && let Some((cmd_name, _)) = actual::parse_slash_input(&req.text)
            && actual::is_host_slash_command(&cmd_name)
        {
            return self
                .exec_slash_command(
                    Some(&req.session_id),
                    &record.driver_id,
                    &req.text,
                    ctx,
                    true,
                )
                .await;
        }
        let driver = actual::find_driver(&self.inner.runs_root, &record.driver_id)
            .ok_or_else(|| format!("驱动 `{}` 不存在", record.driver_id))?;

        // 确保本对话在首轮提问变动文件前已有 #0 初始底稿检查点（仅首次自动补录，绝不污染已有检查点）
        self.ensure_baseline_checkpoint_if_missing(
            &record,
            &ctx,
            req.draft_snapshot.clone(),
            req.preset_snapshot.clone(),
            req.latest_trial_id.clone(),
        )
        .await;

        let now = actual::now_epoch_secs();
        let user_msg = AgentMessageEntry {
            id: actual::next_message_id(),
            epoch: now,
            role: "user".into(),
            sender: "我".into(),
            driver_id: record.driver_id.clone(),
            text: req.text.trim().to_owned(),
            thinking: None,
            tool_call_id: None,
            tool_name: None,
            tool_status: None,
            tool_input: req.picked_context.clone(),
            tool_output: None,
            tools: Vec::new(),
            step_id: ctx.active_step_id.clone(),
            trial_id: None,
            attachments: req.attachments.clone(),
            rollback_ref: None,
            rich_card: None,
        };
        let prior_msgs_for_replay =
            if matches!(driver.manifest.kind, DriverKind::Builtin | DriverKind::StreamJson) {
                actual::load_session_messages(
                    &self.inner.runs_root,
                    &req.session_id,
                    200,
                    &is_safe_host_id,
                )
            } else {
                Vec::new()
            };
        let _ = actual::append_session_message(
            &self.inner.runs_root,
            &req.session_id,
            &user_msg,
            &is_safe_host_id,
        );
        if let Some(snippet) = actual::extract_last_user_message(std::slice::from_ref(&user_msg)) {
            record.last_user_message = Some(snippet);
        }
        record.message_count += 1;
        record.status = "running".into();
        record.last_step_id = ctx.active_step_id.clone();
        record.updated_at_epoch = now;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        let assistant_msg_id = actual::next_message_id();
        let encode_b64 = |b: &[u8]| author_trial::encode_base64(b);

        type TurnResult = Result<
            (String, String, Option<String>, Vec<Value>, Option<String>),
            (String, String, Option<String>, Vec<Value>),
        >;

        let result: TurnResult = match driver.manifest.kind {
            DriverKind::Acp => {
                // 若连接断开则先自动续接
                let live_res = {
                    let existing = self.inner.live_acp.lock().await.get(&req.session_id).cloned();
                    if let Some(s) =
                        existing.filter(|s| s.alive.load(std::sync::atomic::Ordering::Acquire))
                    {
                        Ok(s)
                    } else {
                        let prev_msgs = actual::load_session_messages(
                            &self.inner.runs_root,
                            &req.session_id,
                            200,
                            &is_safe_host_id,
                        );
                        let handoff = actual::build_handoff_brief(&record, &prev_msgs, &ctx);
                        match actual::AcpLiveSession::connect(
                            req.session_id.clone(),
                            &driver,
                            &ctx,
                            record.permission_profile,
                            record.native_session_id.as_deref(),
                            Some(&handoff),
                            self.inner.events_tx.clone(),
                        )
                        .await
                        {
                            Ok(reconnected) => {
                                self.inner
                                    .live_acp
                                    .lock()
                                    .await
                                    .insert(req.session_id.clone(), reconnected.clone());
                                Ok(reconnected)
                            }
                            Err(e) => Err((e, String::new(), None, Vec::new())),
                        }
                    }
                };
                match live_res {
                    Ok(live) => {
                        let supports_img =
                            live.supports_image.load(std::sync::atomic::Ordering::Acquire);
                        let (_, blocks) =
                            actual::build_prompt_blocks(&req, &ctx, supports_img, &encode_b64);
                        let nid = live
                            .native_session_id
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .clone();
                        match live.send_prompt(&assistant_msg_id, blocks).await {
                            Ok(outcome) => Ok((
                                outcome.stop_reason,
                                outcome.text,
                                outcome.thinking,
                                outcome.tools,
                                nid,
                            )),
                            Err(partial) => Err(partial),
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            DriverKind::StreamJson => {
                let runtime_res = actual::write_session_runtime_files(
                    &self.inner.runs_root,
                    &req.session_id,
                    &ctx,
                    record.permission_profile,
                    &is_safe_host_id,
                )
                .map_err(|e| (e, String::new(), None, Vec::new()));
                match runtime_res {
                    Ok((_, mcp_path, _)) => {
                        let (mut composed, _) =
                            actual::build_prompt_blocks(&req, &ctx, false, &encode_b64);
                        // 若该流式会话刚从检查点回溯（native_session_id 已重置为 None）且已有历史对话，则注入 100% 原文对话历史
                        if record.native_session_id.is_none()
                            && prior_msgs_for_replay
                                .iter()
                                .any(|m| matches!(m.role.as_str(), "user" | "assistant"))
                        {
                            let dummy_cp = actual::CheckpointRecord {
                                schema: actual::CHECKPOINT_SCHEMA.into(),
                                checkpoint_id: record.branch_id.clone(),
                                card_id: ctx.card_id.clone(),
                                conversation_id: record
                                    .root_conversation_id
                                    .clone()
                                    .unwrap_or_else(|| record.session_id.clone()),
                                session_id: record.session_id.clone(),
                                seq: 0,
                                is_baseline: false,
                                kind: "turn".into(),
                                title: ctx.branch_name.clone(),
                                detail: None,
                                user_prompt: None,
                                assistant_snippet: None,
                                tool_names: Vec::new(),
                                native_session_id: None,
                                driver_id: record.driver_id.clone(),
                                permission_profile: record.permission_profile,
                                active_step_id: ctx.active_step_id.clone(),
                                active_preset_id: None,
                                latest_trial_id: record.last_trial_id.clone(),
                                message_count: prior_msgs_for_replay.len(),
                                has_workspace_snapshot: false,
                                workspace_file_count: 0,
                                parent_checkpoint_id: None,
                                created_at_epoch: now,
                                updated_at_epoch: now,
                            };
                            let replay = actual::build_verbatim_checkpoint_handoff(
                                &dummy_cp,
                                &prior_msgs_for_replay,
                                &ctx,
                            );
                            composed = format!("{replay}\n\n---\n用户最新指令：\n{composed}");
                        }
                        match actual::run_stream_json_turn(
                            &req.session_id,
                            &assistant_msg_id,
                            &driver,
                            &ctx,
                            record.permission_profile,
                            record.native_session_id.as_deref(),
                            &mcp_path,
                            &composed,
                            &self.inner.events_tx,
                        )
                        .await
                        {
                            Ok((nid, text)) => Ok(("end_turn".into(), text, None, Vec::new(), nid)),
                            Err(e) => Err((e, String::new(), None, Vec::new())),
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            DriverKind::Builtin => {
                let (composed, _) = actual::build_prompt_blocks(&req, &ctx, false, &encode_b64);
                let reply = actual::run_builtin_turn(
                    &ctx,
                    record.permission_profile,
                    &prior_msgs_for_replay,
                    &composed,
                    req.builtin_llm.as_ref(),
                )
                .await;
                let _ = self.inner.events_tx.send(AgentUiEvent::MessageDelta {
                    session_id: req.session_id.clone(),
                    message_id: assistant_msg_id.clone(),
                    channel: "text".into(),
                    delta: reply.clone(),
                });
                Ok(("end_turn".into(), reply, None, Vec::new(), None))
            }
            DriverKind::PtyOnly | DriverKind::SdkSidecar => Ok((
                "terminal_only".into(),
                format!(
                    "驱动 `{}` 当前为终端/外部 SDK 模式，请点击顶部「↗ 外弹特调 CLI」一键打开已挂载 `author-mcp` 的原生终端窗口。",
                    driver.manifest.name
                ),
                None,
                Vec::new(),
                record.native_session_id.clone(),
            )),
        };

        match result {
            Ok((stop_reason, text, thinking, tools, native_id)) => {
                if let Some(nid) = native_id {
                    record.native_session_id = Some(nid);
                }
                record.status = "ready".into();
                record.last_error = None;
                record.updated_at_epoch = actual::now_epoch_secs();
                let reply_trial_id = tools
                    .iter()
                    .rev()
                    .find_map(|t| t["trial_id"].as_str().map(str::to_owned))
                    .or_else(|| req.latest_trial_id.clone());
                if reply_trial_id.is_some() {
                    record.last_trial_id = reply_trial_id.clone();
                }
                let reply_msg = AgentMessageEntry {
                    id: assistant_msg_id,
                    epoch: record.updated_at_epoch,
                    role: "assistant".into(),
                    sender: driver.manifest.name.clone(),
                    driver_id: driver.manifest.id.clone(),
                    text,
                    thinking,
                    tool_call_id: None,
                    tool_name: None,
                    tool_status: None,
                    tool_input: None,
                    tool_output: None,
                    tools,
                    step_id: ctx.active_step_id.clone(),
                    trial_id: reply_trial_id.clone(),
                    attachments: Vec::new(),
                    rollback_ref: None,
                    rich_card: None,
                };
                let _ = actual::append_session_message(
                    &self.inner.runs_root,
                    &req.session_id,
                    &reply_msg,
                    &is_safe_host_id,
                );
                record.message_count += 1;
                self.upsert_session_record(&record, true)?;
                self.emit_session_state(&record);
                let _ = self.inner.events_tx.send(AgentUiEvent::TurnCompleted {
                    session_id: req.session_id.clone(),
                    stop_reason: stop_reason.clone(),
                    message: reply_msg.clone(),
                });

                // 每轮 Agent 回复结束后自动落盘一个 100% 完整检查点（全文 messages + 源码工作区 + 冻结原生 ACP session/fork）
                let turn_title = actual::extract_last_user_message(std::slice::from_ref(&user_msg))
                    .map(|s| {
                        let chars: Vec<char> = s.chars().collect();
                        if chars.len() > 26 {
                            format!("{}…", chars.into_iter().take(25).collect::<String>())
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| "Agent 对话轮次".to_owned());
                let turn_cp = self
                    .capture_checkpoint_internal(
                        &record,
                        &ctx,
                        "turn",
                        &turn_title,
                        actual::extract_last_assistant_snippet(std::slice::from_ref(&reply_msg))
                            .as_deref(),
                        req.draft_snapshot,
                        req.preset_snapshot,
                        reply_trial_id,
                        true,
                    )
                    .await
                    .ok();
                let all_cps = self.load_checkpoints_for_card_vec(&ctx.card_id);

                Ok(json!({
                    "ok": true,
                    "session": record,
                    "stop_reason": stop_reason,
                    "user_message": user_msg,
                    "message": reply_msg,
                    "checkpoint": turn_cp,
                    "checkpoints": all_cps,
                    "active_checkpoint_id": turn_cp.as_ref().map(|c| c.checkpoint_id.clone()),
                }))
            }
            Err((err, partial_text, partial_thinking, partial_tools)) => {
                // 若取消/超时前 Agent 已流式输出部分回复或执行过工具，立即保留落盘，绝不丢失已生成内容
                if !partial_text.trim().is_empty()
                    || partial_thinking.is_some()
                    || !partial_tools.is_empty()
                {
                    let partial_msg = AgentMessageEntry {
                        id: assistant_msg_id,
                        epoch: actual::now_epoch_secs(),
                        role: "assistant".into(),
                        sender: driver.manifest.name.clone(),
                        driver_id: driver.manifest.id.clone(),
                        text: if partial_text.trim().is_empty() {
                            "（本轮执行已中断，以上为中断前已完成的工具调用记录。）".into()
                        } else {
                            partial_text
                        },
                        thinking: partial_thinking,
                        tool_call_id: None,
                        tool_name: None,
                        tool_status: None,
                        tool_input: None,
                        tool_output: None,
                        tools: partial_tools,
                        step_id: ctx.active_step_id.clone(),
                        trial_id: None,
                        attachments: Vec::new(),
                        rollback_ref: None,
                        rich_card: None,
                    };
                    let _ = actual::append_session_message(
                        &self.inner.runs_root,
                        &req.session_id,
                        &partial_msg,
                        &is_safe_host_id,
                    );
                    record.message_count += 1;
                }
                telemetry::write_operator_diag(
                    "agent_host",
                    "C3e",
                    "C3e",
                    "agent.turn_failed",
                    CODE_PATH,
                    &err,
                );
                record.status = "disconnected".into();
                record.last_error = Some(err.clone());
                record.updated_at_epoch = actual::now_epoch_secs();
                self.upsert_session_record(&record, true)?;
                self.emit_session_state(&record);
                Err(err)
            }
        }
    }

    pub async fn cancel_prompt(&self, session_id: &str) -> bool {
        let live = { self.inner.live_acp.lock().await.get(session_id).cloned() };
        if let Some(live) = live {
            live.cancel_turn().await;
            return true;
        }
        false
    }

    pub async fn reply_permission(
        &self,
        session_id: &str,
        request_id: &str,
        option_id: Option<&str>,
    ) -> bool {
        if let Some(live) = self.inner.live_acp.lock().await.get(session_id).cloned() {
            return live.resolve_permission(request_id, option_id);
        }
        false
    }

    pub async fn launch_terminal(
        &self,
        session_id: Option<&str>,
        driver_id: &str,
        profile: PermissionProfile,
        ctx: CfCardContext,
        spawn_window: bool,
    ) -> Result<Value, String> {
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("驱动 `{driver_id}` 不存在"))?;
        if !driver.manifest.supports_terminal {
            return Err(format!("驱动 `{}` 不支持 CLI 终端启动", driver.manifest.name));
        }
        let record = match session_id.and_then(|sid| self.get_session_record(sid).ok()) {
            Some(r) => r,
            None => {
                let now = actual::now_epoch_secs();
                let r = AgentSessionRecord {
                    schema: actual::SESSION_SCHEMA.into(),
                    session_id: actual::next_session_id(),
                    card_id: ctx.card_id.clone(),
                    branch_id: ctx.branch_name.clone(),
                    driver_id: driver.manifest.id.clone(),
                    permission_profile: profile,
                    view_mode: "cli".into(),
                    native_session_id: None,
                    status: "ready".into(),
                    title: format!("{} · CLI 终端", driver.manifest.name),
                    last_step_id: ctx.active_step_id.clone(),
                    last_trial_id: None,
                    last_error: None,
                    handoff_from_session: None,
                    last_user_message: None,
                    session_kind: Some("conversation".into()),
                    root_conversation_id: None,
                    created_at_epoch: now,
                    updated_at_epoch: now,
                    message_count: 0,
                };
                self.upsert_session_record(&r, true)?;
                r
            }
        };

        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            &record.session_id,
            &ctx,
            profile,
            &is_safe_host_id,
        )?;
        let spec = actual::build_terminal_launch_spec(&driver, &record, &ctx, &settings_path, &mcp_path);
        let launched = if spawn_window {
            if !driver.available {
                return Err(format!("未检测到本机 `{}` 可执行程序", driver.manifest.executable));
            }
            actual::spawn_external_terminal(&spec)?;
            true
        } else {
            false
        };
        Ok(json!({
            "ok": true,
            "launched": launched,
            "session": record,
            "terminal_spec": spec,
        }))
    }

    pub async fn stop_session(&self, session_id: &str) {
        let live = { self.inner.live_acp.lock().await.remove(session_id) };
        if let Some(live) = live {
            live.shutdown().await;
        }
        if let Ok(mut rec) = self.get_session_record(session_id) {
            rec.status = "stopped".into();
            rec.updated_at_epoch = actual::now_epoch_secs();
            let _ = self.upsert_session_record(&rec, false);
            self.emit_session_state(&rec);
        }
    }

    /// 彻底删除指定对话及其归属的分支检查点会话：停止活跃子进程、清理磁盘目录并更新活跃索引。
    pub async fn delete_session(&self, session_id: &str) -> Result<Value, String> {
        if !is_safe_host_id(session_id) {
            return Err(format!("会话 ID `{session_id}` 不合法"));
        }
        let (card_id, to_delete): (String, Vec<String>) = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let idx = actual::load_sessions_index(&self.inner.runs_root);
            let target = idx
                .sessions
                .iter()
                .find(|s| s.session_id == session_id)
                .ok_or_else(|| format!("未找到会话 `{session_id}`"))?;
            let cid = target.card_id.clone();
            let ids: Vec<String> = idx
                .sessions
                .iter()
                .filter(|s| {
                    s.session_id == session_id
                        || s.root_conversation_id.as_deref() == Some(session_id)
                })
                .map(|s| s.session_id.clone())
                .collect();
            (cid, ids)
        };

        // 先有界关闭并移除涉及会话的活跃 ACP 子进程
        let mut lives_to_stop = Vec::new();
        {
            let mut map = self.inner.live_acp.lock().await;
            for sid in &to_delete {
                if let Some(live) = map.remove(sid) {
                    lives_to_stop.push(live);
                }
            }
        }
        for live in lives_to_stop {
            live.shutdown().await;
        }

        // 删除对应磁盘目录并更新 sessions.json 索引
        let (next_active_id, remaining_sessions, next_messages) = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            for sid in &to_delete {
                let _ = actual::remove_session_dir(&self.inner.runs_root, sid, &is_safe_host_id);
            }
            let mut idx = actual::load_sessions_index(&self.inner.runs_root);
            idx.sessions
                .retain(|s| !to_delete.iter().any(|del| del == &s.session_id));

            let card_remaining: Vec<AgentSessionRecord> = idx
                .sessions
                .iter()
                .filter(|s| s.card_id == card_id)
                .cloned()
                .collect();

            let active_was_deleted = idx
                .active_by_card
                .get(&card_id)
                .is_some_and(|cur| to_delete.iter().any(|del| del == cur));

            let next_active = if active_was_deleted || !idx.active_by_card.contains_key(&card_id) {
                let picked = card_remaining
                    .iter()
                    .find(|s| s.session_kind.as_deref() != Some("branch_checkpoint"))
                    .or_else(|| card_remaining.first())
                    .map(|s| s.session_id.clone());
                if let Some(ref pid) = picked {
                    idx.active_by_card.insert(card_id.clone(), pid.clone());
                } else {
                    idx.active_by_card.remove(&card_id);
                }
                picked
            } else {
                idx.active_by_card.get(&card_id).cloned()
            };

            actual::save_sessions_index(&self.inner.runs_root, &idx)?;
            // 同步级联清理归属于已删除对话的所有完整检查点目录与索引
            let mut cp_idx = actual::load_checkpoints_index(
                &self.inner.runs_root,
                &card_id,
                &is_safe_host_id,
            );
            let mut cp_changed = false;
            let doomed_cps: Vec<String> = cp_idx
                .checkpoints
                .iter()
                .filter(|c| {
                    to_delete
                        .iter()
                        .any(|del| del == &c.conversation_id || del == &c.session_id)
                })
                .map(|c| c.checkpoint_id.clone())
                .collect();
            for cid in &doomed_cps {
                let _ = actual::remove_checkpoint_dir(
                    &self.inner.runs_root,
                    &card_id,
                    cid,
                    &is_safe_host_id,
                );
                cp_changed = true;
            }
            if cp_changed {
                cp_idx
                    .checkpoints
                    .retain(|c| !doomed_cps.iter().any(|d| d == &c.checkpoint_id));
                for del in &to_delete {
                    cp_idx.active_by_conversation.remove(del);
                }
                let _ = actual::save_checkpoints_index(
                    &self.inner.runs_root,
                    &card_id,
                    &cp_idx,
                    &is_safe_host_id,
                );
            }
            let msgs = next_active
                .as_deref()
                .map(|sid| actual::load_session_messages(&self.inner.runs_root, sid, 80, &is_safe_host_id))
                .unwrap_or_default();
            (next_active, card_remaining, msgs)
        };

        Ok(json!({
            "ok": true,
            "deleted_ids": to_delete,
            "card_id": card_id,
            "active_session_id": next_active_id,
            "sessions": remaining_sessions,
            "messages": next_messages,
        }))
    }

    /// 彻底停掉并清理指定卡带下的全部代理会话进程、会话目录与检查点快照（供删除卡带时级联调用）。
    pub async fn delete_sessions_for_card(&self, card_id: &str) -> Result<usize, String> {
        if !is_safe_host_id(card_id) {
            return Err(format!("卡带 ID `{card_id}` 不合法"));
        }
        let sids: Vec<String> = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            actual::load_sessions_index(&self.inner.runs_root)
                .sessions
                .into_iter()
                .filter(|s| s.card_id == card_id)
                .map(|s| s.session_id)
                .collect()
        };

        let mut lives_to_stop = Vec::new();
        {
            let mut map = self.inner.live_acp.lock().await;
            for sid in &sids {
                if let Some(live) = map.remove(sid) {
                    lives_to_stop.push(live);
                }
            }
        }
        for live in lives_to_stop {
            live.shutdown().await;
        }

        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        for sid in &sids {
            let _ = actual::remove_session_dir(&self.inner.runs_root, sid, &is_safe_host_id);
        }
        let mut idx = actual::load_sessions_index(&self.inner.runs_root);
        idx.sessions.retain(|s| s.card_id != card_id);
        idx.active_by_card.remove(card_id);
        actual::save_sessions_index(&self.inner.runs_root, &idx)?;

        if let Ok(cp_card_dir) =
            actual::checkpoints_card_dir(&self.inner.runs_root, card_id, &is_safe_host_id)
            && cp_card_dir.exists()
        {
            let _ = std::fs::remove_dir_all(&cp_card_dir);
        }
        Ok(sids.len())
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

    fn get_session_record(&self, session_id: &str) -> Result<AgentSessionRecord, String> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let idx = actual::load_sessions_index(&self.inner.runs_root);
        idx.sessions
            .into_iter()
            .find(|s| s.session_id == session_id)
            .ok_or_else(|| format!("未找到会话 `{session_id}`"))
    }

    fn upsert_session_record(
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

    fn emit_session_state(&self, rec: &AgentSessionRecord) {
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

    /// 列出当前驱动与活跃会话的全部可用斜杠命令（宿主控制命令 + ACP 推送的原生 Agent 命令）及实时元数据。
    pub async fn list_commands_and_meta(
        &self,
        session_id: Option<&str>,
        driver_id: &str,
    ) -> Result<Value, String> {
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        let live_meta = if let Some(sid) = session_id {
            let map = self.inner.live_acp.lock().await;
            map.get(sid).map(|l| l.meta_snapshot())
        } else {
            None
        };
        let acp_logout = live_meta
            .as_ref()
            .and_then(|m| m["supports_logout"].as_bool())
            .unwrap_or(false);
        let host_commands = actual::host_slash_commands(&driver, acp_logout);
        let agent_commands: Vec<Value> = live_meta
            .as_ref()
            .and_then(|m| m["available_commands"].as_array())
            .map(|arr| {
                arr.iter()
                    .map(|c| {
                        json!({
                            "name": c["name"].as_str().unwrap_or(""),
                            "scope": "agent",
                            "icon": "⚡",
                            "description": c["description"].as_str().unwrap_or("驱动原生 Agent 斜杠命令"),
                            "takes_arg": true,
                            "supported": true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(json!({
            "ok": true,
            "driver_id": driver.manifest.id,
            "driver_name": driver.manifest.name,
            "host_commands": host_commands,
            "agent_commands": agent_commands,
            "session_meta": live_meta,
        }))
    }

    /// 实时切换活跃 ACP 会话的模型、思考深度或执行模式（无需重启会话）。
    pub async fn set_session_config(
        &self,
        session_id: &str,
        kind: &str,
        config_id: Option<&str>,
        value: &str,
    ) -> Result<Value, String> {
        let live = self
            .inner
            .live_acp
            .lock()
            .await
            .get(session_id)
            .cloned()
            .ok_or_else(|| "当前会话未建立活跃 ACP 连接，请先发送一条消息或启动 ACP 会话后再切换".to_owned())?;
        let rpc_res = match kind {
            "model" => live.set_model(value).await?,
            "mode" => live.set_mode(value).await?,
            "config" => {
                let cid = config_id.ok_or("缺少 config_id")?;
                live.set_config_option(cid, value).await?
            }
            other => return Err(format!("不支持的配置项类型 `{other}`")),
        };
        let meta = live.meta_snapshot();
        let _ = self.inner.events_tx.send(AgentUiEvent::SessionMetaUpdated {
            session_id: session_id.to_owned(),
            meta: meta.clone(),
        });
        Ok(json!({
            "ok": true,
            "session_id": session_id,
            "kind": kind,
            "value": value,
            "result": rpc_res,
            "session_meta": meta,
        }))
    }

    /// 将驱动原生的历史会话（如 `agy` 的 `session/list` 中某条会话）接管并恢复进 CF 设计台。
    pub async fn attach_native_session(
        &self,
        ctx: CfCardContext,
        driver_id: &str,
        native_session_id: &str,
        profile: PermissionProfile,
        title: Option<&str>,
    ) -> Result<Value, String> {
        let native_trimmed = native_session_id.trim();
        if native_trimmed.is_empty() || native_trimmed.len() > 160 {
            return Err("原生会话 ID 不合法".into());
        }
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        if !driver.available {
            return Err(format!("驱动 `{}` 当前不可用", driver.manifest.name));
        }

        // 若本卡带账本中已绑定过该原生会话，直接续接它；否则新建一条 CF 会话记录并接管恢复
        let existing_sid = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            actual::load_sessions_index(&self.inner.runs_root)
                .sessions
                .into_iter()
                .find(|s| {
                    s.driver_id == driver_id
                        && s.native_session_id.as_deref() == Some(native_trimmed)
                })
                .map(|s| s.session_id)
        };
        if let Some(sid) = existing_sid {
            return self.resume_session(&sid, ctx).await;
        }

        let now = actual::now_epoch_secs();
        let session_id = actual::next_session_id();
        let rec = AgentSessionRecord {
            schema: actual::SESSION_SCHEMA.into(),
            session_id: session_id.clone(),
            card_id: ctx.card_id.clone(),
            branch_id: ctx.branch_name.clone(),
            driver_id: driver.manifest.id.clone(),
            permission_profile: profile,
            view_mode: if driver.supports_agent_ui { "agent".into() } else { "cli".into() },
            native_session_id: Some(native_trimmed.to_owned()),
            status: "starting".into(),
            title: title
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| format!("续接 · {}", s.chars().take(40).collect::<String>()))
                .unwrap_or_else(|| format!("续接 · {}", &native_trimmed[..native_trimmed.len().min(8)])),
            last_step_id: ctx.active_step_id.clone(),
            last_trial_id: None,
            last_error: None,
            handoff_from_session: None,
            last_user_message: None,
            session_kind: Some("conversation".into()),
            root_conversation_id: None,
            created_at_epoch: now,
            updated_at_epoch: now,
            message_count: 0,
        };
        self.upsert_session_record(&rec, true)?;
        self.resume_session(&session_id, ctx).await
    }

    /// 本地拦截并执行宿主级 `/` 斜杠命令（/usage /sessions /model /mode /login /logout /status /clear /help /resume），
    /// 零 LLM Token 消耗，返回可直接渲染为交互卡片的结构化结果。
    pub async fn exec_slash_command(
        &self,
        session_id: Option<&str>,
        driver_id: &str,
        raw_command: &str,
        ctx: CfCardContext,
        spawn_window: bool,
    ) -> Result<Value, String> {
        let Some((cmd_name, arg)) = actual::parse_slash_input(raw_command) else {
            return Err("请输入以 `/` 开头的有效命令（例如 `/usage`、`/sessions`、`/login`、`/logout`、`/model`）".into());
        };
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        let live = if let Some(sid) = session_id {
            self.inner.live_acp.lock().await.get(sid).cloned()
        } else {
            None
        };
        let live_meta = live.as_ref().map(|l| l.meta_snapshot());

        // 若不是宿主命令，通知前端应作为驱动原生 Agent 命令走正常对话流
        if !actual::is_host_slash_command(&cmd_name) {
            return Ok(json!({
                "ok": true,
                "handled": false,
                "forward_to_agent": true,
                "command": cmd_name,
                "arg": arg,
            }));
        }

        let now = actual::now_epoch_secs();
        let (summary_text, rich_card, session_action) = match cmd_name.as_str() {
            "usage" | "quota" => {
                let mut tier_name = live_meta
                    .as_ref()
                    .and_then(|m| m["tier_name"].as_str())
                    .map(str::to_owned);
                let context_used = live_meta
                    .as_ref()
                    .and_then(|m| m["context_used"].as_u64())
                    .unwrap_or(0);
                let context_size = live_meta
                    .as_ref()
                    .and_then(|m| m["context_size"].as_u64())
                    .unwrap_or(0);

                if !driver.manifest.usage_args.is_empty() && driver.available {
                    match actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.usage_args,
                        &ctx.cards_root,
                        20,
                    )
                    .await
                    {
                        Ok((raw_text, parsed_json)) => {
                            let groups = parsed_json
                                .as_ref()
                                .and_then(|v| v.pointer("/command/data/groups"))
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            let desc = parsed_json
                                .as_ref()
                                .and_then(|v| v.pointer("/command/data/description"))
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned();
                            if tier_name.is_none() && driver.manifest.id == "antigravity" {
                                tier_name = Some("Google Antigravity 订阅账号".into());
                            }
                            let card = json!({
                                "kind": "usage_card",
                                "driver_id": driver.manifest.id,
                                "driver_name": driver.manifest.name,
                                "tier_name": tier_name,
                                "description": desc,
                                "groups": groups,
                                "raw_text": parsed_json.as_ref().and_then(|v| v["response"].as_str()).unwrap_or(&raw_text),
                                "context_used": context_used,
                                "context_size": context_size,
                                "can_login": !driver.manifest.login_args.is_empty(),
                                "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                            });
                            let txt = format!("已获取 {} 官方实时订阅额度（零 Token 消耗）。", driver.manifest.name);
                            (txt, card, None)
                        }
                        Err(err) => {
                            let card = json!({
                                "kind": "usage_card",
                                "driver_id": driver.manifest.id,
                                "driver_name": driver.manifest.name,
                                "tier_name": tier_name,
                                "groups": [],
                                "error": err,
                                "context_used": context_used,
                                "context_size": context_size,
                                "can_login": !driver.manifest.login_args.is_empty(),
                                "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                            });
                            (format!("读取 {} 额度时返回提示（如未登录可点下方登入按钮）。", driver.manifest.name), card, None)
                        }
                    }
                } else {
                    let card = json!({
                        "kind": "usage_card",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "tier_name": tier_name,
                        "groups": [],
                        "note": format!("当前驱动 `{}` 未提供 CLI 额度查询接口；若已连接会话，下方显示当前上下文窗口占用。", driver.manifest.name),
                        "context_used": context_used,
                        "context_size": context_size,
                        "can_login": !driver.manifest.login_args.is_empty(),
                        "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                    });
                    (format!("已汇总 {} 当前上下文与账号状态。", driver.manifest.name), card, None)
                }
            }
            "sessions" | "resume" => {
                if cmd_name == "resume" && !arg.is_empty() {
                    let profile = session_id
                        .and_then(|sid| self.get_session_record(sid).ok())
                        .map(|r| r.permission_profile)
                        .unwrap_or_default();
                    let attached = self
                        .attach_native_session(ctx, driver_id, &arg, profile, None)
                        .await?;
                    return Ok(json!({
                        "ok": true,
                        "handled": true,
                        "command": "resume",
                        "session_replaced": true,
                        "attached": attached,
                    }));
                }

                let cf_sessions: Vec<Value> = {
                    let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
                    actual::load_sessions_index(&self.inner.runs_root)
                        .sessions
                        .into_iter()
                        .filter(|s| s.card_id == ctx.card_id)
                        .take(12)
                        .map(|s| serde_json::to_value(s).unwrap_or(Value::Null))
                        .collect()
                };

                let mut native_sessions: Vec<Value> = Vec::new();
                let mut native_source = "none";
                if let Some(ref l) = live {
                    if let Ok(list) = l.list_native_sessions(&ctx.cards_root).await {
                        native_sessions = list.into_iter().take(15).collect();
                        native_source = "acp_session_list";
                    }
                }
                if native_sessions.is_empty() && !driver.manifest.list_sessions_args.is_empty() && driver.available {
                    if let Ok((raw_txt, parsed)) = actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.list_sessions_args,
                        &ctx.cards_root,
                        15,
                    )
                    .await
                    {
                        if let Some(arr) = parsed.as_ref().and_then(|v| v["sessions"].as_array()) {
                            native_sessions = arr.iter().take(15).cloned().collect();
                        } else {
                            native_sessions = actual::parse_conversations_list_text(&raw_txt)
                                .into_iter()
                                .take(15)
                                .collect();
                        }
                        native_source = "cli_list";
                    }
                }

                let card = json!({
                    "kind": "sessions_card",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "active_session_id": session_id,
                    "cf_sessions": cf_sessions,
                    "native_sessions": native_sessions,
                    "native_source": native_source,
                });
                let txt = format!(
                    "已拉取 {} 条本卡带会话与 {} 条 {} 原生历史会话，点任意一条即可一键续接。",
                    card["cf_sessions"].as_array().map(|a| a.len()).unwrap_or(0),
                    card["native_sessions"].as_array().map(|a| a.len()).unwrap_or(0),
                    driver.manifest.name
                );
                (txt, card, None)
            }
            "model" | "mode" => {
                if !arg.is_empty() {
                    let sid = session_id
                        .ok_or_else(|| "请先启动或发送一条消息建立 ACP 会话后再切换模型/模式".to_owned())?;
                    let res = self.set_session_config(sid, &cmd_name, None, &arg).await?;
                    let card = json!({
                        "kind": "config_card",
                        "focus": cmd_name,
                        "driver_name": driver.manifest.name,
                        "updated": { "kind": cmd_name, "value": arg },
                        "session_meta": res["session_meta"],
                    });
                    (format!("已将当前会话 {} 实时切换为 `{arg}`（无需重启）。", if cmd_name == "model" { "模型" } else { "执行模式" }), card, None)
                } else {
                    let card = json!({
                        "kind": "config_card",
                        "focus": cmd_name,
                        "driver_name": driver.manifest.name,
                        "session_id": session_id,
                        "session_meta": live_meta,
                        "note": if live_meta.is_none() { "尚未建立活跃 ACP 会话：先点「+ 新会话」或发一条消息即可拉取完整可用模型与思考档位列表。" } else { "" },
                    });
                    (format!("请选择要切换的{}（点击即刻热生效）。", if cmd_name == "model" { "模型或思考深度" } else { "执行模式" }), card, None)
                }
            }
            "login" => {
                if !driver.manifest.login_args.is_empty() && driver.available {
                    let launch = actual::spawn_driver_auth_terminal(
                        &driver,
                        &driver.manifest.login_args,
                        &ctx.cards_root,
                        spawn_window,
                    )?;
                    let card = json!({
                        "kind": "auth_card",
                        "action": "login",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "launched": launch["launched"],
                        "command_line": launch["command_line"],
                        "launch_error": launch["launch_error"],
                        "auth_methods": live_meta.as_ref().and_then(|m| m["auth_methods"].as_array()).cloned().unwrap_or_default(),
                    });
                    let txt = if launch["launched"].as_bool() == Some(true) {
                        format!("已为你弹出 {} 官方登录终端，请在浏览器中完成 Google/账号授权；授权完成后回这里点「/usage」即可刷新订阅额度。", driver.manifest.name)
                    } else {
                        format!("请在本机终端运行下方官方登录命令完成认证：{}", launch["command_line"].as_str().unwrap_or(""))
                    };
                    (txt, card, None)
                } else {
                    let card = json!({
                        "kind": "auth_card",
                        "action": "login",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "launched": false,
                        "note": format!("驱动 `{}` 未声明命令行登录方式；如为内置引擎请在右上角「⚙ 设置」填写 API Key。", driver.manifest.name),
                    });
                    ("当前驱动无需命令行 OAuth 登录。".into(), card, None)
                }
            }
            "logout" => {
                let mut logout_ok = false;
                let detail;
                if let Some(ref l) = live
                    && l.meta.lock().unwrap_or_else(|e| e.into_inner()).supports_logout
                {
                    match l.logout().await {
                        Ok(_) => {
                            logout_ok = true;
                            detail = format!("已通过 ACP 原生 `logout` RPC 登出 {} 账号。", driver.manifest.name);
                        }
                        Err(e) => detail = format!("ACP 登出返回错误：{e}"),
                    }
                } else if driver.manifest.kind == DriverKind::Acp && driver.available {
                    match actual::run_ephemeral_acp_logout(&driver, &ctx.cards_root).await {
                        Ok(_) => {
                            logout_ok = true;
                            detail = format!("已通过 ACP 原生 `logout` RPC 登出 {} 账号。", driver.manifest.name);
                        }
                        Err(e) => detail = format!("ACP 登出失败：{e}"),
                    }
                } else if !driver.manifest.logout_args.is_empty() && driver.available {
                    match actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.logout_args,
                        &ctx.cards_root,
                        15,
                    )
                    .await
                    {
                        Ok((out, _)) => {
                            logout_ok = true;
                            detail = if out.is_empty() {
                                format!("已执行 {} 登出命令。", driver.manifest.name)
                            } else {
                                out
                            };
                        }
                        Err(e) => detail = format!("登出失败：{e}"),
                    }
                } else {
                    detail = format!("当前驱动 `{}` 不支持账号登出。", driver.manifest.name);
                }

                if logout_ok && let Some(sid) = session_id {
                    self.stop_session(sid).await;
                }
                let card = json!({
                    "kind": "auth_card",
                    "action": "logout",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "ok": logout_ok,
                    "detail": detail,
                    "can_login": !driver.manifest.login_args.is_empty(),
                });
                (detail, card, if logout_ok { Some("stopped") } else { None })
            }
            "status" => {
                let mut auth_status_text = None;
                if !driver.manifest.auth_status_args.is_empty() && driver.available {
                    if let Ok((out, _)) = actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.auth_status_args,
                        &ctx.cards_root,
                        10,
                    )
                    .await
                    {
                        auth_status_text = Some(out);
                    }
                }
                let rec = session_id.and_then(|sid| self.get_session_record(sid).ok());
                let card = json!({
                    "kind": "status_card",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "driver_kind": driver.manifest.kind,
                    "resolved_path": driver.resolved_path,
                    "session": rec,
                    "session_meta": live_meta,
                    "auth_status_text": auth_status_text,
                    "card_id": ctx.card_id,
                    "branch_name": ctx.branch_name,
                });
                (format!("当前驱动：{}（{}）。", driver.manifest.name, driver.status_hint), card, None)
            }
            "clear" | "new" => {
                let profile = session_id
                    .and_then(|sid| self.get_session_record(sid).ok())
                    .map(|r| r.permission_profile)
                    .unwrap_or_default();
                if let Some(sid) = session_id {
                    self.stop_session(sid).await;
                }
                let started = self
                    .start_session(ctx, driver_id, profile, None, None)
                    .await?;
                return Ok(json!({
                    "ok": true,
                    "handled": true,
                    "command": cmd_name,
                    "session_replaced": true,
                    "started": started,
                }));
            }
            _ => {
                let cmds = self.list_commands_and_meta(session_id, driver_id).await?;
                let card = json!({
                    "kind": "help_card",
                    "driver_name": driver.manifest.name,
                    "host_commands": cmds["host_commands"],
                    "agent_commands": cmds["agent_commands"],
                });
                ("以下为当前驱动支持的全部 `/` 斜杠命令，点击任意项即可直接触发：".into(), card, None)
            }
        };

        let msg = AgentMessageEntry {
            id: actual::next_message_id(),
            epoch: now,
            role: "system".into(),
            sender: format!("/{cmd_name} · {}", driver.manifest.name),
            driver_id: driver.manifest.id.clone(),
            text: summary_text,
            thinking: None,
            tool_call_id: None,
            tool_name: None,
            tool_status: None,
            tool_input: None,
            tool_output: None,
            tools: Vec::new(),
            step_id: None,
            trial_id: None,
            attachments: Vec::new(),
            rollback_ref: None,
            rich_card: Some(rich_card.clone()),
        };

        if let Some(sid) = session_id {
            let _ = actual::append_session_message(&self.inner.runs_root, sid, &msg, &is_safe_host_id);
        }

        Ok(json!({
            "ok": true,
            "handled": true,
            "command": cmd_name,
            "arg": arg,
            "message": msg,
            "rich_card": rich_card,
            "session_action": session_action,
            "session_meta": live_meta,
        }))
    }

    // ==================== 100% 完整状态检查点（对话全文 + 源码快照 + 原生 ACP 记忆） ====================

    fn load_checkpoints_for_card_vec(&self, card_id: &str) -> Vec<CheckpointRecord> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id).checkpoints
    }

    async fn ensure_baseline_checkpoint_if_missing(
        &self,
        record: &AgentSessionRecord,
        ctx: &CfCardContext,
        draft_snapshot: Option<Value>,
        preset_snapshot: Option<Value>,
        latest_trial_id: Option<String>,
    ) {
        let conv_id = record
            .root_conversation_id
            .clone()
            .unwrap_or_else(|| record.session_id.clone());
        let has_any = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let idx = actual::load_checkpoints_index(
                &self.inner.runs_root,
                &record.card_id,
                &is_safe_host_id,
            );
            idx.checkpoints.iter().any(|c| c.conversation_id == conv_id)
        };
        if has_any {
            return;
        }
        // 若该旧会话在升级前已有历史轮次，先自动按轮次补全历史检查点；否则补一条 #0 初始底稿
        let seeded = self.seed_legacy_checkpoints_for_conversation(&record.card_id, &conv_id);
        if !seeded {
            let _ = self
                .capture_checkpoint_internal(
                    record,
                    ctx,
                    "baseline",
                    "初始底稿",
                    Some("首轮修改前的原始卡带文件与会话起点"),
                    draft_snapshot,
                    preset_snapshot,
                    latest_trial_id,
                    false,
                )
                .await;
        }
    }

    /// 面向升级前已有历史消息的对话：自动按每一轮「用户提问 → Agent 完整回复」补齐可 100% 还原的编号检查点。
    fn seed_legacy_checkpoints_for_conversation(&self, card_id: &str, conv_id: &str) -> bool {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let s_idx = actual::load_sessions_index(&self.inner.runs_root);
        let Some(conv_rec) = s_idx.sessions.iter().find(|s| s.session_id == conv_id).cloned() else {
            return false;
        };
        let mut cp_idx =
            actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id);
        if cp_idx.checkpoints.iter().any(|c| c.conversation_id == conv_id) {
            return false;
        }
        let msgs = actual::load_session_messages(
            &self.inner.runs_root,
            conv_id,
            400,
            &is_safe_host_id,
        );
        let has_turns = msgs
            .iter()
            .any(|m| matches!(m.role.as_str(), "user" | "assistant"));
        if !has_turns {
            return false;
        }
        let slices = actual::slice_legacy_messages_into_turns(&msgs);
        let total = slices.len();
        let card_dir = actual::resolve_card_workspace_dir(
            &self.inner.cards_root,
            card_id,
            &is_safe_host_id,
        )
        .ok();
        let active_sid = s_idx.active_by_card.get(card_id).cloned();
        let conv_is_active = active_sid.as_deref() == Some(conv_id)
            || active_sid.as_deref().is_some_and(|asid| {
                s_idx.sessions.iter().any(|s| {
                    s.session_id == asid && s.root_conversation_id.as_deref() == Some(conv_id)
                })
            });

        let mut prev_cp_id: Option<String> = None;
        let mut last_cp_id: Option<String> = None;

        for (i, (is_base, title, u_prompt, a_snip, slice_msgs)) in slices.into_iter().enumerate() {
            let cp_id = actual::next_checkpoint_id();
            let Ok(cp_dir) =
                actual::checkpoint_dir(&self.inner.runs_root, card_id, &cp_id, &is_safe_host_id)
            else {
                continue;
            };
            if actual::write_checkpoint_messages(&cp_dir, &slice_msgs).is_err() {
                continue;
            }
            let state = CheckpointStateSnapshot {
                draft: None,
                preset: None,
                active_step_id: conv_rec.last_step_id.clone(),
                active_preset_id: None,
                latest_trial_id: conv_rec.last_trial_id.clone(),
                driver_id: conv_rec.driver_id.clone(),
                permission_profile: conv_rec.permission_profile,
            };
            let _ = actual::write_checkpoint_state(&cp_dir, &state);

            let is_last = i + 1 == total;
            let (has_ws, ws_files) = if is_last && conv_is_active {
                if let Some(ref cdir) = card_dir {
                    match actual::snapshot_card_workspace(cdir, &cp_dir, card_id) {
                        Ok((cnt, _)) => (cnt > 0, cnt),
                        Err(_) => (false, 0),
                    }
                } else {
                    (false, 0)
                }
            } else {
                (false, 0)
            };

            let epoch = slice_msgs
                .last()
                .map(|m| m.epoch)
                .unwrap_or(conv_rec.updated_at_epoch);
            let rec = CheckpointRecord {
                schema: actual::CHECKPOINT_SCHEMA.into(),
                checkpoint_id: cp_id.clone(),
                card_id: card_id.to_owned(),
                conversation_id: conv_id.to_owned(),
                session_id: conv_id.to_owned(),
                seq: i as u32,
                is_baseline: is_base,
                kind: if is_base { "baseline".into() } else { "legacy_turn".into() },
                title,
                detail: a_snip.clone(),
                user_prompt: u_prompt,
                assistant_snippet: a_snip,
                tool_names: Vec::new(),
                native_session_id: if is_last {
                    conv_rec.native_session_id.clone()
                } else {
                    None
                },
                driver_id: conv_rec.driver_id.clone(),
                permission_profile: conv_rec.permission_profile,
                active_step_id: conv_rec.last_step_id.clone(),
                active_preset_id: None,
                latest_trial_id: conv_rec.last_trial_id.clone(),
                message_count: slice_msgs.len(),
                has_workspace_snapshot: has_ws,
                workspace_file_count: ws_files,
                parent_checkpoint_id: prev_cp_id.clone(),
                created_at_epoch: epoch,
                updated_at_epoch: epoch,
            };
            prev_cp_id = Some(cp_id.clone());
            last_cp_id = Some(cp_id);
            cp_idx.checkpoints.push(rec);
        }

        if let Some(lcp) = last_cp_id {
            cp_idx
                .active_by_conversation
                .insert(conv_id.to_owned(), lcp);
            let _ = actual::save_checkpoints_index(
                &self.inner.runs_root,
                card_id,
                &cp_idx,
                &is_safe_host_id,
            );
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    async fn capture_checkpoint_internal(
        &self,
        record: &AgentSessionRecord,
        ctx: &CfCardContext,
        kind: &str,
        title: &str,
        detail: Option<&str>,
        draft_snapshot: Option<Value>,
        preset_snapshot: Option<Value>,
        latest_trial_id: Option<String>,
        try_native_fork: bool,
    ) -> Result<CheckpointRecord, String> {
        let conv_id = record
            .root_conversation_id
            .clone()
            .unwrap_or_else(|| record.session_id.clone());

        // 若当前 ACP 进程在线且支持原生 session/fork，立即冻结一份不可变的原生记忆副本！
        let frozen_native_id = if try_native_fork {
            let live_opt = self.inner.live_acp.lock().await.get(&record.session_id).cloned();
            if let Some(live) = live_opt
                && live.alive.load(std::sync::atomic::Ordering::Acquire)
                && live.supports_fork.load(std::sync::atomic::Ordering::Acquire)
            {
                live.fork_native_session(ctx).await.ok()
            } else {
                None
            }
        } else {
            None
        };

        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let msgs = actual::load_session_messages(
            &self.inner.runs_root,
            &record.session_id,
            400,
            &is_safe_host_id,
        );
        let mut idx =
            actual::load_checkpoints_index(&self.inner.runs_root, &record.card_id, &is_safe_host_id);
        let is_baseline = kind == "baseline";
        let next_seq = if is_baseline {
            0
        } else {
            idx.checkpoints
                .iter()
                .filter(|c| c.conversation_id == conv_id)
                .map(|c| c.seq)
                .max()
                .map(|m| m + 1)
                .unwrap_or(1)
        };
        let parent_cp = idx.active_by_conversation.get(&conv_id).cloned();

        let cp_id = actual::next_checkpoint_id();
        let cp_dir =
            actual::checkpoint_dir(&self.inner.runs_root, &record.card_id, &cp_id, &is_safe_host_id)?;
        actual::write_checkpoint_messages(&cp_dir, &msgs)?;

        let active_preset_id = preset_snapshot
            .as_ref()
            .and_then(|p| p["id"].as_str())
            .map(str::to_owned);
        let effective_trial = latest_trial_id.or_else(|| record.last_trial_id.clone());
        let state = CheckpointStateSnapshot {
            draft: draft_snapshot,
            preset: preset_snapshot,
            active_step_id: ctx.active_step_id.clone().or(record.last_step_id.clone()),
            active_preset_id: active_preset_id.clone(),
            latest_trial_id: effective_trial.clone(),
            driver_id: record.driver_id.clone(),
            permission_profile: record.permission_profile,
        };
        actual::write_checkpoint_state(&cp_dir, &state)?;

        let card_dir = actual::resolve_card_workspace_dir(
            &self.inner.cards_root,
            &record.card_id,
            &is_safe_host_id,
        )?;
        let (ws_files, _) = actual::snapshot_card_workspace(&card_dir, &cp_dir, &record.card_id)?;

        let user_prompt = actual::extract_last_user_message(&msgs);
        let assistant_snippet = actual::extract_last_assistant_snippet(&msgs);
        let tool_names: Vec<String> = msgs
            .iter()
            .rev()
            .find(|m| m.role == "assistant")
            .map(|m| {
                m.tools
                    .iter()
                    .filter_map(|t| {
                        t["title"]
                            .as_str()
                            .or_else(|| t["tool_name"].as_str())
                            .map(str::to_owned)
                    })
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();

        let now = actual::now_epoch_secs();
        let cp = CheckpointRecord {
            schema: actual::CHECKPOINT_SCHEMA.into(),
            checkpoint_id: cp_id.clone(),
            card_id: record.card_id.clone(),
            conversation_id: conv_id.clone(),
            session_id: record.session_id.clone(),
            seq: next_seq,
            is_baseline,
            kind: kind.to_owned(),
            title: title.trim().to_owned(),
            detail: detail
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| assistant_snippet.clone()),
            user_prompt,
            assistant_snippet,
            tool_names,
            native_session_id: frozen_native_id,
            driver_id: record.driver_id.clone(),
            permission_profile: record.permission_profile,
            active_step_id: state.active_step_id.clone(),
            active_preset_id,
            latest_trial_id: effective_trial,
            message_count: msgs.len(),
            has_workspace_snapshot: ws_files > 0,
            workspace_file_count: ws_files,
            parent_checkpoint_id: parent_cp,
            created_at_epoch: now,
            updated_at_epoch: now,
        };

        idx.checkpoints.push(cp.clone());
        idx.active_by_conversation.insert(conv_id, cp_id);
        actual::save_checkpoints_index(&self.inner.runs_root, &record.card_id, &idx, &is_safe_host_id)?;
        Ok(cp)
    }

    /// 列出指定卡带下全部完整时间点检查点（若旧会话尚无检查点，自动按真实对话轮次补齐）。
    pub fn list_checkpoints(&self, card_id: &str) -> Result<Value, String> {
        if !is_safe_host_id(card_id) {
            return Err(format!("卡带 ID `{card_id}` 不合法"));
        }
        let conv_ids: Vec<String> = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let s_idx = actual::load_sessions_index(&self.inner.runs_root);
            s_idx
                .sessions
                .iter()
                .filter(|s| {
                    s.card_id == card_id
                        && s.session_kind.as_deref() != Some("branch_checkpoint")
                })
                .map(|s| s.session_id.clone())
                .collect()
        };
        for cid in &conv_ids {
            self.seed_legacy_checkpoints_for_conversation(card_id, cid);
        }

        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let s_idx = actual::load_sessions_index(&self.inner.runs_root);
        let cp_idx =
            actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id);
        let active_raw = s_idx.active_by_card.get(card_id).cloned();
        let active_conv_id = active_raw.as_deref().and_then(|sid| {
            s_idx
                .sessions
                .iter()
                .find(|s| s.session_id == sid)
                .map(|s| {
                    s.root_conversation_id
                        .clone()
                        .unwrap_or_else(|| s.session_id.clone())
                })
        });
        let active_cp_id = active_conv_id
            .as_deref()
            .and_then(|cid| cp_idx.active_by_conversation.get(cid).cloned());

        Ok(json!({
            "ok": true,
            "card_id": card_id,
            "active_conversation_id": active_conv_id,
            "active_checkpoint_id": active_cp_id,
            "active_by_conversation": cp_idx.active_by_conversation,
            "checkpoints": cp_idx.checkpoints,
        }))
    }

    /// 手动/流程编辑时保存一个完整状态检查点（含当前对话全文 + 卡带源码目录快照 + 画布/预设状态 + 原生 ACP fork）。
    pub async fn save_checkpoint(
        &self,
        req: SaveCheckpointRequest,
        ctx: CfCardContext,
    ) -> Result<Value, String> {
        let rec_opt = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let idx = actual::load_sessions_index(&self.inner.runs_root);
            req.session_id
                .as_deref()
                .and_then(|sid| idx.sessions.iter().find(|s| s.session_id == sid).cloned())
                .or_else(|| {
                    idx.active_by_card
                        .get(&ctx.card_id)
                        .and_then(|sid| idx.sessions.iter().find(|s| &s.session_id == sid).cloned())
                })
                .or_else(|| {
                    idx.sessions
                        .iter()
                        .find(|s| s.card_id == ctx.card_id)
                        .cloned()
                })
        };
        let Some(rec) = rec_opt else {
            return Err("当前卡带尚未创建代理会话，无法保存检查点".into());
        };
        self.ensure_baseline_checkpoint_if_missing(
            &rec,
            &ctx,
            req.draft_snapshot.clone(),
            req.preset_snapshot.clone(),
            req.latest_trial_id.clone(),
        )
        .await;

        let kind = if req.kind.trim().is_empty() {
            "edit"
        } else {
            req.kind.trim()
        };
        let title = if req.title.trim().is_empty() {
            "流程状态快照"
        } else {
            req.title.trim()
        };
        let cp = self
            .capture_checkpoint_internal(
                &rec,
                &ctx,
                kind,
                title,
                req.detail.as_deref(),
                req.draft_snapshot,
                req.preset_snapshot,
                req.latest_trial_id,
                kind != "baseline",
            )
            .await?;
        let all_cps = self.load_checkpoints_for_card_vec(&ctx.card_id);
        Ok(json!({
            "ok": true,
            "checkpoint": cp,
            "checkpoints": all_cps,
            "active_checkpoint_id": cp.checkpoint_id,
        }))
    }

    /// 100% 完整时间点还原：同时原子还原卡带源码目录、`messages.jsonl` 全部原文（含用户与 Agent 全部回复、思考与工具调用）、
    /// 原生 ACP 会话记忆（session/resume 冻结副本后立刻 session/fork 派生工作副本，保证冻结检查点永久不可变）、画布/预设状态与最新 X-Ray！
    pub async fn restore_checkpoint(
        &self,
        card_id: &str,
        checkpoint_id: &str,
        ctx_fallback: CfCardContext,
    ) -> Result<Value, String> {
        if !is_safe_host_id(card_id) || !is_safe_host_id(checkpoint_id) {
            return Err("卡带或检查点 ID 不合法".into());
        }

        // 1. 查找目标检查点并读取其消息与 UI 状态快照
        let (target_cp, cp_dir, restored_msgs, state_snap) = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let cp_idx =
                actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id);
            let cp = cp_idx
                .checkpoints
                .iter()
                .find(|c| c.checkpoint_id == checkpoint_id)
                .cloned()
                .ok_or_else(|| format!("未找到检查点 `{checkpoint_id}`"))?;
            let dir = actual::checkpoint_dir(
                &self.inner.runs_root,
                card_id,
                checkpoint_id,
                &is_safe_host_id,
            )?;
            let msgs = actual::load_checkpoint_messages(&dir);
            let st = actual::load_checkpoint_state(&dir);
            (cp, dir, msgs, st)
        };

        // 2. 先中止并关闭本卡带全部活跃 ACP 进程（避免旧 Agent 继续写盘）
        self.stop_other_live_sessions_for_card(card_id, None).await;

        // 3. 100% 原子还原卡带工作区源码与配置文件（绝不动 out/ 缓存）
        let card_dir =
            actual::resolve_card_workspace_dir(&self.inner.cards_root, card_id, &is_safe_host_id)?;
        let (workspace_restored, restored_files, removed_files) =
            if target_cp.has_workspace_snapshot && cp_dir.join("workspace").join("manifest.json").is_file() {
                let (rc, dc) = actual::restore_card_workspace(&card_dir, &cp_dir)?;
                (true, rc, dc)
            } else {
                (false, 0, 0)
            };

        // 4. 从已还原磁盘重新读取 card.json 与全新 X-Ray，并同步 MCP 桥草稿
        let restored_card: Value = std::fs::read_to_string(card_dir.join("card.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .or_else(|| state_snap.draft.as_ref().and_then(|d| d.get("card").cloned()))
            .unwrap_or_else(|| ctx_fallback.card_json.clone());
        let fresh_xray = author_agent::inspect_card_xray(&card_dir, &restored_card);
        let bridge_revision = if let Some(ref draft) = state_snap.draft {
            author_agent::sync_draft_from_desk(&self.inner.runs_root, card_id, draft.clone())
                .ok()
                .and_then(|v| v["revision"].as_u64())
        } else {
            None
        };

        let active_step_id = state_snap
            .active_step_id
            .clone()
            .or_else(|| target_cp.active_step_id.clone())
            .or_else(|| ctx_fallback.active_step_id.clone());
        let fresh_ctx = CfCardContext {
            card_id: card_id.to_owned(),
            card_title: restored_card["title"]
                .as_str()
                .unwrap_or(&ctx_fallback.card_title)
                .to_owned(),
            cards_root: self.inner.cards_root.clone(),
            author_config_path: self.inner.config_path.clone(),
            cli_exe_path: discover_cli_exe_path(),
            active_step_id: active_step_id.clone(),
            branch_name: target_cp.title.clone(),
            card_json: restored_card.clone(),
            xray: Some(fresh_xray.clone()),
            recent_trials: author_trial::list_trials_summary(&self.inner.runs_root, None, 8),
            unresolved_annotations: author_trial::read_trial_feedback(
                &self.inner.runs_root,
                None,
                None,
                true,
            ),
        };

        // 5. 找到目标主对话记录并 100% 原文覆盖写回其 messages.jsonl（零假路标、零截断）
        let target_conv_id = target_cp.conversation_id.clone();
        let now = actual::now_epoch_secs();
        let mut rec = match self.get_session_record(&target_conv_id) {
            Ok(r) => r,
            Err(_) => AgentSessionRecord {
                schema: actual::SESSION_SCHEMA.into(),
                session_id: target_conv_id.clone(),
                card_id: card_id.to_owned(),
                branch_id: target_cp.checkpoint_id.clone(),
                driver_id: target_cp.driver_id.clone(),
                permission_profile: target_cp.permission_profile,
                view_mode: "agent".into(),
                native_session_id: target_cp.native_session_id.clone(),
                status: "starting".into(),
                title: format!("{} · {}", target_cp.driver_id, fresh_ctx.card_title),
                last_step_id: active_step_id.clone(),
                last_trial_id: target_cp.latest_trial_id.clone(),
                last_error: None,
                handoff_from_session: None,
                last_user_message: target_cp.user_prompt.clone(),
                session_kind: Some("conversation".into()),
                root_conversation_id: None,
                created_at_epoch: target_cp.created_at_epoch,
                updated_at_epoch: now,
                message_count: restored_msgs.len(),
            },
        };

        actual::write_session_messages_all(
            &self.inner.runs_root,
            &target_conv_id,
            &restored_msgs,
            &is_safe_host_id,
        )?;
        let (settings_path, mcp_path, _) = actual::write_session_runtime_files(
            &self.inner.runs_root,
            &target_conv_id,
            &fresh_ctx,
            target_cp.permission_profile,
            &is_safe_host_id,
        )?;

        let driver = actual::find_driver(&self.inner.runs_root, &target_cp.driver_id)
            .or_else(|| actual::find_driver(&self.inner.runs_root, &rec.driver_id))
            .ok_or_else(|| format!("驱动 `{}` 不存在", target_cp.driver_id))?;

        // 6. 100% 还原 Agent 原生上下文记忆：
        //    - 若检查点拥有冻结的原生 ACP `native_session_id`：直接 session/resume 该冻结快照，
        //      随后立刻调用 session/fork 派生出工作副本供后续对话推进，确保冻结检查点永远 100% 纯净可反复回溯！
        //    - 若无原生冻结 ID（如 #0 初始底稿、历史旧会话或不支持 fork 的驱动）：
        //      #0 直接起全新干净会话；非空历史则注入 100% 全文无截断的原文对话回溯上下文！
        let mut native_restored = false;
        let has_prior_turns = restored_msgs
            .iter()
            .any(|m| matches!(m.role.as_str(), "user" | "assistant"));
        let verbatim_fallback = if has_prior_turns {
            Some(actual::build_verbatim_checkpoint_handoff(
                &target_cp,
                &restored_msgs,
                &fresh_ctx,
            ))
        } else {
            None
        };

        if driver.manifest.kind == DriverKind::Acp && driver.available {
            match actual::AcpLiveSession::connect(
                target_conv_id.clone(),
                &driver,
                &fresh_ctx,
                target_cp.permission_profile,
                target_cp.native_session_id.as_deref(),
                verbatim_fallback.as_deref(),
                self.inner.events_tx.clone(),
            )
            .await
            {
                Ok(live) => {
                    native_restored =
                        live.resumed_natively.load(std::sync::atomic::Ordering::Acquire);
                    // 关键护城河：从冻结检查点原生恢复后，立刻 fork 出独立工作分支，保护冻结检查点永不被后续对话污染
                    if native_restored
                        && live.supports_fork.load(std::sync::atomic::Ordering::Acquire)
                        && let Ok(working_nid) = live.fork_native_session(&fresh_ctx).await
                    {
                        live.set_active_native_session_id(working_nid);
                    }
                    rec.native_session_id = live
                        .native_session_id
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    rec.status = "ready".into();
                    self.inner
                        .live_acp
                        .lock()
                        .await
                        .insert(target_conv_id.clone(), live);
                }
                Err(_) => {
                    rec.native_session_id = target_cp.native_session_id.clone();
                    rec.status = "stopped".into();
                }
            }
        } else if driver.manifest.kind == DriverKind::StreamJson {
            // 流式 CLI 驱动重置原生 session_id，确保下一轮不误续未来进度而是用 100% 全文回溯上下文
            rec.native_session_id = None;
            rec.status = "ready".into();
        } else {
            rec.native_session_id = None;
            rec.status = "ready".into();
        }

        rec.branch_id = target_cp.checkpoint_id.clone();
        rec.driver_id = driver.manifest.id.clone();
        rec.permission_profile = target_cp.permission_profile;
        rec.last_step_id = active_step_id.clone();
        rec.last_trial_id = state_snap
            .latest_trial_id
            .clone()
            .or_else(|| target_cp.latest_trial_id.clone());
        rec.last_user_message = actual::extract_last_user_message(&restored_msgs);
        rec.last_error = None;
        rec.message_count = restored_msgs.len();
        rec.updated_at_epoch = now;
        self.upsert_session_record(&rec, true)?;
        self.emit_session_state(&rec);

        // 7. 更新该对话的当前活跃检查点指针
        let all_checkpoints = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut cp_idx =
                actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id);
            cp_idx
                .active_by_conversation
                .insert(target_conv_id.clone(), checkpoint_id.to_owned());
            let _ = actual::save_checkpoints_index(
                &self.inner.runs_root,
                card_id,
                &cp_idx,
                &is_safe_host_id,
            );
            cp_idx.checkpoints
        };

        let session_meta = {
            let map = self.inner.live_acp.lock().await;
            map.get(&target_conv_id).map(|l| l.meta_snapshot())
        };
        let terminal_spec = actual::build_terminal_launch_spec(
            &driver,
            &rec,
            &fresh_ctx,
            &settings_path,
            &mcp_path,
        );

        Ok(json!({
            "ok": true,
            "checkpoint": target_cp,
            "checkpoints": all_checkpoints,
            "active_checkpoint_id": checkpoint_id,
            "active_conversation_id": target_conv_id,
            "session": rec,
            "messages": restored_msgs,
            "draft": state_snap.draft,
            "preset": state_snap.preset,
            "card": restored_card,
            "xray": fresh_xray,
            "active_step_id": active_step_id,
            "latest_trial_id": rec.last_trial_id,
            "workspace_restored": workspace_restored,
            "restored_files": restored_files,
            "removed_files": removed_files,
            "native_restored": native_restored,
            "bridge_revision": bridge_revision,
            "session_meta": session_meta,
            "terminal_spec": terminal_spec,
        }))
    }
}
