//! C3e 代理会话启动、续接、分叉、切驱动、终端拉起与清理。

use super::*;

impl AgentHost {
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

    pub(super) async fn stop_other_live_sessions_for_card(&self, card_id: &str, keep_session_id: Option<&str>) {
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

}
