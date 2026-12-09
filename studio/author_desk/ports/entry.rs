//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家、C3a 卡带编排与导出、
//! C3c 设计台透视与代理控制、C3d 节点试跑实验室以及 C3e 代理驱动与会话宿主，
//! 提供卡带结构审阅、三档自由度源码透视、可视化草稿编排、AI 原生可插拔引擎会话、外部 Agent 实时桥接与一键导出便携目录卡带包。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    agent_host::{
        AgentDriverManifest, AgentHost, AgentUiEvent, BuiltinLlmOverride, CfCardContext,
        PermissionProfile, PromptAttachment, SendPromptRequest,
    },
    author_agent,
    author_studio::{self, DraftPackageSpec},
    author_trial::{self, BboxNorm, TrialRequest, TrialSweepSpec},
    desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error},
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_author_path};

#[derive(Clone)]
pub struct AuthorDesk {
    host: DesktopHost,
    agent_host: AgentHost,
    config_path: PathBuf,
}

impl AuthorDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Author)?;
        let abs = config_path.canonicalize().unwrap_or_else(|_| config_path.to_path_buf());
        let agent_host = AgentHost::open(
            abs.clone(),
            host.cards_root().to_path_buf(),
            host.runs_root().to_path_buf(),
        );
        Ok(Self {
            host,
            agent_host,
            config_path: abs,
        })
    }

    fn exports_parent_dir(&self) -> PathBuf {
        let runs_root = self.host.runs_root();
        let name = runs_root
            .file_name()
            .map(|n| format!("{}-exports", n.to_string_lossy()))
            .unwrap_or_else(|| "relay-exports".to_owned());
        runs_root.parent().unwrap_or(runs_root).join(name)
    }

    async fn resolve_card_context(
        &self,
        raw: &Value,
        fallback_card_id: Option<&str>,
    ) -> Result<CfCardContext, ApiError> {
        let active_step_id = raw["active_step_id"]
            .as_str()
            .or_else(|| raw["step_id"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let branch_name = raw["branch_name"]
            .as_str()
            .or_else(|| raw["branch_id"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);

        if raw["card"].is_object() && raw["card"]["id"].is_string() {
            return Ok(self.agent_host.build_card_context(
                raw["card"].clone(),
                active_step_id,
                branch_name,
            ));
        }

        let card_id = raw["card_id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or(fallback_card_id)
            .ok_or_else(|| api_error("input.invalid"))?;
        let inspected = self
            .host
            .request(json!({"op": "inspect", "card_id": card_id}))
            .await?;
        Ok(self.agent_host.build_card_context(
            inspected["card"].clone(),
            active_step_id,
            branch_name,
        ))
    }

    pub async fn handle_request(&self, window_label: &str, raw: Value) -> Result<Value, ApiError> {
        if !actual::window_label_matches(window_label) {
            return Err(api_error("operation.denied"));
        }
        match raw["op"].as_str() {
            Some("author_validate_draft") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                Ok(author_studio::validate_draft(&spec, None))
            }
            Some("author_export_package") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                let cards_root = self.host.cards_root().to_path_buf();
                let exports_dir = self.exports_parent_dir();
                tokio::task::spawn_blocking(move || {
                    author_studio::export_portable_package(&spec, &cards_root, &exports_dir, None)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                .map_err(|_| api_error("input.invalid"))
            }
            Some("author_xray") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let inspected = self
                    .host
                    .request(json!({"op": "inspect", "card_id": card_id}))
                    .await?;
                Ok(author_agent::inspect_card_xray(
                    self.host.cards_root(),
                    &inspected["card"],
                ))
            }
            Some("author_agent_status") => {
                let active_card = if let Some(cid) = raw["card_id"].as_str().filter(|s| !s.is_empty()) {
                    self.host
                        .request(json!({"op": "inspect", "card_id": cid}))
                        .await
                        .ok()
                        .map(|v| v["card"].clone())
                } else {
                    None
                };
                Ok(author_agent::read_bridge_status(
                    &self.config_path,
                    self.host.runs_root(),
                    self.host.cards_root(),
                    active_card.as_ref(),
                ))
            }
            Some("author_slot_upsert") => {
                let slot_id = raw["slot_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let item_id = raw["item_id"].as_str();
                let content = raw["content"].clone();
                let res = author_agent::upsert_slot_from_desk(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    slot_id,
                    item_id,
                    content,
                )
                .map_err(|_| api_error("input.invalid"))?;
                self.agent_host.emit_bridge_update(0, "", None, None, None);
                Ok(res)
            }
            Some("author_sync_draft") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let draft = raw["draft"].clone();
                author_agent::sync_draft_from_desk(self.host.runs_root(), card_id, draft)
                    .map_err(|_| api_error("input.invalid"))
            }
            Some("author_step_trial") => {
                let Some(bindings_path) = self.host.bindings_path() else {
                    return Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.no_bindings", "message": "当前 author.json 未配置 bindings.json，无法启动真实节点试跑。"}
                    }));
                };
                let step_id = raw["step_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let card = raw["card"].clone();
                if !card.is_object() {
                    return Err(api_error("input.invalid"));
                }
                let card_id = card["id"].as_str().unwrap_or("").to_owned();
                let default_inputs = raw["default_inputs"].as_object().cloned().unwrap_or_default();
                let overrides = raw["overrides"].as_object().cloned().unwrap_or_default();
                let upstream_overrides = raw["upstream_overrides"].as_object().cloned().unwrap_or_default();
                let downstream = raw["downstream"].as_bool().unwrap_or(false);
                let auto_upstream = raw["auto_upstream"].as_bool().unwrap_or(true);
                let sweep = raw.get("sweep").and_then(Value::as_object).and_then(|obj| {
                    let param = obj.get("param")?.as_str()?.trim().to_owned();
                    let values = obj.get("values")?.as_array()?.clone();
                    if param.is_empty() || values.len() < 2 {
                        return None;
                    }
                    Some(TrialSweepSpec { param, values })
                });
                let req = TrialRequest {
                    card_id: card_id.clone(),
                    step_id: step_id.clone(),
                    overrides,
                    upstream_overrides,
                    downstream,
                    auto_upstream,
                    sweep,
                };
                match author_trial::run_step_trial(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    &bindings_path,
                    &card,
                    &default_inputs,
                    req,
                )
                .await
                {
                    Ok(exec) => {
                        let tid = exec.record.trial_id.clone();
                        author_agent::notify_bridge_trial_event(
                            self.host.runs_root(),
                            Some(&tid),
                            Some(&step_id),
                        );
                        self.agent_host.emit_bridge_update(
                            0,
                            &card_id,
                            Some(step_id.clone()),
                            Some(tid.clone()),
                            Some(step_id.clone()),
                        );
                        let (detail, _) = author_trial::read_trial_detail(
                            self.host.runs_root(),
                            &tid,
                            true,
                            true,
                            true,
                        )
                        .map_err(|_| api_error("run.unavailable"))?;
                        Ok(detail)
                    }
                    Err(msg) => Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.failed", "message": msg}
                    })),
                }
            }
            Some("author_trial_list") => {
                let step_filter = raw["step_id"].as_str().filter(|s| !s.is_empty());
                let limit = raw["limit"].as_u64().unwrap_or(20).clamp(1, 50) as usize;
                Ok(author_trial::list_trials_summary(self.host.runs_root(), step_filter, limit))
            }
            Some("author_trial_read") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let include_logs = raw["include_logs"].as_bool().unwrap_or(true);
                let include_output = raw["include_output"].as_bool().unwrap_or(true);
                let include_images = raw["include_images"].as_bool().unwrap_or(true);
                match author_trial::read_trial_detail(
                    self.host.runs_root(),
                    trial_id,
                    include_logs,
                    include_output,
                    include_images,
                ) {
                    Ok((detail, _)) => Ok(detail),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "trial.not_found", "message": msg}})),
                }
            }
            Some("author_trial_annotate") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let image_index = raw["image_index"].as_u64().unwrap_or(0) as usize;
                let bbox = &raw["bbox"];
                let bbox_norm = BboxNorm {
                    x: bbox["x"].as_f64().unwrap_or(0.0),
                    y: bbox["y"].as_f64().unwrap_or(0.0),
                    w: bbox["w"].as_f64().unwrap_or(0.0),
                    h: bbox["h"].as_f64().unwrap_or(0.0),
                };
                let note = raw["note"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let author = raw["author"].as_str().unwrap_or("author");
                match author_trial::add_trial_annotation(
                    self.host.runs_root(),
                    trial_id,
                    image_index,
                    bbox_norm,
                    note,
                    author,
                ) {
                    Ok(ann) => {
                        author_agent::notify_bridge_trial_event(
                            self.host.runs_root(),
                            Some(trial_id),
                            Some(&ann.step_id),
                        );
                        self.agent_host.emit_bridge_update(
                            0,
                            "",
                            Some(ann.step_id.clone()),
                            Some(trial_id.to_owned()),
                            Some(ann.step_id.clone()),
                        );
                        Ok(json!({"ok": true, "annotation": ann}))
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "feedback.invalid", "message": msg}})),
                }
            }
            Some("author_trial_promote") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let step_id = raw["step_id"].as_str().filter(|s| !s.is_empty());
                let reason = raw["reason"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let approved_by = raw["approved_by"].as_str().unwrap_or("author");
                match author_trial::promote_trial_to_locked(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    trial_id,
                    step_id,
                    reason,
                    approved_by,
                ) {
                    Ok(res) => {
                        let sid = res["promoted"]["step_id"].as_str();
                        author_agent::notify_bridge_trial_event(self.host.runs_root(), Some(trial_id), sid);
                        Ok(res)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "trial.promote_failed", "message": msg}})),
                }
            }

            // === C3e AI 原生设计台：可插拔代理驱动、会话账本与外弹特调 CLI ===
            Some("agent_drivers_list") => Ok(self.agent_host.list_drivers()),
            Some("agent_driver_save_custom") => {
                let manifest: AgentDriverManifest = serde_json::from_value(raw["driver"].clone())
                    .map_err(|_| api_error("input.invalid"))?;
                match self.agent_host.save_custom_driver(manifest) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "driver.invalid", "message": msg}})),
                }
            }
            Some("agent_driver_delete_custom") => {
                let driver_id = raw["driver_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.delete_custom_driver(driver_id) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "driver.invalid", "message": msg}})),
                }
            }
            Some("agent_session_list") => {
                let card_id = raw["card_id"].as_str().filter(|s| !s.is_empty());
                Ok(self.agent_host.list_sessions(card_id))
            }
            Some("agent_session_read") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let limit = raw["limit"].as_u64().unwrap_or(80).clamp(1, 200) as usize;
                match self.agent_host.read_session_messages(session_id, limit) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.not_found", "message": msg}})),
                }
            }
            Some("agent_session_start") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let branch_id = raw["branch_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                let handoff_from = raw["handoff_from_session_id"].as_str().filter(|s| !s.is_empty());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .start_session(ctx, driver_id, profile, branch_id, handoff_from)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.start_failed", "message": msg}})),
                }
            }
            Some("agent_session_resume") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self.agent_host.resume_session(session_id, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.resume_failed", "message": msg}})),
                }
            }
            Some("agent_session_fork") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let branch_id = raw["branch_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("exp-branch")
                    .to_owned();
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self.agent_host.fork_session(session_id, branch_id, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.fork_failed", "message": msg}})),
                }
            }
            Some("agent_session_switch_driver") => {
                let next_driver_id = raw["driver_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let from_session = raw["from_session_id"].as_str().filter(|s| !s.is_empty());
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .switch_driver(from_session, next_driver_id, profile, ctx)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.switch_failed", "message": msg}})),
                }
            }
            Some("agent_session_set_permission") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                match self.agent_host.update_session_permission(session_id, profile) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.not_found", "message": msg}})),
                }
            }
            Some("agent_session_stop") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                self.agent_host.stop_session(session_id).await;
                Ok(json!({"ok": true, "session_id": session_id}))
            }
            Some("agent_prompt_send") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let text = raw["text"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let picked_context = raw.get("picked_context").filter(|v| !v.is_null()).cloned();
                let annotation_ids: Vec<String> = raw["annotation_ids"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                let attachments: Vec<PromptAttachment> = raw
                    .get("attachments")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let builtin_llm: Option<BuiltinLlmOverride> = raw
                    .get("builtin_llm")
                    .filter(|v| v.is_object())
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let ctx = self.resolve_card_context(&raw, None).await?;
                let req = SendPromptRequest {
                    session_id,
                    text,
                    picked_context,
                    annotation_ids,
                    attachments,
                    builtin_llm,
                };
                match self.agent_host.send_prompt(req, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.prompt_failed", "message": msg}})),
                }
            }
            Some("agent_prompt_cancel") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let accepted = self.agent_host.cancel_prompt(session_id).await;
                Ok(json!({"ok": true, "accepted": accepted}))
            }
            Some("agent_permission_reply") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let request_id = raw["request_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let option_id = raw["option_id"].as_str();
                let resolved = self
                    .agent_host
                    .reply_permission(session_id, request_id, option_id)
                    .await;
                Ok(json!({"ok": true, "resolved": resolved}))
            }
            Some("agent_terminal_launch") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("antigravity");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let spawn_window = raw["spawn_window"].as_bool().unwrap_or(true);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .launch_terminal(session_id, driver_id, profile, ctx, spawn_window)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "terminal.launch_failed", "message": msg}})),
                }
            }
            Some("agent_commands_list") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                match self.agent_host.list_commands_and_meta(session_id, driver_id).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.commands_failed", "message": msg}})),
                }
            }
            Some("agent_slash_exec") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                let command = raw["command"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let spawn_window = raw["spawn_window"].as_bool().unwrap_or(true);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .exec_slash_command(session_id, driver_id, command, ctx, spawn_window)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.slash_failed", "message": msg}})),
                }
            }
            Some("agent_session_set_config") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let kind = raw["kind"].as_str().unwrap_or("model");
                let config_id = raw["config_id"].as_str().filter(|s| !s.is_empty());
                let value = raw["value"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self
                    .agent_host
                    .set_session_config(session_id, kind, config_id, value)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.config_failed", "message": msg}})),
                }
            }
            Some("agent_session_attach_native") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("antigravity");
                let native_id = raw["native_session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let title = raw["title"].as_str().filter(|s| !s.is_empty());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .attach_native_session(ctx, driver_id, native_id, profile, title)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.attach_failed", "message": msg}})),
                }
            }
            _ => self.host.request(raw).await,
        }
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.host.subscribe_events()
    }

    pub fn subscribe_agent_events(&self) -> broadcast::Receiver<AgentUiEvent> {
        self.agent_host.subscribe()
    }

    pub fn start_scheduler(&self) {
        self.host.start_scheduler();
    }

    pub async fn shutdown(&self) -> bool {
        self.agent_host.shutdown_all().await;
        self.host.shutdown().await
    }
}
