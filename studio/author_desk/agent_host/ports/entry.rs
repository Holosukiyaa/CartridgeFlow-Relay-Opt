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
    AgentDriverManifest, AgentMessageEntry, AgentSessionRecord, AgentUiEvent, BuiltinLlmOverride,
    CfCardContext, DriverKind, DriverProbeStatus, McpInjectionMode, PermissionProfile,
    PromptAttachment, SendPromptRequest, SystemPromptMode, build_cf_json_index,
    build_cf_system_adaptation, build_handoff_brief, builtin_drivers, session_store_root,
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
        let xray = Some(author_agent::inspect_card_xray(&self.inner.cards_root, &card_json));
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
        let idx = actual::load_sessions_index(&self.inner.runs_root);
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
        let session = idx
            .sessions
            .iter()
            .find(|s| s.session_id == session_id)
            .cloned()
            .ok_or_else(|| format!("未找到会话 `{session_id}`"))?;
        let messages =
            actual::load_session_messages(&self.inner.runs_root, session_id, limit, &is_safe_host_id);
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
            step_id: ctx.active_step_id.clone(),
            trial_id: None,
            attachments: Vec::new(),
            rollback_ref: None,
        };
        let _ = actual::append_session_message(&self.inner.runs_root, &session_id, &sys_msg, &is_safe_host_id);
        record.message_count = 1;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        let terminal_spec =
            actual::build_terminal_launch_spec(&driver, &record, &ctx, &settings_path, &mcp_path);
        Ok(json!({
            "ok": true,
            "session": record,
            "messages": [sys_msg],
            "cf_index": actual::build_cf_json_index(&ctx),
            "terminal_spec": terminal_spec,
        }))
    }

    pub async fn resume_session(
        &self,
        session_id: &str,
        ctx: CfCardContext,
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
            step_id: record.last_step_id.clone(),
            trial_id: record.last_trial_id.clone(),
            attachments: Vec::new(),
            rollback_ref: None,
        };
        let _ = actual::append_session_message(&self.inner.runs_root, session_id, &note, &is_safe_host_id);
        record.message_count += 1;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        let messages =
            actual::load_session_messages(&self.inner.runs_root, session_id, 80, &is_safe_host_id);
        let terminal_spec =
            actual::build_terminal_launch_spec(&driver, &record, &ctx, &settings_path, &mcp_path);
        Ok(json!({
            "ok": true,
            "session": record,
            "messages": messages,
            "terminal_spec": terminal_spec,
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
            // 原生 ACP fork 成功：创建绑定新分支的会话记录并挂入续接状态
            let now = actual::now_epoch_secs();
            let new_sid = actual::next_session_id();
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
                created_at_epoch: now,
                updated_at_epoch: now,
                message_count: 0,
            };
            self.upsert_session_record(&rec, true)?;
            return self.resume_session(&new_sid, ctx).await;
        }

        // 不支持原生 fork 的驱动：走跨会话交接单分叉
        self.start_session(
            ctx,
            &source.driver_id,
            source.permission_profile,
            Some(new_branch_id),
            Some(&source.session_id),
        )
        .await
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
        let driver = actual::find_driver(&self.inner.runs_root, &record.driver_id)
            .ok_or_else(|| format!("驱动 `{}` 不存在", record.driver_id))?;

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
            step_id: ctx.active_step_id.clone(),
            trial_id: None,
            attachments: req.attachments.clone(),
            rollback_ref: None,
        };
        let _ = actual::append_session_message(
            &self.inner.runs_root,
            &req.session_id,
            &user_msg,
            &is_safe_host_id,
        );
        record.message_count += 1;
        record.status = "running".into();
        record.last_step_id = ctx.active_step_id.clone();
        record.updated_at_epoch = now;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

        let assistant_msg_id = actual::next_message_id();
        let encode_b64 = |b: &[u8]| author_trial::encode_base64(b);

        let result: Result<(String, String, Option<String>, Option<String>), String> =
            match driver.manifest.kind {
                DriverKind::Acp => {
                    // 若连接断开则先自动续接
                    let live = {
                        let existing = self.inner.live_acp.lock().await.get(&req.session_id).cloned();
                        if let Some(s) = existing.filter(|s| s.alive.load(std::sync::atomic::Ordering::Acquire)) {
                            s
                        } else {
                            let prev_msgs = actual::load_session_messages(
                                &self.inner.runs_root,
                                &req.session_id,
                                20,
                                &is_safe_host_id,
                            );
                            let handoff = actual::build_handoff_brief(&record, &prev_msgs, &ctx);
                            let reconnected = actual::AcpLiveSession::connect(
                                req.session_id.clone(),
                                &driver,
                                &ctx,
                                record.permission_profile,
                                record.native_session_id.as_deref(),
                                Some(&handoff),
                                self.inner.events_tx.clone(),
                            )
                            .await?;
                            self.inner
                                .live_acp
                                .lock()
                                .await
                                .insert(req.session_id.clone(), reconnected.clone());
                            reconnected
                        }
                    };
                    let supports_img = live.supports_image.load(std::sync::atomic::Ordering::Acquire);
                    let (_, blocks) = actual::build_prompt_blocks(&req, &ctx, supports_img, &encode_b64);
                    let nid = live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    match live.send_prompt(&assistant_msg_id, blocks).await {
                        Ok((stop_reason, text, thinking)) => Ok((stop_reason, text, thinking, nid)),
                        Err(e) => Err(e),
                    }
                }
                DriverKind::StreamJson => {
                    let (_, mcp_path, _) = actual::write_session_runtime_files(
                        &self.inner.runs_root,
                        &req.session_id,
                        &ctx,
                        record.permission_profile,
                        &is_safe_host_id,
                    )?;
                    let (composed, _) = actual::build_prompt_blocks(&req, &ctx, false, &encode_b64);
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
                        Ok((nid, text)) => Ok(("end_turn".into(), text, None, nid)),
                        Err(e) => Err(e),
                    }
                }
                DriverKind::Builtin => {
                    let (composed, _) = actual::build_prompt_blocks(&req, &ctx, false, &encode_b64);
                    let reply = actual::run_builtin_turn(
                        &ctx,
                        record.permission_profile,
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
                    Ok(("end_turn".into(), reply, None, None))
                }
                DriverKind::PtyOnly | DriverKind::SdkSidecar => {
                    Ok((
                        "terminal_only".into(),
                        format!(
                            "驱动 `{}` 当前为终端/外部 SDK 模式，请点击顶部「↗ 外弹特调 CLI」一键打开已挂载 `author-mcp` 的原生终端窗口。",
                            driver.manifest.name
                        ),
                        None,
                        record.native_session_id.clone(),
                    ))
                }
            };

        match result {
            Ok((stop_reason, text, thinking, native_id)) => {
                if let Some(nid) = native_id {
                    record.native_session_id = Some(nid);
                }
                record.status = "ready".into();
                record.last_error = None;
                record.updated_at_epoch = actual::now_epoch_secs();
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
                    step_id: ctx.active_step_id.clone(),
                    trial_id: None,
                    attachments: Vec::new(),
                    rollback_ref: None,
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
                Ok(json!({
                    "ok": true,
                    "session": record,
                    "stop_reason": stop_reason,
                    "message": reply_msg,
                }))
            }
            Err(err) => {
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
}
