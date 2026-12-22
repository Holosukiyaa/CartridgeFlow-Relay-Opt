//! R4 单实例管家、全局总管 AI、提案确认与模型引擎配置操作。

use super::*;

impl DesktopHost {
    pub(super) fn load_steward_engine(&self) -> StewardEngineConfig {
        self.inner
            .instances
            .read_steward_engine_raw()
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value::<StewardEngineConfig>(v).ok())
            .unwrap_or_default()
    }

    pub(super) fn build_instance_public_view(
        &self,
        instance_id: &str,
        trace: Option<&TraceCollector>,
    ) -> Result<(InstanceRecord, DesktopCard, instance_steward::StewardPublicView), ApiError> {
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?.clone();
        let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
        let open_inputs = card_public_input_specs(&card);
        let overrides = PolicyOverrides {
            max_auto_retries: inst.policy_overrides.max_auto_retries,
            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,
            memory_max_entries: inst.policy_overrides.memory_max_entries,
        };
        let eff_policy = instance_policy::resolve_policy(
            &self.inner.base_policy,
            &overrides,
            self.has_manager(),
            &open_keys,
            trace,
        )
        .map_err(|_| api_error("run.unavailable"))?;
        let memory = self
            .inner
            .instances
            .read_memory(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let logs = self
            .inner
            .instances
            .read_recent_logs(instance_id, 50)
            .map_err(|_| api_error("run.unavailable"))?;
        let latest_briefing = self
            .inner
            .instances
            .read_steward_state(instance_id)
            .ok()
            .and_then(|s| s.latest_briefing)
            .and_then(|v| serde_json::from_value::<OnDutyBriefing>(v).ok());
        let view = instance_steward::build_public_view_with_contract(
            &inst,
            &eff_policy,
            &open_keys,
            &open_inputs,
            &memory,
            &logs,
            None,
            self.inner.base_policy.min_interval_secs,
            self.inner.base_policy.max_interval_secs,
            latest_briefing,
        );
        Ok((inst, card, view))
    }

    pub(super) async fn execute_approved_instance_action(
        &self,
        instance_id: &str,
        action: StewardAction,
        trace: Option<TraceCollector>,
    ) -> Result<Option<Value>, ApiError> {
        match action {
            StewardAction::PauseInstance => Ok(Some(self.instance_toggle(instance_id, "pause")?)),
            StewardAction::ResumeInstance => Ok(Some(self.instance_toggle(instance_id, "resume")?)),
            StewardAction::StagePublicHotUpdate { updates } => Ok(Some(
                self.instance_update_inputs(instance_id, updates, trace.as_ref())
                    .await?,
            )),
            StewardAction::UpdateTriggerSchedule {
                trigger_kind,
                interval_secs,
                run_for_secs,
                max_rounds,
            } => Ok(Some(self.instance_update_trigger(
                instance_id,
                &trigger_kind,
                interval_secs,
                None,
                None,
                run_for_secs,
                max_rounds,
                None,
                None,
            )?)),
            StewardAction::WakeRound => Ok(Some(
                self.run_instance_round(
                    instance_id,
                    "steward_wake",
                    None,
                    now_epoch_secs(),
                    trace,
                )
                .await?,
            )),
            StewardAction::ResolveMissedCatchUp => Ok(Some(
                self.instance_resolve_missed(instance_id, "catch_up_once", trace)
                    .await?,
            )),
            StewardAction::ResolveMissedSkip => Ok(Some(
                self.instance_resolve_missed(instance_id, "skip_to_next", trace)
                    .await?,
            )),
            StewardAction::InspectPublicStatus
            | StewardAction::LimitedFallback { .. }
            | StewardAction::SearchWebMaterial { .. }
            | StewardAction::InspectFleetStatus { .. }
            | StewardAction::CreateInstance { .. }
            | StewardAction::RouteToInstance { .. }
            | StewardAction::RefuseForbidden { .. } => Ok(None),
        }
    }

    pub(super) async fn steward_ask(
        &self,
        instance_id: &str,
        message: &str,
        confirm_policy_override: Option<&str>,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        let trimmed = message.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 2000 {
            return Err(api_error("input.invalid"));
        }
        let (inst, _card, public_view) = self.build_instance_public_view(instance_id, trace.as_ref())?;
        let st_before = self
            .inner
            .instances
            .read_steward_state(instance_id)
            .unwrap_or_default();
        let engine = self.load_steward_engine();
        let sandbox_dir = self.inner.instances.steward_sandbox_dir();
        let (mut reply, approved_action) = instance_steward::handle_natural_language_with_engine(
            &public_view,
            trimmed,
            &st_before.messages,
            &engine,
            &sandbox_dir,
            trace.as_ref(),
        )
        .await
        .map_err(|_| api_error("run.unavailable"))?;

        let confirm_policy = confirm_policy_override
            .filter(|s| matches!(*s, "confirm_high_risk" | "confirm_all" | "auto_approved"))
            .unwrap_or(engine.confirm_policy.as_str());
        let now = now_epoch_secs();

        let mut created_proposal: Option<PendingStewardProposal> = None;
        if let Some(action) = approved_action {
            if instance_steward::should_require_confirmation(&action, confirm_policy) {
                let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
                let proposal = instance_steward::build_proposal_card(
                    format!("prop-{now}-{seq}"),
                    now,
                    "instance",
                    Some(inst.id.clone()),
                    Some(inst.name.clone()),
                    &action,
                    Some(&inst.active_inputs),
                    Some(&public_view.trigger_summary),
                );
                reply.executed_action = "pending_confirmation".into();
                reply.pending_proposal = Some(proposal.clone());
                if !reply.answer.contains("确认") {
                    reply.answer = format!("{}（请点击下方操作卡片确认执行）", reply.answer);
                }
                created_proposal = Some(proposal);
            } else {
                let _ = self
                    .execute_approved_instance_action(instance_id, action, trace.clone())
                    .await?;
            }
        }

        let seq_msg = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
        let reply_json = serde_json::to_value(&reply).unwrap_or(Value::Null);
        let proposal_val = created_proposal
            .as_ref()
            .and_then(|p| serde_json::to_value(p).ok());
        let updated_state = self
            .inner
            .instances
            .update_steward_state(instance_id, |st| {
                st.messages.push(json!({
                    "id": format!("u-{now}-{seq_msg}"),
                    "role": "user",
                    "timestamp_epoch": now,
                    "text": trimmed,
                }));
                st.messages.push(json!({
                    "id": format!("a-{now}-{seq_msg}"),
                    "role": "assistant",
                    "timestamp_epoch": now,
                    "text": reply.answer,
                    "sdk": reply.sdk,
                    "license": reply.license,
                    "turns_used": reply.turns_used,
                    "executed_action": reply.executed_action,
                    "boundary_denied": reply.boundary_denied,
                    "denied_code": reply.denied_code,
                    "diagnosis": reply.diagnosis,
                    "sandbox_note": reply.sandbox_note,
                    "proposal_id": created_proposal.as_ref().map(|p| p.proposal_id.clone()),
                }));
                if let Some(pv) = proposal_val {
                    st.pending_proposals.push(pv);
                }
            })
            .unwrap_or_default();

        let log_kind = if reply.boundary_denied {
            "steward_denied"
        } else if created_proposal.is_some() {
            "steward_proposed"
        } else {
            "steward_reply"
        };
        let _ = self.inner.instances.append_log(
            instance_id,
            log_kind,
            &format!("管家处理指令「{}」→ {}", trimmed, reply.executed_action),
        );
        let latest = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        self.emit_instance_updated(&latest.card_id, &latest.id, log_kind);
        Ok(json!({
            "reply": reply_json,
            "instance": self.serialize_instance_view(&latest),
            "steward_state": updated_state,
        }))
    }

    pub(super) fn steward_history(&self, instance_id: &str) -> Result<Value, ApiError> {
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let state = self
            .inner
            .instances
            .read_steward_state(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        Ok(json!({
            "instance_id": inst.id,
            "steward_state": state,
        }))
    }

    pub(super) fn steward_ack_briefing(&self, instance_id: &str) -> Result<Value, ApiError> {
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let st = self
            .inner
            .instances
            .update_steward_state(instance_id, |s| {
                if let Some(ref mut b) = s.latest_briefing
                    && let Some(obj) = b.as_object_mut()
                {
                    obj.insert("acknowledged".into(), Value::Bool(true));
                }
            })
            .map_err(|_| api_error("run.unavailable"))?;
        self.emit_instance_updated(&inst.card_id, &inst.id, "briefing_ack");
        Ok(json!({
            "ok": true,
            "instance": self.serialize_instance_view(&inst),
            "steward_state": st,
        }))
    }

    pub(super) fn build_fleet_public_view(&self) -> Result<(FleetPublicView, Vec<(String, instance_steward::StewardPublicView)>), ApiError> {
        let all = self
            .inner
            .instances
            .load_all()
            .map_err(|_| api_error("run.unavailable"))?;
        let mut digests = Vec::new();
        let mut target_views = Vec::new();
        let cards = self.cards_snapshot();
        for inst in all {
            if !cards.iter().any(|c| c.id == inst.card_id) {
                continue;
            }
            let st = self.inner.instances.read_steward_state(&inst.id).ok();
            let briefing = st
                .as_ref()
                .and_then(|s| s.latest_briefing.as_ref())
                .and_then(|v| serde_json::from_value::<OnDutyBriefing>(v.clone()).ok());
            let active_briefing = briefing.as_ref().filter(|b| !b.acknowledged);
            let trigger_kind = match inst.trigger.kind {
                TriggerKind::Manual => "manual".to_owned(),
                TriggerKind::Interval => "interval".to_owned(),
                TriggerKind::DailyAt => "daily_at".to_owned(),
            };
            let trigger_summary = match inst.trigger.kind {
                TriggerKind::Manual => "手动 / 外部接口唤醒".to_owned(),
                TriggerKind::Interval => format!("每 {} 秒自动触发", inst.trigger.interval_secs.unwrap_or(60)),
                TriggerKind::DailyAt => format!("每天 {} 自动触发", inst.trigger.daily_time.as_deref().unwrap_or("08:00")),
            };
            digests.push(FleetInstanceDigest {
                id: inst.id.clone(),
                name: inst.name.clone(),
                card_id: inst.card_id.clone(),
                status: format!("{:?}", inst.status).to_lowercase(),
                trigger_kind,
                interval_secs: inst.trigger.interval_secs,
                trigger_summary,
                total_rounds: inst.total_rounds,
                last_round_status: inst.last_round_status.clone(),
                has_pending_hot_update: inst.pending_inputs.is_some(),
                missed_pending_count: inst.missed_pending_count,
                has_active_briefing: active_briefing.is_some(),
                briefing_severity: active_briefing.map(|b| b.severity.clone()),
                briefing_summary: active_briefing.map(|b| b.summary.clone()),
                notice: inst.notice.clone(),
            });
            if let Ok((_, _, view)) = self.build_instance_public_view(&inst.id, None) {
                target_views.push((inst.id.clone(), view));
            }
        }
        let available_cards: Vec<FleetCardCatalogItem> = cards
            .iter()
            .map(|c| FleetCardCatalogItem {
                id: c.id.clone(),
                title: c.title.clone(),
                inputs: card_public_input_specs(c),
            })
            .collect();
        Ok((
            FleetPublicView {
                instances: digests,
                available_cards,
                execution_authorized: self.has_manager(),
                min_interval_secs: self.inner.base_policy.min_interval_secs,
                max_interval_secs: self.inner.base_policy.max_interval_secs,
            },
            target_views,
        ))
    }

    pub(super) fn fleet_overview(&self, _trace: Option<&TraceCollector>) -> Result<Value, ApiError> {
        let (fleet, _) = self.build_fleet_public_view()?;
        let fleet_state = self
            .inner
            .instances
            .read_fleet_steward_state()
            .unwrap_or_default();
        let usage_rollup = self.inner.instances.compute_usage_rollup(now_epoch_secs());
        let cards_snap = self.cards_snapshot();
        let releases_val = actual::list_card_releases(&self.inner.cards_root, &cards_snap, None);
        let active_briefings_count = fleet
            .instances
            .iter()
            .filter(|i| i.has_active_briefing)
            .count();
        let attention_count = fleet
            .instances
            .iter()
            .filter(|i| i.status == "needs_attention" || i.has_active_briefing || i.missed_pending_count > 0)
            .count();
        let pending_fleet_proposals = fleet_state
            .pending_proposals
            .iter()
            .filter(|p| p.get("status").and_then(Value::as_str) == Some("pending"))
            .count();
        Ok(json!({
            "fleet": fleet,
            "fleet_state": fleet_state,
            "usage": usage_rollup,
            "releases": releases_val["releases"],
            "summary": {
                "total": fleet.instances.len(),
                "active": fleet.instances.iter().filter(|i| i.status == "active").count(),
                "paused": fleet.instances.iter().filter(|i| i.status == "paused").count(),
                "attention": attention_count,
                "active_briefings": active_briefings_count,
                "pending_proposals": pending_fleet_proposals,
            }
        }))
    }

    pub(super) async fn fleet_ask(
        &self,
        message: &str,
        confirm_policy_override: Option<&str>,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        let trimmed = message.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 2000 {
            return Err(api_error("input.invalid"));
        }
        let (fleet, target_views) = self.build_fleet_public_view()?;
        let st_before = self
            .inner
            .instances
            .read_fleet_steward_state()
            .unwrap_or_default();
        let engine = self.load_steward_engine();
        let sandbox_dir = self.inner.instances.steward_sandbox_dir();
        let (mut reply, approved_action) = instance_steward::handle_fleet_natural_language(
            &fleet,
            &target_views,
            trimmed,
            &st_before.messages,
            &engine,
            &sandbox_dir,
            trace.as_ref(),
        )
        .await
        .map_err(|_| api_error("run.unavailable"))?;

        let confirm_policy = confirm_policy_override
            .filter(|s| matches!(*s, "confirm_high_risk" | "confirm_all" | "auto_approved"))
            .unwrap_or(engine.confirm_policy.as_str());
        let now = now_epoch_secs();
        let mut created_proposal: Option<PendingStewardProposal> = None;
        let mut created_instance: Option<Value> = None;

        if let Some(action) = approved_action {
            if instance_steward::should_require_confirmation(&action, confirm_policy) {
                let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
                let (target_id, target_name, active_inp, cur_trig) = match &action {
                    StewardAction::RouteToInstance { instance_id, .. } => {
                        let tv = target_views.iter().find(|(id, _)| id == instance_id).map(|(_, v)| v);
                        (
                            Some(instance_id.clone()),
                            tv.map(|v| v.instance_name.clone()),
                            tv.map(|v| v.active_public_inputs.clone()),
                            tv.map(|v| v.trigger_summary.clone()),
                        )
                    }
                    _ => (None, None, None, None),
                };
                let proposal = instance_steward::build_proposal_card(
                    format!("fprop-{now}-{seq}"),
                    now,
                    "fleet",
                    target_id,
                    target_name,
                    &action,
                    active_inp.as_ref(),
                    cur_trig.as_deref(),
                );
                reply.executed_action = "pending_confirmation".into();
                reply.pending_proposal = Some(proposal.clone());
                if !reply.answer.contains("确认") {
                    reply.answer = format!("{}（请在下方操作卡片中确认执行）", reply.answer);
                }
                created_proposal = Some(proposal);
            } else {
                match action {
                    StewardAction::CreateInstance {
                        card_id,
                        name,
                        trigger_kind,
                        interval_secs,
                        inputs,
                        missed_ask_threshold,
                    } => {
                        let res = self
                            .instance_create(
                                &card_id,
                                &name,
                                &trigger_kind,
                                interval_secs,
                                None,
                                None,
                                inputs,
                                missed_ask_threshold,
                                None,
                                None,
                                None,
                                None,
                                trace.as_ref(),
                            )
                            .await?;
                        created_instance = Some(res["instance"].clone());
                    }
                    StewardAction::RouteToInstance { instance_id, inner } => {
                        let _ = self
                            .execute_approved_instance_action(&instance_id, *inner, trace.clone())
                            .await?;
                    }
                    _ => {}
                }
            }
        }

        let seq_msg = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
        let reply_json = serde_json::to_value(&reply).unwrap_or(Value::Null);
        let proposal_val = created_proposal
            .as_ref()
            .and_then(|p| serde_json::to_value(p).ok());
        let updated_fleet_state = self
            .inner
            .instances
            .update_fleet_steward_state(|st| {
                st.messages.push(json!({
                    "id": format!("fu-{now}-{seq_msg}"),
                    "role": "user",
                    "timestamp_epoch": now,
                    "text": trimmed,
                }));
                st.messages.push(json!({
                    "id": format!("fa-{now}-{seq_msg}"),
                    "role": "assistant",
                    "timestamp_epoch": now,
                    "text": reply.answer,
                    "sdk": reply.sdk,
                    "license": reply.license,
                    "turns_used": reply.turns_used,
                    "executed_action": reply.executed_action,
                    "boundary_denied": reply.boundary_denied,
                    "denied_code": reply.denied_code,
                    "diagnosis": reply.diagnosis,
                    "sandbox_note": reply.sandbox_note,
                    "proposal_id": created_proposal.as_ref().map(|p| p.proposal_id.clone()),
                }));
                if let Some(pv) = proposal_val {
                    st.pending_proposals.push(pv);
                }
            })
            .unwrap_or_default();

        let (fresh_fleet, _) = self.build_fleet_public_view()?;
        Ok(json!({
            "reply": reply_json,
            "fleet": fresh_fleet,
            "fleet_state": updated_fleet_state,
            "created_instance": created_instance,
        }))
    }

    pub(super) async fn steward_confirm_proposal(
        &self,
        scope: &str,
        instance_id: Option<&str>,
        proposal_id: &str,
        decision: &str,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        if !matches!(scope, "instance" | "fleet") || !matches!(decision, "confirm" | "reject") {
            return Err(api_error("input.invalid"));
        }
        let now = now_epoch_secs();

        // 1. 取出并校验提案仍处于 pending
        let proposal: PendingStewardProposal = if scope == "instance" {
            let inst_id = instance_id.ok_or_else(|| api_error("input.invalid"))?;
            let st = self
                .inner
                .instances
                .read_steward_state(inst_id)
                .map_err(|_| api_error("run.unavailable"))?;
            st.pending_proposals
                .iter()
                .filter_map(|v| serde_json::from_value::<PendingStewardProposal>(v.clone()).ok())
                .find(|p| p.proposal_id == proposal_id && p.status == "pending")
                .ok_or_else(|| api_error("input.invalid"))?
        } else {
            let st = self
                .inner
                .instances
                .read_fleet_steward_state()
                .map_err(|_| api_error("run.unavailable"))?;
            st.pending_proposals
                .iter()
                .filter_map(|v| serde_json::from_value::<PendingStewardProposal>(v.clone()).ok())
                .find(|p| p.proposal_id == proposal_id && p.status == "pending")
                .ok_or_else(|| api_error("input.invalid"))?
        };

        let mark_status = |proposals: &mut Vec<Value>, new_status: &str| {
            for item in proposals.iter_mut() {
                if item.get("proposal_id").and_then(Value::as_str) == Some(proposal_id)
                    && let Some(obj) = item.as_object_mut()
                {
                    obj.insert("status".into(), Value::String(new_status.to_owned()));
                }
            }
        };

        if decision == "reject" {
            let note = format!("已取消操作提案：{}", proposal.title);
            if scope == "instance" {
                let inst_id = instance_id.unwrap();
                let st = self
                    .inner
                    .instances
                    .update_steward_state(inst_id, |s| {
                        mark_status(&mut s.pending_proposals, "rejected");
                        s.messages.push(json!({
                            "id": format!("rej-{now}"),
                            "role": "assistant",
                            "timestamp_epoch": now,
                            "text": note,
                            "executed_action": "proposal_rejected",
                        }));
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                return Ok(json!({ "ok": true, "status": "rejected", "steward_state": st }));
            } else {
                let st = self
                    .inner
                    .instances
                    .update_fleet_steward_state(|s| {
                        mark_status(&mut s.pending_proposals, "rejected");
                        s.messages.push(json!({
                            "id": format!("frej-{now}"),
                            "role": "assistant",
                            "timestamp_epoch": now,
                            "text": note,
                            "executed_action": "proposal_rejected",
                        }));
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                return Ok(json!({ "ok": true, "status": "rejected", "fleet_state": st }));
            }
        }

        // 2. 确认执行瞬间：必须基于最新实例/全局公开状态重新跑一遍宿主硬权限闸门！
        if scope == "instance" {
            let inst_id = instance_id.unwrap();
            let (_, _, fresh_view) = self.build_instance_public_view(inst_id, trace.as_ref())?;
            if let Err((code, reason)) =
                instance_steward::validate_steward_action(&fresh_view, &proposal.action)
            {
                let deny_text = format!("二次核验已拦截（{code}）：{reason}");
                let st = self
                    .inner
                    .instances
                    .update_steward_state(inst_id, |s| {
                        mark_status(&mut s.pending_proposals, "rejected");
                        s.messages.push(json!({
                            "id": format!("deny-{now}"),
                            "role": "assistant",
                            "timestamp_epoch": now,
                            "text": deny_text,
                            "executed_action": "refused",
                            "boundary_denied": true,
                            "denied_code": code,
                        }));
                    })
                    .unwrap_or_default();
                let _ = self.inner.instances.append_log(inst_id, "steward_denied", &deny_text);
                return Ok(json!({
                    "ok": false,
                    "boundary_denied": true,
                    "denied_code": code,
                    "reason": reason,
                    "steward_state": st,
                }));
            }
            let exec_result = self
                .execute_approved_instance_action(inst_id, proposal.action.clone(), trace)
                .await?;
            let ok_text = format!("已按您的确认执行：{}", proposal.title);
            let st = self
                .inner
                .instances
                .update_steward_state(inst_id, |s| {
                    mark_status(&mut s.pending_proposals, "confirmed");
                    s.messages.push(json!({
                        "id": format!("ok-{now}"),
                        "role": "assistant",
                        "timestamp_epoch": now,
                        "text": ok_text,
                        "executed_action": "proposal_confirmed",
                    }));
                })
                .unwrap_or_default();
            let latest = self
                .inner
                .instances
                .load(inst_id)
                .map_err(|_| api_error("run.unavailable"))?;
            return Ok(json!({
                "ok": true,
                "status": "confirmed",
                "instance": self.serialize_instance_view(&latest),
                "steward_state": st,
                "result": exec_result,
            }));
        }

        // Fleet scope confirmation
        let (fresh_fleet, fresh_targets) = self.build_fleet_public_view()?;
        let target_view = match &proposal.action {
            StewardAction::RouteToInstance { instance_id, .. } => fresh_targets
                .iter()
                .find(|(id, _)| id == instance_id)
                .map(|(_, v)| v),
            _ => None,
        };
        if let Err((code, reason)) =
            instance_steward::validate_fleet_action(&fresh_fleet, &proposal.action, target_view)
        {
            let deny_text = format!("总控二次核验已拦截（{code}）：{reason}");
            let st = self
                .inner
                .instances
                .update_fleet_steward_state(|s| {
                    mark_status(&mut s.pending_proposals, "rejected");
                    s.messages.push(json!({
                        "id": format!("fdeny-{now}"),
                        "role": "assistant",
                        "timestamp_epoch": now,
                        "text": deny_text,
                        "executed_action": "refused",
                        "boundary_denied": true,
                        "denied_code": code,
                    }));
                })
                .unwrap_or_default();
            return Ok(json!({
                "ok": false,
                "boundary_denied": true,
                "denied_code": code,
                "reason": reason,
                "fleet_state": st,
            }));
        }

        let exec_result = match proposal.action.clone() {
            StewardAction::CreateInstance {
                card_id,
                name,
                trigger_kind,
                interval_secs,
                inputs,
                missed_ask_threshold,
            } => Some(
                self.instance_create(
                    &card_id,
                    &name,
                    &trigger_kind,
                    interval_secs,
                    None,
                    None,
                    inputs,
                    missed_ask_threshold,
                    None,
                    None,
                    None,
                    None,
                    trace.as_ref(),
                )
                .await?,
            ),
            StewardAction::RouteToInstance { instance_id, inner } => {
                self.execute_approved_instance_action(&instance_id, *inner, trace)
                    .await?
            }
            _ => None,
        };
        let ok_text = format!("已按您的确认执行：{}", proposal.title);
        let st = self
            .inner
            .instances
            .update_fleet_steward_state(|s| {
                mark_status(&mut s.pending_proposals, "confirmed");
                s.messages.push(json!({
                    "id": format!("fok-{now}"),
                    "role": "assistant",
                    "timestamp_epoch": now,
                    "text": ok_text,
                    "executed_action": "proposal_confirmed",
                }));
            })
            .unwrap_or_default();
        let (after_fleet, _) = self.build_fleet_public_view()?;
        Ok(json!({
            "ok": true,
            "status": "confirmed",
            "fleet": after_fleet,
            "fleet_state": st,
            "result": exec_result,
        }))
    }

    pub(super) fn steward_engine_get(&self) -> Result<Value, ApiError> {
        let engine = self.load_steward_engine();
        Ok(json!({
            "config": instance_steward::engine_public_view(&engine),
            "provider_presets": instance_steward::provider_presets_json(),
            "agent_drivers": instance_steward::probe_agent_drivers(),
        }))
    }

    pub(super) fn steward_engine_save(&self, patch: &Value) -> Result<Value, ApiError> {
        let mut engine = self.load_steward_engine();
        engine.merge_patch(patch);
        let val = serde_json::to_value(&engine).map_err(|_| api_error("input.invalid"))?;
        self.inner
            .instances
            .save_steward_engine_raw(&val)
            .map_err(|_| api_error("run.unavailable"))?;
        Ok(json!({
            "ok": true,
            "config": instance_steward::engine_public_view(&engine),
        }))
    }

    pub(super) async fn steward_engine_test(&self) -> Result<Value, ApiError> {
        let engine = self.load_steward_engine();
        let sandbox = self.inner.instances.steward_sandbox_dir();
        Ok(instance_steward::test_steward_engine(&engine, &sandbox).await)
    }

}
