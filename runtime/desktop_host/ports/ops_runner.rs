//! R4 长期实例单轮执行器与周期复盘逻辑。

use super::*;

impl DesktopHost {
    pub(super) async fn run_instance_round(
        &self,
        instance_id: &str,
        trigger_reason: &str,
        custom_notice: Option<String>,
        now_epoch: u64,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        if self.current_instance_manager().is_none() {
            return Err(api_error("run.denied"));
        }

        // 同实例并发防重入闸门：已有在途轮次时直接拒为 instance.busy，绝不覆盖或误取消正在跑的轮次。
        let token = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
        let (cancel_tx, cancel_rx) = watch::channel(self.inner.closed.load(Ordering::Acquire));
        {
            let mut cancels = self
                .inner
                .instance_cancels
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if cancels.contains_key(instance_id) {
                return Err(api_error("instance.busy"));
            }
            cancels.insert(instance_id.to_owned(), (token, cancel_tx));
        }
        let _run_guard = InstanceRunGuard {
            cancels: self.inner.instance_cancels.clone(),
            instance_id: instance_id.to_owned(),
            token,
        };

        // 跨实例串行排队：不同实例同时到点或并发唤醒时按 FIFO 排队依次执行，避免撞底层单活 run.busy 而漏跑；
        // 排队期间若收到暂停或关闭取消信号，立刻退出且不增加轮次计数。
        let _exec_slot = tokio::select! {
            biased;
            _ = wait_instance_cancel(cancel_rx.clone()) => {
                return Err(api_error("run.cancelled"));
            }
            guard = self.inner.instance_exec_queue.lock() => guard,
        };
        if self.inner.closed.load(Ordering::Acquire) {
            return Err(api_error("run.cancelled"));
        }
        // 排队拿到执行槽位后再捕获新鲜时间戳（保留显式测试未来时间戳以维持确定性回归语义）
        let round_start_epoch = now_epoch_secs().max(now_epoch);

        // 轮次边界零停机热更新：在持有串行执行锁且本轮尚未启动任何子进程前，自动激活该卡带待生效的新版本槽
        if let Ok(pre_inst) = self.inner.instances.load(instance_id) {
            if actual::read_pending_release(&self.inner.cards_root, &pre_inst.card_id).is_some() {
                let _ = self.promote_pending_and_reload_if_needed(
                    Some(&pre_inst.card_id),
                    Some(instance_id),
                    round_start_epoch,
                );
            }
        }

        // 定时/自动/流水线触发前先检查是否已触及 100% 日预算红线：若开启超限软停，则自动暂停不继续烧耗
        if matches!(
            trigger_reason,
            "interval_trigger" | "daily_trigger" | "auto_catchup" | "pipeline_handoff"
        ) {
            if let Ok(pre_inst) = self.inner.instances.load(instance_id) {
                let rollup = self.inner.instances.compute_usage_rollup(round_start_epoch);
                let fleet_hit = rollup.fleet_budget.pause_all_on_limit
                    && rollup.fleet_alert_level == "critical";
                let inst_hit = pre_inst.watchdog.budget_pause_on_limit
                    && rollup
                        .by_instance
                        .iter()
                        .find(|u| u.instance_id == instance_id)
                        .is_some_and(|u| u.alert_level == "critical");
                if fleet_hit || inst_hit {
                    let msg = if fleet_hit {
                        "全局单日资源预算已达 100% 红线，自动暂停定时触发，防止继续烧耗。"
                    } else {
                        "本实例单日资源预算已达 100% 红线，自动暂停定时触发，防止继续烧耗。"
                    };
                    if let Ok(paused) = self.inner.instances.update(instance_id, |latest| {
                        latest.status = InstanceStatus::Paused;
                        latest.watchdog.paused_by_budget = true;
                        latest.notice = Some(msg.into());
                        latest.updated_at_epoch = round_start_epoch;
                    }) {
                        let _ = self.inner.instances.append_log(instance_id, "budget_soft_paused", msg);
                        self.emit_instance_updated(&paused.card_id, &paused.id, "budget_paused");
                    }
                    if fleet_hit {
                        self.pause_active_peers_for_fleet_budget(instance_id, msg, round_start_epoch);
                    }
                    return Err(api_error("run.denied"));
                }
            }
        }

        let manager = self
            .current_instance_manager()
            .ok_or_else(|| api_error("run.denied"))?;

        let (inst, active_inputs, hot_applied) = self
            .inner
            .instances
            .commit_inputs_for_round(instance_id, trace.as_ref())
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?;
        let active_release_rev = actual::read_release_pointer(&self.inner.cards_root, &card.id)
            .map(|p| p.current_rev);

        let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
        let overrides = PolicyOverrides {
            max_auto_retries: inst.policy_overrides.max_auto_retries,
            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,
            memory_max_entries: inst.policy_overrides.memory_max_entries,
        };
        let eff_policy = instance_policy::resolve_policy(
            &self.inner.base_policy,
            &overrides,
            true,
            &open_keys,
            trace.as_ref(),
        )
        .map_err(|_| api_error("run.unavailable"))?;

        let round_no = inst.total_rounds + 1;
        let max_attempts = 1 + eff_policy.max_auto_retries;
        let mut attempts_used: u32 = 0;
        let mut round_id = String::new();
        let mut report = Value::Null;
        let mut status = String::from("failed");

        let _ = self.inner.events_tx.send(DesktopPushEvent {
            kind: "instance_running".into(),
            card_id: card.id.clone(),
            request_id: instance_id.to_owned(),
            step_id: None,
            status: "running".into(),
        });

        let round_started = std::time::Instant::now();
        let round_usage_acc = Arc::new(Mutex::new(RoundUsageSummary::default()));
        for attempt in 0..max_attempts {
            attempts_used = attempt + 1;
            let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
            round_id = if attempt == 0 {
                format!("{}-r{}-{}-{}", inst.id, round_no, round_start_epoch, seq)
            } else {
                format!("{}-r{}-try{}-{}-{}", inst.id, round_no, attempts_used, round_start_epoch, seq)
            };
            let _ = self.inner.instances.append_log(
                instance_id,
                if attempt == 0 { "round_started" } else { "round_auto_retry" },
                &format!(
                    "触发第 {} 轮执行（第 {} 次尝试，原因：{trigger_reason}，单号：{round_id}{}）",
                    round_no,
                    attempts_used,
                    active_release_rev
                        .as_deref()
                        .map(|r| format!("，版本槽：{r}"))
                        .unwrap_or_default()
                ),
            );
            // 为长期实例单轮执行挂上实时事件转发 + 步骤级资源消耗采集（StepUsage）
            let live_trace = trace.clone().unwrap_or_else(|| TraceCollector::new(round_id.clone()));
            let mut step_rx = live_trace.subscribe();
            let ev_tx = self.inner.events_tx.clone();
            let card_id_ev = card.id.clone();
            let inst_id_ev = instance_id.to_owned();
            let usage_acc_ev = round_usage_acc.clone();
            let step_forwarder = tokio::spawn(async move {
                while let Ok(ev) = step_rx.recv().await {
                    match ev {
                        RunEvent::StepStatusChanged { step_id, status, .. } => {
                            let _ = ev_tx.send(DesktopPushEvent {
                                kind: "instance_step".into(),
                                card_id: card_id_ev.clone(),
                                request_id: inst_id_ev.clone(),
                                step_id: Some(step_id),
                                status,
                            });
                        }
                        RunEvent::StepUsage { usage, .. } => {
                            if let Ok(mut guard) = usage_acc_ev.lock() {
                                guard.merge_step(&usage);
                            }
                        }
                        _ => {}
                    }
                }
            });
            let result = manager
                .call_traced(
                    round_id.clone(),
                    card.path.clone(),
                    active_inputs.clone(),
                    Some(card.digest.clone()),
                    wait_instance_cancel(cancel_rx.clone()),
                    Some(live_trace),
                )
                .await;
            // 给广播协程极短机会消费完最后一条 StepUsage 事件
            tokio::task::yield_now().await;
            step_forwarder.abort();
            let result = result.map_err(|_| api_error("run.unavailable"))?;
            report = result
                .structured_content
                .unwrap_or_else(|| json!({"status": "failed", "error": {"code": "run.unavailable"}}));
            status = report["status"].as_str().unwrap_or("unknown").to_owned();
            if status != "failed" {
                break;
            }
            let err_code = report["error"]["code"].as_str().unwrap_or("");
            let retryable = !matches!(
                err_code,
                "run.binding"
                    | "run.denied"
                    | "run.storage"
                    | "run.capacity"
                    | "card.changed"
                    | "run.card_changed"
                    | "run.inputs"
                    | "run.arguments"
                    | "run.cancelled"
                    | "run.timeout"
                    | "unknown"
            );
            if !retryable || attempt + 1 >= max_attempts {
                break;
            }
        }
        // 以完成时刻计算 next_due_epoch 与后续记账时间戳，避免慢轮次导致定时任务连续空转；
        // `_run_guard` 保留至整轮收尾完成，消除删除/回滚 TOCTOU。
        let round_finish_epoch = now_epoch_secs().max(round_start_epoch);

        // 严格诚实存证：只有真实落盘且拿到 record_path 的轮次才标 verified，绝不虚报。
        let integrity = if report.get("record_path").is_some() {
            "verified"
        } else {
            "not_recorded"
        };
        let projected = project_run_report(&card, &round_id, &report, integrity);

        let mut steward_diagnosis = None;
        let mut diag_notice: Option<String> = None;
        let raw_err_code = report["error"]["code"].as_str().map(str::to_owned);
        let raw_err_msg = report["error"]["message"].as_str().map(str::to_owned);
        let steps_arr = report.get("steps").cloned();
        let step_progress_summary = steps_arr
            .as_ref()
            .and_then(Value::as_array)
            .and_then(|arr| {
                if arr.is_empty() {
                    return None;
                }
                let ok_cnt = arr
                    .iter()
                    .filter(|s| s["status"].as_str() == Some("succeeded"))
                    .count();
                let stopped = arr.iter().find(|s| {
                    matches!(s["status"].as_str(), Some("failed") | Some("unknown"))
                });
                stopped.map(|s| {
                    format!(
                        "已完成 {}/{} 步，中止于步骤「{}」",
                        ok_cnt,
                        arr.len(),
                        s["id"].as_str().unwrap_or("unknown")
                    )
                })
            });

        if status == "unknown" || status == "failed" {
            let err_code = raw_err_code
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(if status == "unknown" { "unknown" } else { "run.failed" });
            let mem_snap = self
                .inner
                .instances
                .read_memory(instance_id)
                .unwrap_or_else(|_| crate::instance_store::InstanceMemory {
                    schema: "relay.instance-memory/1".into(),
                    instance_id: inst.id.clone(),
                    rounds: Vec::new(),
                    facts: BTreeMap::new(),
                });
            let log_snap = self
                .inner
                .instances
                .read_recent_logs(instance_id, 20)
                .unwrap_or_default();
            let latest_snap = self.inner.instances.load(instance_id).unwrap_or(inst.clone());
            let open_inputs = card_public_input_specs(&card);
            let view = instance_steward::build_public_view_with_contract(
                &latest_snap,
                &eff_policy,
                &open_keys,
                &open_inputs,
                &mem_snap,
                &log_snap,
                None,
                self.inner.base_policy.min_interval_secs,
                self.inner.base_policy.max_interval_secs,
                None,
            );
            let diag = instance_steward::diagnose_failure_with_attempts(
                &view,
                err_code,
                attempts_used,
                trace.as_ref(),
            );
            let step_prefix = step_progress_summary
                .as_deref()
                .map(|s| format!("{s} · "))
                .unwrap_or_default();
            diag_notice = Some(format!("{step_prefix}{} {}", diag.summary, diag.recommended_action));
            let _ = self.inner.instances.append_log(
                instance_id,
                "steward_diagnosis",
                &format!("{step_prefix}{}", diag.summary),
            );
            let trigger_ev = if status == "unknown" {
                "round_unknown"
            } else {
                "round_failed"
            };
            let mut briefing = instance_steward::build_on_duty_briefing(
                &view,
                trigger_ev,
                err_code,
                attempts_used,
                round_finish_epoch,
            );
            if let Some(ref sp) = step_progress_summary {
                briefing.summary = format!("{sp}。{}", briefing.summary);
            }
            if let Ok(b_val) = serde_json::to_value(&briefing) {
                let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                    st.latest_briefing = Some(b_val.clone());
                    st.messages.push(json!({
                        "id": format!("msg-brief-{round_finish_epoch}"),
                        "role": "assistant",
                        "kind": "briefing",
                        "timestamp_epoch": round_finish_epoch,
                        "text": format!("【自动值班简报】{} {}", briefing.summary, briefing.recommended_action),
                        "briefing": b_val,
                    }));
                });
            }
            steward_diagnosis = Some(diag);
        }

        // 若卡带处于金丝雀验证期且为非致命失败、尚未达到自动回滚阈值，保留 Active 以允许调度器跑下一轮完成验证/回滚
        let canary_retry_pending: Option<(String, u32, u32)> = if status == "failed" {
            actual::read_release_pointer(&self.inner.cards_root, &card.id).and_then(|ptr| {
                let fatal = Self::is_canary_fatal_code(raw_err_code.as_deref().unwrap_or(""));
                let max_f = ptr.canary_max_failures.max(1);
                let next_f = ptr.canary_failures.saturating_add(1);
                if ptr.canary_status == "verifying" && ptr.previous_rev.is_some() && !fatal && next_f < max_f {
                    Some((ptr.current_rev, next_f, max_f))
                } else {
                    None
                }
            })
        } else {
            None
        };

        // 在互斥锁内重新读取最新档案并做局部字段合并：若运行期间用户点了“暂停”，坚决保留 Paused 状态。
        let round_id_for_merge = round_id.clone();
        let status_for_merge = status.clone();
        let mut quota_completed_reason: Option<&'static str> = None;
        let mut handoff_after_quota: Option<(String, String)> = None;
        let saved_inst = self
            .inner
            .instances
            .update(instance_id, |latest| {
                latest.total_rounds += 1;
                latest.last_round_id = Some(round_id_for_merge.clone());
                latest.last_round_status = Some(status_for_merge.clone());
                latest.trigger.last_run_at_epoch = Some(round_finish_epoch);
                if latest.trigger.kind == TriggerKind::Interval {
                    let secs = latest.trigger.interval_secs.unwrap_or(60);
                    latest.trigger.next_due_epoch =
                        Some(instance_scheduler::compute_next_due_after(round_finish_epoch, secs));
                } else if latest.trigger.kind == TriggerKind::DailyAt {
                    let hhmm = latest.trigger.daily_time.as_deref().unwrap_or("08:00");
                    let tz = latest.trigger.tz_offset_mins.unwrap_or(480);
                    latest.trigger.next_due_epoch =
                        instance_scheduler::compute_next_daily_due(round_finish_epoch, hhmm, tz);
                }
                if let Some(rem) = latest.watchdog.max_rounds_remaining {
                    if rem <= 1 {
                        latest.watchdog.max_rounds_remaining = None;
                        quota_completed_reason = Some("已完成预定定量轮数目标，自动暂停归档。");
                    } else {
                        latest.watchdog.max_rounds_remaining = Some(rem - 1);
                    }
                }
                if let Some(stop_at) = latest.watchdog.auto_pause_at_epoch
                    && round_finish_epoch >= stop_at
                {
                    latest.watchdog.auto_pause_at_epoch = None;
                    quota_completed_reason
                        .get_or_insert("已完成预定限时运行目标，自动暂停归档。");
                }
                if let Some(q_msg) = quota_completed_reason {
                    latest.status = InstanceStatus::Paused;
                    latest.notice = Some(q_msg.into());
                    if let Some(ref ds) = latest.watchdog.on_complete_wake_instance_id
                        && !ds.is_empty()
                        && ds != &latest.id
                    {
                        handoff_after_quota = Some((ds.clone(), latest.name.clone()));
                    }
                } else if latest.status != InstanceStatus::Paused {
                    if let Some(msg) = diag_notice.take() {
                        if let Some((ref rev, next_f, max_f)) = canary_retry_pending {
                            latest.status = InstanceStatus::Active;
                            latest.notice = Some(format!(
                                "金丝雀验证版本 {rev} 第 {next_f}/{max_f} 次非致命失败，保持值守等待下一轮复验：{msg}"
                            ));
                        } else {
                            latest.status = InstanceStatus::NeedsAttention;
                            latest.notice = Some(msg);
                        }
                    } else if let Some(msg) = custom_notice {
                        latest.notice = Some(msg);
                    } else if hot_applied {
                        latest.notice = Some("热更新参数已在本轮自动生效并完成执行。".into());
                    } else {
                        latest.notice = Some(format!("最近一轮（{round_id_for_merge}）状态：{status_for_merge}"));
                    }
                }
                latest.updated_at_epoch = round_finish_epoch;
            })
            .map_err(|_| api_error("run.unavailable"))?;
        if let Some((ref rev, next_f, max_f)) = canary_retry_pending {
            let _ = self.inner.instances.append_log(
                instance_id,
                "release_canary_retry",
                &format!("版本槽 {rev} 金丝雀验证第 {next_f}/{max_f} 次非致命失败，保持 Active 等待下一轮复验"),
            );
        }

        if let Some(q_msg) = quota_completed_reason {
            let _ = self.inner.instances.append_log(instance_id, "quota_completed", q_msg);
            if let Some((ds_id, up_name)) = handoff_after_quota {
                let _ = self.inner.instances.append_log(
                    instance_id,
                    "pipeline_handoff",
                    &format!("本房间限时/定量收官，自动联动唤醒下游房间 {ds_id}"),
                );
                self.inner
                    .catchup_queue
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push_back((
                        ds_id,
                        format!("[pipeline]由上游「{up_name}」完成排程目标后自动联动唤醒生产"),
                    ));
            }
        }

        let duration_ms = round_started.elapsed().as_millis() as u64;
        // 汇总本轮资源消耗（优先采用 R2c 实时采集的 StepUsage，若为空则回退扫描 report.outputs 中的 _usage）
        let mut round_usage = round_usage_acc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if round_usage.is_empty()
            && let Some(outs) = report.get("outputs")
        {
            collect_usage_from_outputs(outs, &mut round_usage);
        }
        let usage_opt = if round_usage.is_empty() {
            None
        } else {
            Some(round_usage.clone())
        };

        let mem_entry = MemoryRoundEntry {
            round_id: round_id.clone(),
            timestamp_epoch: round_finish_epoch,
            trigger_reason: trigger_reason.to_owned(),
            status: status.clone(),
            inputs_used: active_inputs,
            outputs_summary: projected["outputs"].clone(),
            note: if hot_applied {
                Some("本轮应用了热更新参数".into())
            } else {
                step_progress_summary.clone()
            },
            integrity: Some(integrity.to_owned()),
            record_path: report
                .get("record_path")
                .and_then(Value::as_str)
                .map(str::to_owned),
            duration_ms: Some(duration_ms),
            error_code: raw_err_code.clone(),
            error_message: raw_err_msg,
            steps: steps_arr,
            usage: usage_opt.clone(),
            release_rev: active_release_rev.clone(),
        };
        let updated_mem = self
            .inner
            .instances
            .append_memory_round(
                instance_id,
                mem_entry,
                eff_policy.memory_max_entries,
                trace.as_ref(),
            )
            .ok();
        let _ = self.inner.instances.append_log(
            instance_id,
            "round_finished",
            &format!(
                "第 {} 轮结束（单号：{round_id}，状态：{status}，耗时 {:.1}s，尝试 {attempts_used} 次{}）",
                saved_inst.total_rounds,
                duration_ms as f64 / 1000.0,
                usage_opt
                    .as_ref()
                    .map(|u| format!("，消耗 {} tok / ${:.4}", u.total_tokens, u.est_cost_usd))
                    .unwrap_or_default()
            ),
        );

        // Hook 0a: 资源燃料账本记账 + 三档预算告警与软停熔断（单轮飙升 / 100% 红线软停 / 70% 黄线告警）
        let (budget_event_status, budget_alert_val) = if let Some(ref u) = usage_opt {
            self.handle_post_round_budget(
                instance_id,
                &saved_inst,
                &card.id,
                &round_id,
                u,
                updated_mem.as_ref(),
                round_finish_epoch,
            )
        } else {
            (None, None)
        };

        // Hook 0b: 版本槽金丝雀验证与连续失败自动回滚（保护 24h 产线免受坏版本拖垮）
        let mut canary_rollback_val: Option<Value> = None;
        if let Some(mut ptr) = actual::read_release_pointer(&self.inner.cards_root, &card.id)
            && ptr.canary_status == "verifying"
        {
            if status == "succeeded" {
                ptr.canary_status = "healthy".into();
                ptr.canary_failures = 0;
                if let Some(last) = ptr.history.last_mut()
                    && last.rev_id == ptr.current_rev
                {
                    last.status = "healthy".into();
                }
                let _ = actual::write_release_pointer(
                    &self.inner.cards_root,
                    &ptr,
                    &safe_fs::atomic_write_bytes_replace,
                );
                let _ = self.inner.instances.append_log(
                    instance_id,
                    "release_canary_passed",
                    &format!("新版本槽 {} 首轮运行成功，金丝雀转正为 healthy", ptr.current_rev),
                );
            } else if matches!(status.as_str(), "failed" | "unknown") && ptr.previous_rev.is_some() {
                ptr.canary_failures = ptr.canary_failures.saturating_add(1);
                let fatal_code = Self::is_canary_fatal_code(raw_err_code.as_deref().unwrap_or(""));
                let threshold = if fatal_code { 1 } else { ptr.canary_max_failures.max(1) };
                if ptr.canary_failures >= threshold {
                    let rb_reason = format!(
                        "新版本 {} 金丝雀验证失败 {} 次（错误码：{}）",
                        ptr.current_rev,
                        ptr.canary_failures,
                        raw_err_code.as_deref().unwrap_or(&status)
                    );
                    if let Ok(rb) = self.rollback_card_release_internal(
                        &card.id,
                        None,
                        Some(&rb_reason),
                        round_finish_epoch,
                        true,
                    ) {
                        canary_rollback_val = Some(rb);
                    }
                } else {
                    let _ = actual::write_release_pointer(
                        &self.inner.cards_root,
                        &ptr,
                        &safe_fs::atomic_write_bytes_replace,
                    );
                }
            }
        }

        // 释放跨实例串行执行槽位，避免后续看门狗/周期复盘外部 LLM 调用阻塞其他实例（仍保留 `_run_guard` 至本轮完全收尾）
        drop(_exec_slot);

        // Hook 1: on_round_completed —— 0 Token 确定性软异常看门狗（仅命中软异常时按需唤醒 AI 管家深度研判）
        let mut watchdog_alert: Option<Value> = None;
        if status == "succeeded" && saved_inst.watchdog.enabled
            && let Some(ref mem_now) = updated_mem
        {
            let snaps: Vec<RoundTelemetrySnap> = mem_now
                .rounds
                .iter()
                .map(|r| RoundTelemetrySnap {
                    round_id: r.round_id.clone(),
                    status: r.status.clone(),
                    duration_ms: r.duration_ms,
                    outputs_summary: r.outputs_summary.clone(),
                })
                .collect();
            if let Some(sig) = instance_steward::evaluate_soft_anomaly_with_budget(
                &snaps,
                saved_inst.watchdog.empty_output_streak_threshold,
                saved_inst.watchdog.duration_spike_multiplier,
                saved_inst.trigger.interval_secs,
            ) {
                if let Ok((_, _, view)) = self.build_instance_public_view(instance_id, trace.as_ref()) {
                    let engine = self.load_steward_engine();
                    let ai_note = instance_steward::enrich_hook_insight(
                        &engine,
                        &view,
                        "on_round_completed.soft_anomaly",
                        &format!("{}：{}", sig.title, sig.summary),
                        trace.as_ref(),
                    )
                    .await;
                    let briefing = instance_steward::build_soft_anomaly_briefing(
                        &view,
                        &sig,
                        round_finish_epoch,
                        ai_note.as_deref(),
                    );
                    if let Ok(b_val) = serde_json::to_value(&briefing) {
                        let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                            st.latest_briefing = Some(b_val.clone());
                            st.messages.push(json!({
                                "id": format!("msg-wd-{round_finish_epoch}"),
                                "role": "assistant",
                                "kind": "briefing",
                                "timestamp_epoch": round_finish_epoch,
                                "text": format!("【看门狗预警 · {}】{} {}", sig.title, briefing.summary, briefing.recommended_action),
                                "briefing": b_val,
                            }));
                        });
                        let _ = self.inner.instances.append_log(
                            instance_id,
                            "steward_watchdog_alert",
                            &format!("{}（{}）", sig.title, sig.code),
                        );
                        let _ = self.inner.instances.update(instance_id, |latest| {
                            latest.notice = Some(format!("看门狗预警：{}", sig.title));
                        });
                        watchdog_alert = Some(b_val);
                    }
                }
            }
        }

        // Hook 1b: 跨实例鲜活库存达标自动联动唤醒（如雷达攒满 N 条 24h 未播新料后自动唤醒下游日报出片，带 30 分钟冷却防刷屏）
        if quota_completed_reason.is_none()
            && status == "succeeded"
            && let Some(ref ds_id) = saved_inst.watchdog.on_complete_wake_instance_id
            && !ds_id.is_empty()
            && ds_id != instance_id
            && let Some(min_fresh) = saved_inst.watchdog.auto_wake_on_fresh_count.filter(|&c| c > 0)
        {
            let last_handoff_ep: u64 = updated_mem
                .as_ref()
                .and_then(|m| m.facts.get("last_auto_handoff_epoch"))
                .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok())))
                .unwrap_or(0);
            if round_finish_epoch >= last_handoff_ep.saturating_add(1800) {
                let cards_root = self.inner.cards_root.clone();
                let card_rel = card.path.clone();
                let fresh_cnt = tokio::task::spawn_blocking(move || {
                    actual::probe_card_fresh_unbroadcast_count(&cards_root, &card_rel, round_finish_epoch)
                })
                .await
                .ok()
                .flatten();
                if let Some(cnt) = fresh_cnt.filter(|&c| c >= min_fresh) {
                    let _ = self
                        .inner
                        .instances
                        .update_memory_facts(instance_id, |facts| {
                            facts.insert("last_auto_handoff_epoch".into(), json!(round_finish_epoch));
                        });
                    let _ = self.inner.instances.append_log(
                        instance_id,
                        "pipeline_handoff",
                        &format!("共享库 24h 待播新料已达 {cnt} 条（阈值 {min_fresh} 条），自动联动唤醒下游房间 {ds_id}"),
                    );
                    self.inner
                        .catchup_queue
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push_back((
                            ds_id.clone(),
                            format!(
                                "[pipeline]上游「{}」已攒满 {cnt} 条 24h 鲜活待播素材，自动联动唤醒出片",
                                saved_inst.name
                            ),
                        ));
                }
            }
        }

        // Hook 2: on_reflection_due —— 周期复盘优化 Loop（满 N 轮沉淀 memory.facts 并按需起草优化提案卡片）
        let mut reflection_val: Option<Value> = None;
        let reflect_every = saved_inst.watchdog.reflect_every_n_rounds as u64;
        if reflect_every > 0
            && saved_inst.total_rounds > 0
            && saved_inst.total_rounds % reflect_every == 0
        {
            if let Ok(rv) = self
                .run_reflection_core(instance_id, "scheduled_reflection", round_finish_epoch, trace.as_ref())
                .await
            {
                reflection_val = Some(rv);
            }
        }

        let final_inst = self.inner.instances.load(instance_id).unwrap_or(saved_inst);

        // 也把记录登记到单次运行会话表（R4e）里，方便按 request_id 统一查看
        self.inner
            .sessions
            .register_completed(round_id.clone(), card.id.clone(), report);
        let notify_status = budget_event_status.unwrap_or(&status);
        self.emit_instance_updated(&card.id, &final_inst.id, notify_status);

        Ok(json!({
            "instance": self.serialize_instance_view(&final_inst),
            "round": projected,
            "hot_update_applied": hot_applied,
            "release_rev": active_release_rev,
            "usage": usage_opt,
            "budget_alert": budget_alert_val,
            "canary_rollback": canary_rollback_val,
            "attempts": attempts_used,
            "duration_ms": duration_ms,
            "steward_diagnosis": steward_diagnosis,
            "watchdog_alert": watchdog_alert,
            "reflection": reflection_val,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn run_reflection_core(
        &self,
        instance_id: &str,
        reason: &str,
        now_epoch: u64,
        trace: Option<&TraceCollector>,
    ) -> Result<Value, ApiError> {
        let (inst, _, view) = self.build_instance_public_view(instance_id, trace)?;
        let mem = self
            .inner
            .instances
            .read_memory(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let snaps: Vec<RoundTelemetrySnap> = mem
            .rounds
            .iter()
            .map(|r| RoundTelemetrySnap {
                round_id: r.round_id.clone(),
                status: r.status.clone(),
                duration_ms: r.duration_ms,
                outputs_summary: r.outputs_summary.clone(),
            })
            .collect();
        let pre = instance_steward::compute_reflection_outcome(&view, &snaps, now_epoch, None);
        let engine = self.load_steward_engine();
        let ai_note = if snaps.is_empty() {
            None
        } else {
            instance_steward::enrich_hook_insight(
                &engine,
                &view,
                "on_reflection_due",
                &format!("{} {}", pre.summary, pre.recommended_action),
                trace,
            )
            .await
        };
        let outcome =
            instance_steward::compute_reflection_outcome(&view, &snaps, now_epoch, ai_note.as_deref());

        let facts_to_write = outcome.facts_patch.clone();
        let updated_mem = self
            .inner
            .instances
            .update_memory_facts(instance_id, |facts| {
                for (k, v) in facts_to_write {
                    facts.insert(k, v);
                }
            })
            .map_err(|_| api_error("run.unavailable"))?;

        let mut proposal_val: Option<Value> = None;
        if let Some(ref act) = outcome.suggested_action
            && instance_steward::validate_steward_action(&view, act).is_ok()
        {
            let prop = instance_steward::build_proposal_card(
                format!("prop-refl-{now_epoch}"),
                now_epoch,
                "instance",
                Some(instance_id.to_owned()),
                Some(inst.name.clone()),
                act,
                Some(&inst.active_inputs),
                Some(&view.trigger_summary),
            );
            if let Ok(pv) = serde_json::to_value(&prop) {
                proposal_val = Some(pv);
            }
        }

        let summary_text = format!("{} 建议：{}", outcome.summary, outcome.recommended_action);
        let p_clone = proposal_val.clone();
        let updated_steward = self
            .inner
            .instances
            .update_steward_state(instance_id, |st| {
                st.messages.push(json!({
                    "id": format!("msg-refl-{now_epoch}"),
                    "role": "assistant",
                    "kind": "reflection",
                    "timestamp_epoch": now_epoch,
                    "text": summary_text,
                    "executed_action": if reason == "manual_reflection" { "manual_reflection" } else { "periodic_reflection" },
                }));
                if let Some(pv) = p_clone {
                    st.pending_proposals.push(pv);
                }
            })
            .map_err(|_| api_error("run.unavailable"))?;
        let _ = self
            .inner
            .instances
            .append_log(instance_id, "steward_reflection", &outcome.summary);
        self.emit_instance_updated(&inst.card_id, &inst.id, "reflection");
        Ok(json!({
            "ok": true,
            "reflection": outcome,
            "memory": updated_mem,
            "steward_state": updated_steward,
            "proposal": proposal_val,
        }))
    }

    pub(super) async fn instance_run_reflection(
        &self,
        instance_id: &str,
        trace: Option<&TraceCollector>,
    ) -> Result<Value, ApiError> {
        self.run_reflection_core(instance_id, "manual_reflection", now_epoch_secs(), trace)
            .await
    }

}
