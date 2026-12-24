//! C3 AI 原生代理驱动、会话账本与快照路由。

use super::*;

impl AuthorDesk {
    pub(super) fn is_agent_op(op: &str) -> bool {
        matches!(op, "agent_drivers_list" | "agent_driver_save_custom" | "agent_driver_delete_custom" | "agent_session_list" | "agent_session_read" | "agent_session_start" | "agent_session_resume" | "agent_session_fork" | "agent_session_restore_branch" | "agent_session_switch_driver" | "agent_session_set_permission" | "agent_session_stop" | "agent_session_delete" | "agent_prompt_send" | "agent_checkpoint_list" | "agent_checkpoint_save" | "agent_checkpoint_restore" | "agent_prompt_cancel" | "agent_permission_reply" | "agent_terminal_launch" | "agent_commands_list" | "agent_slash_exec" | "agent_session_set_config" | "agent_session_attach_native")
    }

    pub(super) async fn handle_agent_op(&self, raw: &Value) -> Result<Value, ApiError> {
        match raw["op"].as_str() {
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
                let silent = raw["silent"].as_bool().unwrap_or(false);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self.agent_host.resume_session_with_mode(session_id, ctx, silent).await {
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
            Some("agent_session_restore_branch") => {
                let branch_id = raw["branch_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("main");
                let target_session_id = raw["target_session_id"].as_str().filter(|s| !s.trim().is_empty());
                let source_session_id = raw["source_session_id"].as_str().filter(|s| !s.trim().is_empty());
                let cutoff_message_id = raw["cutoff_message_id"].as_str().filter(|s| !s.trim().is_empty());
                let branch_summary = raw["branch_summary"].as_str().filter(|s| !s.trim().is_empty());
                let force_isolate = raw["force_isolate"].as_bool().unwrap_or(false);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .restore_branch_context(
                        branch_id,
                        target_session_id,
                        source_session_id,
                        cutoff_message_id,
                        branch_summary,
                        force_isolate,
                        ctx,
                    )
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.branch_restore_failed", "message": msg}})),
                }
            }
            Some("agent_session_switch_driver") => {
                let next_driver_id = raw["target_driver_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| raw["driver_id"].as_str().filter(|s| !s.trim().is_empty()))
                    .ok_or_else(|| api_error("input.invalid"))?;
                let from_session = raw["from_session_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| raw["session_id"].as_str().filter(|s| !s.trim().is_empty()));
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
            Some("agent_session_delete") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.delete_session(session_id).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.delete_failed", "message": msg}})),
                }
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
                let draft_snapshot = raw.get("draft_snapshot").filter(|v| v.is_object()).cloned();
                let preset_snapshot = raw.get("preset_snapshot").filter(|v| v.is_object()).cloned();
                let latest_trial_id = raw["latest_trial_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let ctx = self.resolve_card_context(&raw, None).await?;
                let req = SendPromptRequest {
                    session_id,
                    text,
                    picked_context,
                    annotation_ids,
                    attachments,
                    builtin_llm,
                    draft_snapshot,
                    preset_snapshot,
                    latest_trial_id,
                };
                match self.agent_host.send_prompt(req, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.prompt_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_list") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.list_checkpoints(card_id) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.list_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_save") => {
                let session_id = raw["session_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let kind = raw["kind"].as_str().unwrap_or("edit").to_owned();
                let title = raw["title"].as_str().unwrap_or("流程状态快照").to_owned();
                let detail = raw["detail"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let draft_snapshot = raw.get("draft_snapshot").filter(|v| v.is_object()).cloned();
                let preset_snapshot = raw.get("preset_snapshot").filter(|v| v.is_object()).cloned();
                let latest_trial_id = raw["latest_trial_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let ctx = self.resolve_card_context(&raw, None).await?;
                let req = SaveCheckpointRequest {
                    session_id,
                    kind,
                    title,
                    detail,
                    draft_snapshot,
                    preset_snapshot,
                    latest_trial_id,
                };
                match self.agent_host.save_checkpoint(req, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.save_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_restore") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let checkpoint_id = raw["checkpoint_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let ctx = self.resolve_card_context(&raw, Some(card_id)).await?;
                match self
                    .agent_host
                    .restore_checkpoint(card_id, checkpoint_id, ctx)
                    .await
                {
                    Ok(v) => {
                        let card_path = self.resolve_card_dir(card_id).join("card.json");
                        if let Ok(live) = author_studio::inspect_live_card_file(&card_path) {
                            if let Some(dg) = live["digest"].as_str() {
                                let _ = actual::sync_card_digest_in_config(&self.config_path, card_id, dg);
                            }
                            let mut map = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(existing) = map.get_mut(card_id) {
                                existing["card"] = live["card"].clone();
                                existing["validation"] = live["validation"].clone();
                                existing["digest"] = live["digest"].clone();
                                existing["path"] = live["path"].clone();
                            } else {
                                map.insert(card_id.to_owned(), live);
                            }
                        } else if let Some(restored_card) = v.get("card").filter(|c| c.is_object()) {
                            let mut map = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(entry) = map.get_mut(card_id) {
                                entry["card"] = restored_card.clone();
                            }
                        }
                        Ok(v)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.restore_failed", "message": msg}})),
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
            _ => Err(api_error("operation.denied")),
        }
    }
}
