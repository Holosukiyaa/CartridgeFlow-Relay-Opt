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
    BuiltinLlmOverride, CfCardContext, DriverKind, DriverProbeStatus, McpInjectionMode,
    PermissionProfile, PromptAttachment, SendPromptRequest, SystemPromptMode, build_cf_json_index,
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
            rich_card: None,
        };
        let _ = actual::append_session_message(&self.inner.runs_root, &session_id, &sys_msg, &is_safe_host_id);
        record.message_count = 1;
        self.upsert_session_record(&record, true)?;
        self.emit_session_state(&record);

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
            rich_card: None,
        };
        let _ = actual::append_session_message(&self.inner.runs_root, session_id, &note, &is_safe_host_id);
        record.message_count += 1;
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
            rich_card: None,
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
}
