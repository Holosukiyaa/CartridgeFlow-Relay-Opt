//! C3e 代理消息发送、取消与权限回复。

use super::*;

impl AgentHost {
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

}
