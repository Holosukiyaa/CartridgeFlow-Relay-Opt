//! C3e 完整时间点检查点保存、列举与还原。

use super::*;

impl AgentHost {
    pub(super) fn load_checkpoints_for_card_vec(&self, card_id: &str) -> Vec<CheckpointRecord> {
        let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        actual::load_checkpoints_index(&self.inner.runs_root, card_id, &is_safe_host_id).checkpoints
    }

    pub(super) async fn ensure_baseline_checkpoint_if_missing(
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
    pub(super) fn seed_legacy_checkpoints_for_conversation(&self, card_id: &str, conv_id: &str) -> bool {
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
            actual::prune_old_checkpoints(
                &self.inner.runs_root,
                card_id,
                &mut cp_idx,
                actual::MAX_CHECKPOINTS_PER_CARD,
                &is_safe_host_id,
            );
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
    pub(super) async fn capture_checkpoint_internal(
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
        actual::prune_old_checkpoints(
            &self.inner.runs_root,
            &record.card_id,
            &mut idx,
            actual::MAX_CHECKPOINTS_PER_CARD,
            &is_safe_host_id,
        );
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
