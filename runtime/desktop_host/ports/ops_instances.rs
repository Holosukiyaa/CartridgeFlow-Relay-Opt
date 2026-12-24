//! R4 长期实例生命周期、调度循环、状态投影与看门狗配置操作。

use super::*;

impl DesktopHost {
    pub fn start_scheduler(&self) {
        let mut slot = self.inner.scheduler_task.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_some() {
            return;
        }
        let host = self.clone();
        let mut stop_rx = self.inner.scheduler_stop.subscribe();
        let task = tokio::spawn(async move {
            // 先立即处理重开时排入的单次漏跑自动补做队列
            let _ = host.tick_scheduler_once(now_epoch_secs(), None).await;
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    biased;
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() { break; }
                    }
                    _ = interval.tick() => {
                        if host.inner.closed.load(Ordering::Acquire) { break; }
                        let _ = host.tick_scheduler_once(now_epoch_secs(), None).await;
                    }
                }
            }
        });
        *slot = Some(task);
    }

    /// 执行一次确定性的调度检查（处理单次漏跑补做队列 + 检查到点的活跃定时实例）。
    pub async fn tick_scheduler_once(
        &self,
        now_epoch: u64,
        trace: Option<TraceCollector>,
    ) -> usize {
        if self.inner.closed.load(Ordering::Acquire) {
            return 0;
        }
        // 空闲边界优先检查并无感激活待生效的版本槽热更新（仅针对无在途轮次的卡带）
        if !actual::list_pending_release_card_ids(&self.inner.cards_root).is_empty() {
            let _ = self.promote_pending_and_reload_if_needed(None, None, now_epoch);
        }
        if !self.has_manager() {
            return 0;
        }
        let mut executed = 0usize;
        // 1. 先处理单次漏跑自动补做队列
        loop {
            let next_item = { self.inner.catchup_queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() };
            let Some((inst_id, reminder)) = next_item else {
                break;
            };
            if self
                .inner
                .instances
                .load(&inst_id)
                .map(|i| {
                    if reminder.starts_with("[pipeline]") {
                        false
                    } else {
                        i.status != InstanceStatus::Active
                    }
                })
                .unwrap_or(true)
            {
                continue;
            }
            let (reason, clean_note) = if let Some(stripped) = reminder.strip_prefix("[pipeline]") {
                ("pipeline_handoff", stripped.to_owned())
            } else {
                ("auto_catchup", reminder)
            };
            if self
                .run_instance_round(&inst_id, reason, Some(clean_note), now_epoch, trace.clone())
                .await
                .is_ok()
            {
                executed += 1;
            }
        }

        // 2. 检查所有到点的活跃定时实例（先处理次日预算自动恢复与限时自动停机截止时间）
        if let Ok(all) = self.inner.instances.load_all() {
            let mut budget_rollup: Option<crate::instance_store::UsageRollup> = None;
            for inst in all {
                if inst.status == InstanceStatus::Paused && inst.watchdog.paused_by_budget {
                    let rollup = budget_rollup
                        .get_or_insert_with(|| self.inner.instances.compute_usage_rollup(now_epoch));
                    let fleet_blocked = rollup.fleet_budget.pause_all_on_limit
                        && rollup.fleet_alert_level == "critical";
                    let inst_blocked = inst.watchdog.budget_pause_on_limit
                        && rollup
                            .by_instance
                            .iter()
                            .find(|u| u.instance_id == inst.id)
                            .is_some_and(|u| u.alert_level == "critical");
                    if !fleet_blocked && !inst_blocked {
                        let mut auto_resumed = false;
                        if let Ok(resumed) = self.inner.instances.update(&inst.id, |latest| {
                            if latest.status == InstanceStatus::Paused && latest.watchdog.paused_by_budget {
                                latest.status = InstanceStatus::Active;
                                latest.watchdog.paused_by_budget = false;
                                if latest.trigger.kind == TriggerKind::Interval {
                                    let secs = latest.trigger.interval_secs.unwrap_or(60);
                                    latest.trigger.next_due_epoch =
                                        Some(instance_scheduler::compute_next_due_after(now_epoch, secs));
                                } else if latest.trigger.kind == TriggerKind::DailyAt {
                                    let hhmm = latest.trigger.daily_time.as_deref().unwrap_or("08:00");
                                    let tz = latest.trigger.tz_offset_mins.unwrap_or(480);
                                    latest.trigger.next_due_epoch =
                                        instance_scheduler::compute_next_daily_due(now_epoch, hhmm, tz);
                                }
                                latest.notice = Some("单日资源预算已重置，已自动恢复定时守护。".into());
                                latest.updated_at_epoch = now_epoch;
                                auto_resumed = true;
                            }
                        }) && auto_resumed
                        {
                            let _ = self.inner.instances.append_log(
                                &resumed.id,
                                "budget_auto_resumed",
                                "单日资源预算已低于红线（次日额度重置或预算上调），自动恢复实例守护",
                            );
                            self.emit_instance_updated(&resumed.card_id, &resumed.id, "resumed");
                        }
                    }
                    continue;
                }
                if inst.status == InstanceStatus::Active
                    && let Some(stop_at) = inst.watchdog.auto_pause_at_epoch
                    && now_epoch >= stop_at
                {
                    let ds_target = inst.watchdog.on_complete_wake_instance_id.clone();
                    let inst_name = inst.name.clone();
                    if let Ok(paused) = self.inner.instances.update(&inst.id, |latest| {
                        latest.status = InstanceStatus::Paused;
                        latest.watchdog.auto_pause_at_epoch = None;
                        latest.notice = Some("已完成预定限时运行目标，自动暂停归档。".into());
                        latest.updated_at_epoch = now_epoch;
                    }) {
                        let _ = self.inner.instances.append_log(
                            &paused.id,
                            "quota_completed",
                            "已跑满预定限时时长，自动暂停归档",
                        );
                        self.emit_instance_updated(&paused.card_id, &paused.id, "paused");
                        if let Some(ds_id) = ds_target.filter(|s| !s.is_empty() && s != &paused.id) {
                            let _ = self.inner.instances.append_log(
                                &paused.id,
                                "pipeline_handoff",
                                &format!("限时任务收官，自动联动唤醒下游房间 {ds_id}"),
                            );
                            self.inner
                                .catchup_queue
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push_back((
                                    ds_id,
                                    format!("[pipeline]由上游「{inst_name}」完成限时任务后自动联动唤醒生产"),
                                ));
                        }
                    }
                    continue;
                }
                let is_sched = matches!(inst.trigger.kind, TriggerKind::Interval | TriggerKind::DailyAt);
                let due = instance_scheduler::is_interval_due(
                    inst.status == InstanceStatus::Active,
                    is_sched,
                    inst.trigger.next_due_epoch,
                    now_epoch,
                );
                if due {
                    let reason = if inst.trigger.kind == TriggerKind::DailyAt {
                        "daily_trigger"
                    } else {
                        "interval_trigger"
                    };
                    if self
                        .run_instance_round(&inst.id, reason, None, now_epoch, trace.clone())
                        .await
                        .is_ok()
                    {
                        executed += 1;
                    }
                }
            }
        }
        executed
    }

    pub(super) fn serialize_instance_view(&self, inst: &InstanceRecord) -> Value {
        let mem = self.inner.instances.read_memory(&inst.id).ok();
        let mem_count = mem.as_ref().map(|m| m.rounds.len()).unwrap_or(0);
        let last_reflection_summary = mem
            .as_ref()
            .and_then(|m| m.facts.get("last_reflection_summary"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let recent_success_rate_pct = mem
            .as_ref()
            .and_then(|m| m.facts.get("recent_success_rate_pct"))
            .and_then(Value::as_u64);
        let recent_avg_duration_ms = mem
            .as_ref()
            .and_then(|m| m.facts.get("recent_avg_duration_ms"))
            .and_then(Value::as_u64);
        let last_outputs = mem
            .as_ref()
            .and_then(|m| {
                m.facts
                    .get("last_outputs")
                    .and_then(Value::as_array)
                    .cloned()
                    .or_else(|| {
                        m.rounds
                            .iter()
                            .rev()
                            .find_map(|r| {
                                r.outputs_summary
                                    .as_array()
                                    .filter(|a| !a.is_empty())
                                    .cloned()
                            })
                    })
            })
            .unwrap_or_default();
        let last_succeeded_round = mem.as_ref().and_then(|m| {
            m.rounds
                .iter()
                .rev()
                .find(|r| r.status == "succeeded" && r.outputs_summary.as_array().is_some_and(|a| !a.is_empty()))
                .map(|r| {
                    json!({
                        "round_id": r.round_id,
                        "timestamp_epoch": r.timestamp_epoch,
                        "duration_ms": r.duration_ms,
                        "outputs_summary": r.outputs_summary,
                    })
                })
        });
        let st = self.inner.instances.read_steward_state(&inst.id).ok();
        let active_brief = st
            .as_ref()
            .and_then(|s| s.latest_briefing.as_ref())
            .filter(|b| b.get("acknowledged").and_then(Value::as_bool) != Some(true));
        let has_active_briefing = active_brief.is_some();
        let briefing_summary = active_brief
            .and_then(|b| b.get("summary"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let briefing_severity = active_brief
            .and_then(|b| b.get("severity"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let pending_proposal_count = st
            .as_ref()
            .map(|s| {
                s.pending_proposals
                    .iter()
                    .filter(|p| p.get("status").and_then(Value::as_str) == Some("pending"))
                    .count()
            })
            .unwrap_or(0);
        json!({
            "id": inst.id,
            "name": inst.name,
            "card_id": inst.card_id,
            "status": inst.status,
            "paused_by_budget": inst.watchdog.paused_by_budget,
            "trigger": inst.trigger,
            "watchdog": inst.watchdog,
            "active_inputs": inst.active_inputs,
            "pending_inputs": inst.pending_inputs,
            "has_pending_hot_update": inst.pending_inputs.is_some(),
            "missed_pending_count": inst.missed_pending_count,
            "total_rounds": inst.total_rounds,
            "last_round_id": inst.last_round_id,
            "last_round_status": inst.last_round_status,
            "memory_count": mem_count,
            "has_active_briefing": has_active_briefing,
            "briefing_summary": briefing_summary,
            "briefing_severity": briefing_severity,
            "pending_proposal_count": pending_proposal_count,
            "last_reflection_summary": last_reflection_summary,
            "recent_success_rate_pct": recent_success_rate_pct,
            "recent_avg_duration_ms": recent_avg_duration_ms,
            "last_outputs": last_outputs,
            "last_succeeded_round": last_succeeded_round,
            "notice": inst.notice,
            "policy_overrides": inst.policy_overrides,
            "updated_at_epoch": inst.updated_at_epoch,
        })
    }

    pub(super) fn instance_list(&self) -> Result<Value, ApiError> {
        let all = self
            .inner
            .instances
            .load_all()
            .map_err(|_| api_error("run.unavailable"))?;
        let cards = self.cards_snapshot();
        let items: Vec<Value> = all
            .iter()
            .filter(|inst| cards.iter().any(|c| c.id == inst.card_id))
            .map(|inst| self.serialize_instance_view(inst))
            .collect();
        Ok(json!({ "instances": items, "now_epoch": now_epoch_secs() }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn instance_create(
        &self,
        card_id: &str,
        name: &str,
        trigger_kind: &str,
        interval_secs: Option<u64>,
        daily_time: Option<&str>,
        tz_offset_mins: Option<i32>,
        supplied: Map<String, Value>,
        missed_ask_threshold: Option<u32>,
        run_for_secs: Option<u64>,
        max_rounds: Option<u64>,
        on_complete_wake_instance_id: Option<String>,
        auto_wake_on_fresh_count: Option<u64>,
        trace: Option<&TraceCollector>,
    ) -> Result<Value, ApiError> {
        if !actual::is_valid_instance_name(name) {
            return Err(api_error("input.invalid"));
        }
        let card = self.find_card(card_id)?;
        let (store, path) = (self.inner.cards.clone(), card.path.clone());
        let snapshot = tokio::task::spawn_blocking(move || store.inspect(&path, true))
            .await
            .map_err(|_| api_error("run.unavailable"))?;
        if snapshot["validation"]["digest"] != card.digest {
            return Err(api_error("card.changed"));
        }
        let inputs = card
            .materialize(supplied, &snapshot["card"], &card_rules::value_matches)
            .map_err(|_| api_error("input.invalid"))?;

        let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
        let overrides = PolicyOverrides {
            max_auto_retries: None,
            missed_ask_threshold,
            memory_max_entries: None,
        };
        let eff_policy = instance_policy::resolve_policy(
            &self.inner.base_policy,
            &overrides,
            self.has_manager(),
            &open_keys,
            trace,
        )
        .map_err(|_| api_error("input.invalid"))?;

        let now = now_epoch_secs();
        let trigger = match trigger_kind {
            "manual" => TriggerSpec {
                kind: TriggerKind::Manual,
                interval_secs: None,
                daily_time: None,
                tz_offset_mins: None,
                last_run_at_epoch: None,
                next_due_epoch: None,
            },
            "interval" => {
                let secs = interval_secs.ok_or_else(|| api_error("input.invalid"))?;
                instance_policy::validate_interval_secs(&self.inner.base_policy, secs)
                    .map_err(|_| api_error("input.invalid"))?;
                TriggerSpec {
                    kind: TriggerKind::Interval,
                    interval_secs: Some(secs),
                    daily_time: None,
                    tz_offset_mins: None,
                    last_run_at_epoch: None,
                    next_due_epoch: Some(instance_scheduler::compute_next_due_after(now, secs)),
                }
            }
            "daily_at" => {
                let raw_t = daily_time.unwrap_or("08:00");
                let (_, _, norm_t) = instance_scheduler::parse_daily_hhmm(raw_t)
                    .ok_or_else(|| api_error("input.invalid"))?;
                let tz = tz_offset_mins.unwrap_or(480).clamp(-720, 840);
                let due = instance_scheduler::compute_next_daily_due(now, &norm_t, tz)
                    .ok_or_else(|| api_error("input.invalid"))?;
                TriggerSpec {
                    kind: TriggerKind::DailyAt,
                    interval_secs: Some(86_400),
                    daily_time: Some(norm_t),
                    tz_offset_mins: Some(tz),
                    last_run_at_epoch: None,
                    next_due_epoch: Some(due),
                }
            }
            _ => return Err(api_error("input.invalid")),
        };

        let mut watchdog = WatchdogConfig::default();
        if let Some(secs) = run_for_secs.filter(|&s| s > 0) {
            watchdog.auto_pause_at_epoch = Some(now.saturating_add(secs));
        }
        if let Some(mr) = max_rounds.filter(|&n| n > 0) {
            watchdog.max_rounds_remaining = Some(mr);
        }
        if let Some(ds) = on_complete_wake_instance_id
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        {
            watchdog.on_complete_wake_instance_id = Some(ds);
        }
        if let Some(fc) = auto_wake_on_fresh_count.filter(|&n| n > 0) {
            watchdog.auto_wake_on_fresh_count = Some(fc);
        }

        let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
        let id = format!("inst-{now}-{seq}");
        let record = InstanceRecord {
            schema: "relay.instance/1".into(),
            id: id.clone(),
            name: name.trim().to_owned(),
            card_id: card.id.clone(),
            card_digest: card.digest.clone(),
            status: InstanceStatus::Active,
            trigger,
            active_inputs: inputs,
            pending_inputs: None,
            policy_overrides: PolicyOverrideSnap {
                max_auto_retries: None,
                missed_ask_threshold: Some(eff_policy.missed_ask_threshold),
                memory_max_entries: Some(eff_policy.memory_max_entries),
            },
            watchdog,
            missed_pending_count: 0,
            total_rounds: 0,
            last_round_id: None,
            last_round_status: None,
            notice: Some("长期实例已就绪，具备独立记忆空间。".into()),
            created_at_epoch: now,
            updated_at_epoch: now,
        };
        self.inner
            .instances
            .create(&record, trace)
            .map_err(|_| api_error("run.unavailable"))?;
        self.emit_instance_updated(&record.card_id, &record.id, "active");
        Ok(json!({
            "instance": self.serialize_instance_view(&record),
            "policy": eff_policy
        }))
    }

    pub(super) async fn instance_update_inputs(
        &self,
        instance_id: &str,
        supplied: Map<String, Value>,
        trace: Option<&TraceCollector>,
    ) -> Result<Value, ApiError> {
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?;
        let (store, path) = (self.inner.cards.clone(), card.path.clone());
        let snapshot = tokio::task::spawn_blocking(move || store.inspect(&path, true))
            .await
            .map_err(|_| api_error("run.unavailable"))?;
        if snapshot["validation"]["digest"] != card.digest {
            return Err(api_error("card.changed"));
        }
        let validated_inputs = card
            .materialize(supplied, &snapshot["card"], &card_rules::value_matches)
            .map_err(|_| api_error("input.invalid"))?;
        let updated = self
            .inner
            .instances
            .stage_hot_update(instance_id, validated_inputs, trace)
            .map_err(|_| api_error("run.unavailable"))?;
        self.emit_instance_updated(&updated.card_id, &updated.id, "hot_update_staged");
        Ok(json!({ "instance": self.serialize_instance_view(&updated) }))
    }

    pub(super) fn instance_toggle(&self, instance_id: &str, action: &str) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        let inst = match action {
            "pause" => {
                // 先原子落盘 Paused，再向在途轮次广播取消，确保轮次收尾合并时绝不覆盖 Paused。
                let updated = self
                    .inner
                    .instances
                    .update(instance_id, |inst| {
                        inst.status = InstanceStatus::Paused;
                        inst.watchdog.paused_by_budget = false;
                        inst.notice = Some("实例已手动暂停，重开 CF 后也将保持暂停。".into());
                        inst.updated_at_epoch = now;
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                if let Some((_, cancel_tx)) = self
                    .inner
                    .instance_cancels
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(instance_id)
                {
                    let _ = cancel_tx.send(true);
                }
                let _ = self.inner.instances.append_log(instance_id, "paused", "用户手动暂停实例");
                updated
            }
            "resume" => {
                let updated = self
                    .inner
                    .instances
                    .update(instance_id, |inst| {
                        inst.status = InstanceStatus::Active;
                        inst.watchdog.paused_by_budget = false;
                        inst.missed_pending_count = 0;
                        if inst.trigger.kind == TriggerKind::Interval {
                            let secs = inst.trigger.interval_secs.unwrap_or(60);
                            inst.trigger.next_due_epoch =
                                Some(instance_scheduler::compute_next_due_after(now, secs));
                        } else if inst.trigger.kind == TriggerKind::DailyAt {
                            let hhmm = inst.trigger.daily_time.as_deref().unwrap_or("08:00");
                            let tz = inst.trigger.tz_offset_mins.unwrap_or(480);
                            inst.trigger.next_due_epoch =
                                instance_scheduler::compute_next_daily_due(now, hhmm, tz);
                        }
                        inst.notice = Some("实例已恢复守护。".into());
                        inst.updated_at_epoch = now;
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self.inner.instances.append_log(instance_id, "resumed", "用户手动恢复实例");
                updated
            }
            _ => return Err(api_error("input.invalid")),
        };
        self.emit_instance_updated(&inst.card_id, &inst.id, action);
        Ok(json!({ "instance": self.serialize_instance_view(&inst) }))
    }

    pub(super) async fn instance_resolve_missed(
        &self,
        instance_id: &str,
        decision: &str,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        let mut inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let now = now_epoch_secs();
        match decision {
            "skip_to_next" => {
                inst.status = InstanceStatus::Active;
                inst.missed_pending_count = 0;
                if inst.trigger.kind == TriggerKind::Interval {
                    let secs = inst.trigger.interval_secs.unwrap_or(60);
                    inst.trigger.next_due_epoch =
                        Some(instance_scheduler::compute_next_due_after(now, secs));
                } else if inst.trigger.kind == TriggerKind::DailyAt {
                    let hhmm = inst.trigger.daily_time.as_deref().unwrap_or("08:00");
                    let tz = inst.trigger.tz_offset_mins.unwrap_or(480);
                    inst.trigger.next_due_epoch =
                        instance_scheduler::compute_next_daily_due(now, hhmm, tz);
                }
                inst.notice = Some("已跳过离线漏跑轮次，继续按计划等待下一轮。".into());
                inst.updated_at_epoch = now;
                self.inner
                    .instances
                    .save(&inst)
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self
                    .inner
                    .instances
                    .append_log(instance_id, "missed_skipped", "用户确认跳过离线漏跑，等待下一轮");
                self.emit_instance_updated(&inst.card_id, &inst.id, "active");
                Ok(json!({ "instance": self.serialize_instance_view(&inst) }))
            }
            "catch_up_once" => {
                inst.status = InstanceStatus::Active;
                inst.missed_pending_count = 0;
                inst.updated_at_epoch = now;
                self.inner
                    .instances
                    .save(&inst)
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self
                    .inner
                    .instances
                    .append_log(instance_id, "missed_confirmed_catchup", "用户确认补跑一轮");
                self.run_instance_round(
                    instance_id,
                    "confirmed_catchup",
                    Some("已按您的确认补跑 1 轮并恢复后续计划。".into()),
                    now,
                    trace,
                )
                .await
            }
            _ => Err(api_error("input.invalid")),
        }
    }

    pub(super) fn instance_detail(&self, instance_id: &str, trace: Option<&TraceCollector>) -> Result<Value, ApiError> {
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?;
        let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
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
        let steward_state = self
            .inner
            .instances
            .read_steward_state(instance_id)
            .unwrap_or_default();
        let latest_briefing = steward_state.latest_briefing.clone();
        let usage_rollup = self.inner.instances.compute_usage_rollup(now_epoch_secs());
        let inst_usage = usage_rollup
            .by_instance
            .into_iter()
            .find(|u| u.instance_id == inst.id);
        let release_ptr = actual::read_release_pointer(&self.inner.cards_root, &inst.card_id);
        let pending_rel = actual::read_pending_release(&self.inner.cards_root, &inst.card_id);
        Ok(json!({
            "instance": self.serialize_instance_view(&inst),
            "policy": eff_policy,
            "memory": memory,
            "logs": logs,
            "steward_state": steward_state,
            "latest_briefing": latest_briefing,
            "usage_summary": inst_usage,
            "release": {
                "current_rev": release_ptr.as_ref().map(|p| p.current_rev.clone()),
                "previous_rev": release_ptr.as_ref().and_then(|p| p.previous_rev.clone()),
                "canary_status": release_ptr.as_ref().map(|p| p.canary_status.clone()).unwrap_or_else(|| "legacy".into()),
                "canary_failures": release_ptr.as_ref().map(|p| p.canary_failures).unwrap_or(0),
                "rollback_reason": release_ptr.as_ref().and_then(|p| p.rollback_reason.clone()),
                "pending_release": pending_rel,
            },
            "rolling_vault": {
                "enabled": self.current_instance_manager().is_some(),
                "max_slots": crate::records_vault::MAX_SLOTS,
            },
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn instance_update_trigger(
        &self,
        instance_id: &str,
        trigger_kind: &str,
        interval_secs: Option<u64>,
        daily_time: Option<&str>,
        tz_offset_mins: Option<i32>,
        run_for_secs: Option<u64>,
        max_rounds: Option<u64>,
        on_complete_wake_instance_id: Option<String>,
        auto_wake_on_fresh_count: Option<u64>,
    ) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        let new_trigger = match trigger_kind {
            "manual" => TriggerSpec {
                kind: TriggerKind::Manual,
                interval_secs: None,
                daily_time: None,
                tz_offset_mins: None,
                last_run_at_epoch: None,
                next_due_epoch: None,
            },
            "interval" => {
                let secs = interval_secs.ok_or_else(|| api_error("input.invalid"))?;
                instance_policy::validate_interval_secs(&self.inner.base_policy, secs)
                    .map_err(|_| api_error("input.invalid"))?;
                TriggerSpec {
                    kind: TriggerKind::Interval,
                    interval_secs: Some(secs),
                    daily_time: None,
                    tz_offset_mins: None,
                    last_run_at_epoch: None,
                    next_due_epoch: Some(instance_scheduler::compute_next_due_after(now, secs)),
                }
            }
            "daily_at" => {
                let raw_t = daily_time.unwrap_or("08:00");
                let (_, _, norm_t) = instance_scheduler::parse_daily_hhmm(raw_t)
                    .ok_or_else(|| api_error("input.invalid"))?;
                let tz = tz_offset_mins.unwrap_or(480).clamp(-720, 840);
                let due = instance_scheduler::compute_next_daily_due(now, &norm_t, tz)
                    .ok_or_else(|| api_error("input.invalid"))?;
                TriggerSpec {
                    kind: TriggerKind::DailyAt,
                    interval_secs: Some(86_400),
                    daily_time: Some(norm_t),
                    tz_offset_mins: Some(tz),
                    last_run_at_epoch: None,
                    next_due_epoch: Some(due),
                }
            }
            _ => return Err(api_error("input.invalid")),
        };
        let mut desc = match new_trigger.kind {
            TriggerKind::Manual => "手动触发".to_owned(),
            TriggerKind::Interval => format!("每 {} 秒自动触发", new_trigger.interval_secs.unwrap_or(60)),
            TriggerKind::DailyAt => format!("每天 {} 自动触发", new_trigger.daily_time.as_deref().unwrap_or("08:00")),
        };
        if let Some(secs) = run_for_secs.filter(|&s| s > 0) {
            desc.push_str(&format!(" · 限时 {:.1} 小时自动停机", secs as f64 / 3600.0));
        }
        if let Some(mr) = max_rounds.filter(|&n| n > 0) {
            desc.push_str(&format!(" · 定量 {mr} 轮自动停机"));
        }
        let updated = self
            .inner
            .instances
            .update(instance_id, |latest| {
                let prev_last = latest.trigger.last_run_at_epoch;
                latest.trigger = new_trigger.clone();
                latest.trigger.last_run_at_epoch = prev_last;
                if let Some(secs) = run_for_secs {
                    latest.watchdog.auto_pause_at_epoch = if secs == 0 {
                        None
                    } else {
                        Some(now.saturating_add(secs))
                    };
                }
                if let Some(mr) = max_rounds {
                    latest.watchdog.max_rounds_remaining = if mr == 0 { None } else { Some(mr) };
                }
                if let Some(ref ds) = on_complete_wake_instance_id {
                    let clean = ds.trim();
                    latest.watchdog.on_complete_wake_instance_id =
                        if clean.is_empty() || clean == instance_id {
                            None
                        } else {
                            Some(clean.to_owned())
                        };
                }
                if let Some(fc) = auto_wake_on_fresh_count {
                    latest.watchdog.auto_wake_on_fresh_count = if fc == 0 { None } else { Some(fc) };
                }
                latest.notice = Some(format!("触发计划已更新为：{desc}。"));
                latest.updated_at_epoch = now;
            })
            .map_err(|_| api_error("run.unavailable"))?;
        let _ = self.inner.instances.append_log(
            instance_id,
            "trigger_updated",
            &format!("更新触发计划为：{desc}"),
        );
        self.emit_instance_updated(&updated.card_id, &updated.id, "trigger_updated");
        Ok(json!({ "instance": self.serialize_instance_view(&updated) }))
    }

    pub(super) fn instance_update_watchdog(
        &self,
        instance_id: &str,
        enabled: Option<bool>,
        empty_output_streak_threshold: Option<u32>,
        duration_spike_multiplier: Option<f64>,
        reflect_every_n_rounds: Option<u32>,
        run_for_secs: Option<u64>,
        max_rounds: Option<u64>,
        on_complete_wake_instance_id: Option<String>,
        auto_wake_on_fresh_count: Option<u64>,
        daily_token_limit: Option<u64>,
        daily_cost_limit_usd: Option<f64>,
        budget_warn_pct: Option<u32>,
        round_token_spike_limit: Option<u64>,
        budget_pause_on_limit: Option<bool>,
    ) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        let saved = self
            .inner
            .instances
            .update(instance_id, |inst| {
                if let Some(en) = enabled {
                    inst.watchdog.enabled = en;
                }
                if let Some(th) = empty_output_streak_threshold {
                    inst.watchdog.empty_output_streak_threshold = th.min(20);
                }
                if let Some(mul) = duration_spike_multiplier
                    && mul.is_finite()
                {
                    inst.watchdog.duration_spike_multiplier = if mul <= 0.0 {
                        0.0
                    } else {
                        mul.clamp(1.5, 20.0)
                    };
                }
                if let Some(n) = reflect_every_n_rounds {
                    inst.watchdog.reflect_every_n_rounds = n.min(200);
                }
                if let Some(secs) = run_for_secs {
                    inst.watchdog.auto_pause_at_epoch = if secs == 0 {
                        None
                    } else {
                        Some(now.saturating_add(secs))
                    };
                }
                if let Some(mr) = max_rounds {
                    inst.watchdog.max_rounds_remaining = if mr == 0 { None } else { Some(mr) };
                }
                if let Some(ref ds) = on_complete_wake_instance_id {
                    let clean = ds.trim();
                    inst.watchdog.on_complete_wake_instance_id =
                        if clean.is_empty() || clean == instance_id {
                            None
                        } else {
                            Some(clean.to_owned())
                        };
                }
                if let Some(fc) = auto_wake_on_fresh_count {
                    inst.watchdog.auto_wake_on_fresh_count = if fc == 0 { None } else { Some(fc) };
                }
                if let Some(tl) = daily_token_limit {
                    inst.watchdog.daily_token_limit = if tl == 0 { None } else { Some(tl) };
                }
                if let Some(cl) = daily_cost_limit_usd
                    && cl.is_finite()
                {
                    inst.watchdog.daily_cost_limit_usd = if cl <= 0.0 { None } else { Some(cl) };
                }
                if let Some(wp) = budget_warn_pct {
                    inst.watchdog.budget_warn_pct = wp.clamp(10, 95);
                }
                if let Some(sp) = round_token_spike_limit {
                    inst.watchdog.round_token_spike_limit = if sp == 0 { None } else { Some(sp) };
                }
                if let Some(pl) = budget_pause_on_limit {
                    inst.watchdog.budget_pause_on_limit = pl;
                }
                inst.updated_at_epoch = now;
            })
            .map_err(|_| api_error("run.unavailable"))?;
        let _ = self.inner.instances.append_log(
            instance_id,
            "watchdog_updated",
            &format!(
                "看门狗{} · 连续空产出阈值 {} 轮 · 每 {} 轮自动复盘{}",
                if saved.watchdog.enabled { "已开启" } else { "已关闭" },
                saved.watchdog.empty_output_streak_threshold,
                saved.watchdog.reflect_every_n_rounds,
                saved
                    .watchdog
                    .on_complete_wake_instance_id
                    .as_deref()
                    .map(|ds| format!(" · 联动下游 {ds}"))
                    .unwrap_or_default()
            ),
        );
        self.emit_instance_updated(&saved.card_id, &saved.id, "watchdog_updated");
        Ok(json!({ "ok": true, "instance": self.serialize_instance_view(&saved) }))
    }

    pub(super) fn instance_delete(&self, instance_id: &str) -> Result<Value, ApiError> {
        // 正在执行的实例禁止直接删除，避免破坏在途子进程回收
        {
            let active = self
                .inner
                .instance_cancels
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if active.contains_key(instance_id) {
                return Err(api_error("instance.busy"));
            }
        }
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        self.inner
            .instances
            .delete(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        self.emit_instance_updated(&inst.card_id, instance_id, "deleted");
        Ok(json!({ "ok": true, "deleted_id": instance_id }))
    }

}
