//! C3e 代理会话分叉与流程分支上下文切换。

use super::*;

impl AgentHost {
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
}
