//! R4 运行实例与管家 · 连接入口：组合卡带校验(C1)、本机绑定(R1)、单轮引擎(R2)、保险库(R3a)、
//! 轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、实例管家(R4d)、单次运行会话(R4e)与实时事件流(B5)，
//! 提供单次运行委托 + 长期运行实例全生命周期（热更新、独立记忆、自动恢复、自然语言与异常管家）。

#[path = "../code/impl.rs"]
pub(super) mod actual;

use crate::{
    bindings_room::Bindings,
    card_rules::{self, CardStore},
    instance_policy::{self, BasePolicyBounds, PolicyOverrides},
    instance_scheduler::{self, RecoveryDecision},
    instance_steward::{
        self, FleetCardCatalogItem, FleetInstanceDigest, FleetPublicView, OnDutyBriefing,
        PendingStewardProposal, PublicInputSpec, RoundTelemetrySnap, StewardAction,
        StewardEngineConfig,
    },
    instance_store::{
        FleetBudgetConfig, InstanceRecord, InstanceStatus, InstanceStore, MemoryRoundEntry,
        PolicyOverrideSnap, RoundUsageSummary, TriggerKind, TriggerSpec, UsageLedgerEntry,
        WatchdogConfig, collect_usage_from_outputs, now_epoch_secs,
    },
    records_vault::RecordStore,
    run_engine::RunManager,
    safe_fs,
    single_run_session::{SessionCardSpec, SessionPushEvent, SingleRunHub},
    strict_json,
    telemetry::{RunEvent, TraceCollector},
};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{broadcast, watch},
    task::JoinHandle,
};

pub use actual::{
    ApiError, DesktopCard, DesktopConfig, DesktopInput, DesktopOutput, DesktopPushEvent,
    DesktopRole, api_error, project_run_report,
};

pub(super) static INSTANCE_SEQ: AtomicU64 = AtomicU64::new(1);

pub(super) fn card_spec(card: &DesktopCard) -> SessionCardSpec {
    SessionCardSpec {
        id: card.id.clone(),
        path: card.path.clone(),
        digest: card.digest.clone(),
    }
}

pub(super) fn card_public_input_specs(card: &DesktopCard) -> Vec<PublicInputSpec> {
    card.inputs
        .iter()
        .map(|i| PublicInputSpec {
            key: i.key.clone(),
            label: i.label.clone(),
            default: i.default.clone(),
            choices: i.choices.clone(),
            max_chars: i.max_chars,
        })
        .collect()
}

#[derive(Clone)]
pub struct DesktopHost {
    pub(super) inner: Arc<HostInner>,
}

pub(super) struct HostInner {
    pub(super) role: DesktopRole,
    pub(super) config_path: PathBuf,
    pub(super) cards_root: PathBuf,
    pub(super) runs_root: PathBuf,
    pub(super) inst_records_dir: PathBuf,
    pub(super) cards_registry: RwLock<Vec<DesktopCard>>,
    pub(super) bindings_path: RwLock<Option<PathBuf>>,
    pub(super) cards: Arc<CardStore>,
    pub(super) records: Arc<RecordStore>,
    pub(super) instance_records: Arc<RecordStore>,
    pub(super) instances: Arc<InstanceStore>,
    pub(super) base_policy: BasePolicyBounds,
    pub(super) manager: RwLock<Option<RunManager>>,
    pub(super) instance_manager: RwLock<Option<RunManager>>,
    pub(super) release_lock: Mutex<()>,
    pub(super) instance_exec_queue: tokio::sync::Mutex<()>,
    pub(super) sessions: SingleRunHub,
    pub(super) closed: AtomicBool,
    pub(super) events_tx: broadcast::Sender<DesktopPushEvent>,
    pub(super) catchup_queue: Mutex<VecDeque<(String, String)>>,
    pub(super) instance_cancels: Arc<Mutex<BTreeMap<String, (u64, watch::Sender<bool>)>>>,
    pub(super) scheduler_stop: watch::Sender<bool>,
    pub(super) scheduler_task: Mutex<Option<JoinHandle<()>>>,
}

/// 只有在收到显式 `true` 取消信号时才触发取消；若发送端正常 drop，永不误判为取消。
pub(super) async fn wait_instance_cancel(mut rx: watch::Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    loop {
        match rx.changed().await {
            Ok(()) => {
                if *rx.borrow() {
                    return;
                }
            }
            Err(_) => {
                std::future::pending::<()>().await;
            }
        }
    }
}

/// RAII 守卫：退出本轮时只移除自己 token 对应的取消登记，绝不误删并发请求的新条目。
pub(super) struct InstanceRunGuard {
    pub(super) cancels: Arc<Mutex<BTreeMap<String, (u64, watch::Sender<bool>)>>>,
    pub(super) instance_id: String,
    pub(super) token: u64,
}

impl Drop for InstanceRunGuard {
    fn drop(&mut self) {
        let mut map = self.cancels.lock().unwrap_or_else(|e| e.into_inner());
        if map.get(&self.instance_id).is_some_and(|(t, _)| *t == self.token) {
            map.remove(&self.instance_id);
        }
    }
}


#[path = "ops_instances.rs"]
mod ops_instances;
#[path = "ops_releases.rs"]
mod ops_releases;
#[path = "ops_runner.rs"]
mod ops_runner;
#[path = "ops_steward.rs"]
mod ops_steward;

impl DesktopHost {
    pub fn open(path: &Path, role: DesktopRole) -> Result<Self, String> {
        Self::open_at_epoch(path, role, now_epoch_secs(), None)
    }

    /// 带显式当前时间戳与可选轨迹的打开入口（便于确定性测试重启恢复与单/多次漏跑）。
    pub fn open_at_epoch(
        path: &Path,
        role: DesktopRole,
        now_epoch: u64,
        trace: Option<&TraceCollector>,
    ) -> Result<Self, String> {
        let is_digest = |s: &str| strict_json::is_sha256_digest(&Value::String(s.to_owned()));
        let deps = actual::ConfigDeps {
            is_valid_id: &safe_fs::is_valid_request_id,
            is_digest: &is_digest,
            canonical_dir: &safe_fs::canonical_existing_dir,
            paths_overlap: &safe_fs::paths_overlap,
            value_matches: &card_rules::value_matches,
        };
        let inspect_fn = |root: &Path, card_path: &str| {
            let store = CardStore::open(root).map_err(|e| format!("打开卡带根目录失败：{e}"))?;
            Ok(store.inspect(card_path, true))
        };
        let config = actual::load_config_core(path, &inspect_fn, &deps)?;
        let cards = Arc::new(
            CardStore::open(&config.cards_root)
                .map_err(|e| format!("打开卡带目录失败：{e}"))?,
        );
        let records = Arc::new(RecordStore::open(&config.runs_root)?);
        let inst_records_dir = {
            let base = config
                .runs_root
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("runs");
            config.runs_root.with_file_name(format!("{base}-instance-records"))
        };
        std::fs::create_dir_all(&inst_records_dir)
            .map_err(|e| format!("创建长期实例存证目录失败：{e}"))?;
        let instance_records = Arc::new(RecordStore::open_rolling(&inst_records_dir, 32)?);
        let bindings = config
            .bindings
            .as_str()
            .map(|p| Bindings::load_with_artifacts(Path::new(p), &config.cards_root, &config.runs_root))
            .transpose()?;
        let instance_bindings = config
            .bindings
            .as_str()
            .map(|p| Bindings::load_with_artifacts(Path::new(p), &config.cards_root, &inst_records_dir))
            .transpose()?;
        let instances = Arc::new(InstanceStore::open(&config.runs_root)?);
        let manager = bindings.map(|b| RunManager::new_persistent(cards.clone(), b, records.clone()));
        let instance_manager = instance_bindings
            .map(|b| RunManager::new_rolling_persistent(cards.clone(), b, instance_records.clone(), 32));
        let card_specs: Vec<SessionCardSpec> = config.cards.iter().map(card_spec).collect();
        let sessions = SingleRunHub::from_records(&records, &card_specs);

        let base_policy = BasePolicyBounds::default();
        let mut catchup_queue = VecDeque::new();
        let (events_tx, _) = broadcast::channel(256);

        // 重开 CF 时自动评估所有已存长期实例（I-037 / I-038：自动恢复、单次漏跑补做并提醒、连续多次漏跑待确认、unknown 绝不盲目重放）
        match instances.load_all() {
            Ok(saved_instances) => {
                for mut inst in saved_instances {
                    let Some(card) = config.cards.iter().find(|c| c.id == inst.card_id) else {
                        continue;
                    };
                    // 若离线期间卡带已通过版本槽合法热更新，重开时自动采纳新 digest 避免老实例静默掉线
                    if card.digest != inst.card_digest {
                        inst.card_digest = card.digest.clone();
                        inst.updated_at_epoch = now_epoch;
                        let _ = instances.save(&inst);
                        let _ = instances.append_log(
                            &inst.id,
                            "release_adopted",
                            &format!("重开后自动采纳卡带新版本指纹 {}", card.digest),
                        );
                    }
                    let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
                    let overrides = PolicyOverrides {
                        max_auto_retries: inst.policy_overrides.max_auto_retries,
                        missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,
                        memory_max_entries: inst.policy_overrides.memory_max_entries,
                    };
                    let Ok(eff_policy) = instance_policy::resolve_policy(
                        &base_policy,
                        &overrides,
                        instance_manager.is_some(),
                        &open_keys,
                        trace,
                    ) else {
                        continue;
                    };
                    let save_inst = |inst: &InstanceRecord| {
                        if let Err(err) = instances.save(inst) {
                            eprintln!("desktop_host.recovery_save_failed({}): {err}", inst.id);
                            if let Some(t) = trace {
                                t.fail("R4", "runtime/desktop_host/ports/entry.rs", "R4b", "instance.save_failed", &err);
                            }
                        }
                    };
                    if inst.status == InstanceStatus::Active
                        && let Some(stop_at) = inst.watchdog.auto_pause_at_epoch
                        && now_epoch >= stop_at
                    {
                        inst.status = InstanceStatus::Paused;
                        inst.watchdog.auto_pause_at_epoch = None;
                        inst.notice = Some("离线期间已达预定限时截止时间，已自动暂停归档。".into());
                        inst.updated_at_epoch = now_epoch;
                        save_inst(&inst);
                        let _ = instances.append_log(&inst.id, "quota_completed", "离线期间到达限时截止时间，重开后自动暂停归档");
                        continue;
                    }
                    match instance_scheduler::evaluate_recovery(&inst, &eff_policy, now_epoch, trace) {
                        RecoveryDecision::KeepPaused
                        | RecoveryDecision::KeepNeedsAttention
                        | RecoveryDecision::ReadyManual => {}
                        RecoveryDecision::HoldUnknownSideEffect { message } => {
                            inst.status = InstanceStatus::NeedsAttention;
                            inst.notice = Some(message.clone());
                            inst.updated_at_epoch = now_epoch;
                            save_inst(&inst);
                            let _ = instances.append_log(&inst.id, "recovery_hold_unknown", &message);
                        }
                        RecoveryDecision::ResumeSchedule { next_due_epoch } => {
                            inst.status = InstanceStatus::Active;
                            inst.trigger.next_due_epoch = Some(next_due_epoch);
                            inst.notice = Some("重新打开 CF 后已自动恢复定时守护。".into());
                            inst.updated_at_epoch = now_epoch;
                            save_inst(&inst);
                            let _ = instances.append_log(&inst.id, "recovery_resumed", "重开后已自动恢复定时守护");
                        }
                        RecoveryDecision::AutoCatchUpOnce {
                            missed_count,
                            next_due_epoch,
                            reminder,
                        } => {
                            inst.status = InstanceStatus::Active;
                            inst.missed_pending_count = 0;
                            inst.trigger.next_due_epoch = Some(next_due_epoch);
                            inst.notice = Some(reminder.clone());
                            inst.updated_at_epoch = now_epoch;
                            save_inst(&inst);
                            let _ = instances.append_log(
                                &inst.id,
                                "recovery_catchup_queued",
                                &format!("离线漏跑 {missed_count} 轮，已排入自动补做队列"),
                            );
                            catchup_queue.push_back((inst.id.clone(), reminder));
                        }
                        RecoveryDecision::AskUserBeforeCatchUp {
                            missed_count,
                            prompt,
                            ..
                        } => {
                            inst.status = InstanceStatus::NeedsAttention;
                            inst.missed_pending_count = missed_count;
                            inst.notice = Some(prompt.clone());
                            inst.updated_at_epoch = now_epoch;
                            save_inst(&inst);
                            let _ = instances.append_log(&inst.id, "recovery_ask_user", &prompt);
                            // 自动生成漏跑值班诊断简报并置顶到本实例管家对话流
                            let mem_snap = instances.read_memory(&inst.id).unwrap_or_default();
                            let log_snap = instances.read_recent_logs(&inst.id, 10).unwrap_or_default();
                            let input_specs: Vec<PublicInputSpec> = config
                                .cards
                                .iter()
                                .find(|c| c.id == inst.card_id)
                                .map(card_public_input_specs)
                                .unwrap_or_default();
                            let view = instance_steward::build_public_view_with_contract(
                                &inst,
                                &eff_policy,
                                &open_keys,
                                &input_specs,
                                &mem_snap,
                                &log_snap,
                                None,
                                base_policy.min_interval_secs,
                                base_policy.max_interval_secs,
                                None,
                            );
                            let briefing = instance_steward::build_on_duty_briefing(
                                &view,
                                "missed_threshold",
                                "missed_threshold",
                                0,
                                now_epoch,
                            );
                            if let Ok(b_val) = serde_json::to_value(&briefing) {
                                let _ = instances.update_steward_state(&inst.id, |st| {
                                    st.latest_briefing = Some(b_val.clone());
                                    st.messages.push(json!({
                                        "id": format!("msg-brief-{now_epoch}"),
                                        "role": "assistant",
                                        "kind": "briefing",
                                        "timestamp_epoch": now_epoch,
                                        "text": format!("【自动值班简报】{} {}", briefing.summary, briefing.recommended_action),
                                        "briefing": b_val,
                                    }));
                                });
                            }
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("desktop_host.recovery_load_failed: {err}");
                if let Some(t) = trace {
                    t.fail("R4", "runtime/desktop_host/ports/entry.rs", "R4b", "instance.load_failed", &err);
                }
                let _ = events_tx.send(DesktopPushEvent {
                    kind: "recovery_error".into(),
                    card_id: String::new(),
                    request_id: String::new(),
                    step_id: None,
                    status: err,
                });
            }
        }

        let (scheduler_stop, _) = watch::channel(false);
        let init_bindings_path = config
            .bindings
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let cards_root = config.cards_root.clone();
        let runs_root = config.runs_root.clone();
        Ok(Self {
            inner: Arc::new(HostInner {
                role,
                config_path: path.to_path_buf(),
                cards_root,
                runs_root,
                inst_records_dir,
                cards_registry: RwLock::new(config.cards),
                bindings_path: RwLock::new(init_bindings_path),
                cards,
                records,
                instance_records,
                instances,
                base_policy,
                manager: RwLock::new(manager),
                instance_manager: RwLock::new(instance_manager),
                release_lock: Mutex::new(()),
                instance_exec_queue: tokio::sync::Mutex::new(()),
                sessions,
                closed: AtomicBool::new(false),
                events_tx,
                catchup_queue: Mutex::new(catchup_queue),
                instance_cancels: Arc::new(Mutex::new(BTreeMap::new())),
                scheduler_stop,
                scheduler_task: Mutex::new(None),
            }),
        })
    }

    pub fn role(&self) -> DesktopRole {
        self.inner.role
    }

    pub fn cards_root(&self) -> &Path {
        &self.inner.cards_root
    }

    pub(super) fn cards_snapshot(&self) -> Vec<DesktopCard> {
        self.inner
            .cards_registry
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(super) fn current_manager(&self) -> Option<RunManager> {
        self.inner
            .manager
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(super) fn current_instance_manager(&self) -> Option<RunManager> {
        self.inner
            .instance_manager
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(super) fn has_manager(&self) -> bool {
        self.inner
            .manager
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    pub fn card_entries(&self) -> Vec<(String, String)> {
        self.cards_snapshot()
            .into_iter()
            .map(|c| (c.id, c.path))
            .collect()
    }

    pub fn runs_root(&self) -> &Path {
        &self.inner.runs_root
    }

    pub fn bindings_path(&self) -> Option<std::path::PathBuf> {
        self.inner
            .bindings_path
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 进程内热重载 `runtime.json` 与 `bindings.json`（保留现有 RecordStore 排他锁、在途轮次与调度器，零停机切换）。
    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.inner.events_tx.subscribe()
    }

    /// 启动后台长期实例定时守护与重开自动补做协程（关窗 shutdown 时自动退出）。
    pub(super) fn find_card(&self, id: &str) -> Result<DesktopCard, ApiError> {
        if !safe_fs::is_valid_request_id(id) {
            return Err(api_error("input.invalid"));
        }
        self.inner
            .cards_registry
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| api_error("operation.denied"))
    }

    pub(super) fn emit_instance_updated(&self, card_id: &str, instance_id: &str, status: &str) {
        let _ = self.inner.events_tx.send(DesktopPushEvent {
            kind: "instance_updated".into(),
            card_id: card_id.to_owned(),
            request_id: instance_id.to_owned(),
            step_id: None,
            status: status.to_owned(),
        });
    }

    pub async fn request(&self, raw: Value) -> Result<Value, ApiError> {
        self.request_traced(raw, None).await
    }

    pub async fn request_traced(
        &self,
        raw: Value,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        if !actual::is_bounded_value(&raw) {
            return Err(api_error("input.invalid"));
        }
        let op = raw["op"].as_str().ok_or_else(|| api_error("input.invalid"))?;
        let common_ops = matches!(
            op,
            "catalog"
                | "start"
                | "read"
                | "cancel"
                | "instance_list"
                | "instance_create"
                | "instance_update_inputs"
                | "instance_update_trigger"
                | "instance_update_watchdog"
                | "instance_run_reflection"
                | "instance_delete"
                | "instance_toggle"
                | "instance_wake"
                | "instance_resolve_missed"
                | "instance_detail"
                | "steward_ask"
                | "steward_history"
                | "steward_confirm_proposal"
                | "steward_ack_briefing"
                | "fleet_overview"
                | "fleet_ask"
                | "steward_engine_get"
                | "steward_engine_save"
                | "steward_engine_test"
                | "usage_overview"
                | "budget_update"
                | "card_releases_list"
                | "card_hot_reload"
                | "card_rollback_release"
        );
        let allowed = match self.inner.role {
            DesktopRole::Author => common_ops || op == "inspect",
            DesktopRole::Runtime => common_ops,
        };
        if !allowed {
            return Err(api_error("operation.denied"));
        }
        let req: actual::DesktopRequest =
            serde_json::from_value(raw).map_err(|_| api_error("input.invalid"))?;
        match req {
            actual::DesktopRequest::Catalog {} => self.catalog().await,
            actual::DesktopRequest::Inspect { card_id } => self.inspect(&card_id).await,
            actual::DesktopRequest::Start {
                card_id,
                request_id,
                inputs,
            } => {
                let card = self.find_card(&card_id)?;
                self.start(&card, request_id, inputs).await
            }
            actual::DesktopRequest::Read {
                card_id,
                request_id,
            } => {
                let card = self.find_card(&card_id)?;
                self.read(&card, &request_id).await
            }
            actual::DesktopRequest::Cancel {
                card_id,
                request_id,
            } => {
                let card = self.find_card(&card_id)?;
                let accepted = self
                    .inner
                    .sessions
                    .cancel(&card.id, &request_id)
                    .map_err(api_error)?;
                Ok(json!({"accepted": accepted}))
            }
            actual::DesktopRequest::InstanceList {} => self.instance_list(),
            actual::DesktopRequest::InstanceCreate {
                card_id,
                name,
                trigger_kind,
                interval_secs,
                daily_time,
                tz_offset_mins,
                inputs,
                missed_ask_threshold,
                run_for_secs,
                max_rounds,
                on_complete_wake_instance_id,
                auto_wake_on_fresh_count,
            } => {
                self.instance_create(
                    &card_id,
                    &name,
                    &trigger_kind,
                    interval_secs,
                    daily_time.as_deref(),
                    tz_offset_mins,
                    inputs,
                    missed_ask_threshold,
                    run_for_secs,
                    max_rounds,
                    on_complete_wake_instance_id,
                    auto_wake_on_fresh_count,
                    trace.as_ref(),
                )
                .await
            }
            actual::DesktopRequest::InstanceUpdateInputs {
                instance_id,
                inputs,
            } => {
                self.instance_update_inputs(&instance_id, inputs, trace.as_ref())
                    .await
            }
            actual::DesktopRequest::InstanceToggle {
                instance_id,
                action,
            } => self.instance_toggle(&instance_id, &action),
            actual::DesktopRequest::InstanceWake {
                instance_id,
                reason,
            } => {
                let reason = reason.unwrap_or_else(|| "manual_wake".into());
                self.run_instance_round(&instance_id, &reason, None, now_epoch_secs(), trace)
                    .await
            }
            actual::DesktopRequest::InstanceResolveMissed {
                instance_id,
                decision,
            } => {
                self.instance_resolve_missed(&instance_id, &decision, trace)
                    .await
            }
            actual::DesktopRequest::InstanceDetail { instance_id } => {
                self.instance_detail(&instance_id, trace.as_ref())
            }
            actual::DesktopRequest::InstanceUpdateTrigger {
                instance_id,
                trigger_kind,
                interval_secs,
                daily_time,
                tz_offset_mins,
                run_for_secs,
                max_rounds,
                on_complete_wake_instance_id,
                auto_wake_on_fresh_count,
            } => self.instance_update_trigger(
                &instance_id,
                &trigger_kind,
                interval_secs,
                daily_time.as_deref(),
                tz_offset_mins,
                run_for_secs,
                max_rounds,
                on_complete_wake_instance_id,
                auto_wake_on_fresh_count,
            ),
            actual::DesktopRequest::InstanceUpdateWatchdog {
                instance_id,
                enabled,
                empty_output_streak_threshold,
                duration_spike_multiplier,
                reflect_every_n_rounds,
                run_for_secs,
                max_rounds,
                on_complete_wake_instance_id,
                auto_wake_on_fresh_count,
                daily_token_limit,
                daily_cost_limit_usd,
                budget_warn_pct,
                round_token_spike_limit,
                budget_pause_on_limit,
            } => self.instance_update_watchdog(
                &instance_id,
                enabled,
                empty_output_streak_threshold,
                duration_spike_multiplier,
                reflect_every_n_rounds,
                run_for_secs,
                max_rounds,
                on_complete_wake_instance_id,
                auto_wake_on_fresh_count,
                daily_token_limit,
                daily_cost_limit_usd,
                budget_warn_pct,
                round_token_spike_limit,
                budget_pause_on_limit,
            ),
            actual::DesktopRequest::InstanceRunReflection { instance_id } => {
                self.instance_run_reflection(&instance_id, trace.as_ref())
                    .await
            }
            actual::DesktopRequest::InstanceDelete { instance_id } => {
                self.instance_delete(&instance_id)
            }
            actual::DesktopRequest::UsageOverview {} => self.usage_overview(),
            actual::DesktopRequest::BudgetUpdate {
                scope,
                instance_id,
                daily_token_limit,
                daily_cost_limit_usd,
                warn_pct,
                round_token_spike_limit,
                pause_on_limit,
            } => self.budget_update(
                &scope,
                instance_id.as_deref(),
                daily_token_limit,
                daily_cost_limit_usd,
                warn_pct,
                round_token_spike_limit,
                pause_on_limit,
            ),
            actual::DesktopRequest::CardReleasesList { card_id } => {
                self.card_releases_list(card_id.as_deref())
            }
            actual::DesktopRequest::CardHotReload {} => self.card_hot_reload(),
            actual::DesktopRequest::CardRollbackRelease {
                card_id,
                target_rev,
                reason,
            } => self.card_rollback_release(&card_id, target_rev.as_deref(), reason.as_deref()),
            actual::DesktopRequest::StewardAsk {
                instance_id,
                message,
                confirm_policy,
            } => {
                self.steward_ask(&instance_id, &message, confirm_policy.as_deref(), trace)
                    .await
            }
            actual::DesktopRequest::StewardHistory { instance_id } => {
                self.steward_history(&instance_id)
            }
            actual::DesktopRequest::StewardConfirmProposal {
                scope,
                instance_id,
                proposal_id,
                decision,
            } => {
                self.steward_confirm_proposal(
                    &scope,
                    instance_id.as_deref(),
                    &proposal_id,
                    &decision,
                    trace,
                )
                .await
            }
            actual::DesktopRequest::StewardAckBriefing { instance_id } => {
                self.steward_ack_briefing(&instance_id)
            }
            actual::DesktopRequest::FleetOverview {} => self.fleet_overview(trace.as_ref()),
            actual::DesktopRequest::FleetAsk {
                message,
                confirm_policy,
            } => self.fleet_ask(&message, confirm_policy.as_deref(), trace).await,
            actual::DesktopRequest::StewardEngineGet {} => self.steward_engine_get(),
            actual::DesktopRequest::StewardEngineSave { config } => {
                self.steward_engine_save(&config)
            }
            actual::DesktopRequest::StewardEngineTest {} => self.steward_engine_test().await,
        }
    }

    pub(super) async fn catalog(&self) -> Result<Value, ApiError> {
        let cards_root = self.inner.cards_root.clone();
        let cards_snap = self.cards_snapshot();
        let cards: Vec<Value> = cards_snap
            .iter()
            .map(|c| {
                let pub_meta = actual::load_card_public_meta(&cards_root, &c.path);
                let ptr = actual::read_release_pointer(&cards_root, &c.id);
                let pending = actual::read_pending_release(&cards_root, &c.id);
                json!({
                    "id": c.id,
                    "title": c.title,
                    "digest": c.digest,
                    "inputs": c.inputs,
                    "outputs": c.outputs,
                    "summary": pub_meta["summary"],
                    "input_meta": pub_meta["input_meta"],
                    "default_preset_id": pub_meta["default_preset_id"],
                    "presets": pub_meta["presets"],
                    "attached_vaults": pub_meta["attached_vaults"],
                    "slots_public": pub_meta["slots_public"],
                    "release_rev": ptr.as_ref().map(|p| p.current_rev.clone()),
                    "canary_status": ptr.as_ref().map(|p| p.canary_status.clone()),
                    "has_pending_release": pending.is_some(),
                })
            })
            .collect();
        let entries = self.inner.sessions.list_entries();
        let mut runs = Vec::new();
        for (id, card_id) in entries {
            let status = match self.find_card(&card_id) {
                Ok(card) => self
                    .read(&card, &id)
                    .await
                    .map(|v| v["status"].clone())
                    .unwrap_or(json!("unknown")),
                Err(_) => json!("unknown"),
            };
            runs.push(json!({"card_id": card_id, "request_id": id, "status": status}));
        }
        Ok(json!({
            "role": self.inner.role.as_str(),
            "can_run": self.has_manager(),
            "cards": cards,
            "runs": runs
        }))
    }

    pub(super) async fn inspect(&self, card_id: &str) -> Result<Value, ApiError> {
        let card = self.find_card(card_id)?;
        let (store, path) = (self.inner.cards.clone(), card.path.clone());
        let value = tokio::task::spawn_blocking(move || store.inspect(&path, true))
            .await
            .map_err(|_| api_error("run.unavailable"))?;
        if value["validation"]["digest"] != card.digest {
            return Err(api_error("card.changed"));
        }
        Ok(value)
    }

    pub(super) async fn read(&self, card: &DesktopCard, id: &str) -> Result<Value, ApiError> {
        let spec = card_spec(card);
        let mgr = self.current_manager();
        let inst_mgr = self.current_instance_manager();
        self.inner
            .sessions
            .read(
                &spec,
                id,
                mgr.as_ref(),
                &self.inner.records,
                inst_mgr.as_ref(),
                Some(&self.inner.instance_records),
                |report, integrity| project_run_report(card, id, report, integrity),
            )
            .await
            .map_err(api_error)
    }

    pub(super) async fn start(
        &self,
        card: &DesktopCard,
        id: String,
        supplied: Map<String, Value>,
    ) -> Result<Value, ApiError> {
        let spec = card_spec(card);
        let mgr = self.current_manager();
        let events_tx = self.inner.events_tx.clone();
        let emit_event: Arc<dyn Fn(SessionPushEvent) + Send + Sync> = Arc::new(move |ev| {
            let _ = events_tx.send(DesktopPushEvent {
                kind: ev.kind,
                card_id: ev.card_id,
                request_id: ev.request_id,
                step_id: ev.step_id,
                status: ev.status,
            });
        });
        let run_id = id.clone();
        self.inner
            .sessions
            .start(
                &spec,
                id,
                supplied,
                &self.inner.cards,
                mgr.as_ref(),
                &self.inner.records,
                &self.inner.closed,
                |sup, contract| card.materialize(sup, contract, &card_rules::value_matches),
                |report, integrity| project_run_report(card, &run_id, report, integrity),
                emit_event,
            )
            .await
            .map_err(api_error)
    }

    pub async fn shutdown(&self) -> bool {
        self.inner.closed.store(true, Ordering::Release);
        let _ = self.inner.scheduler_stop.send(true);
        // 取消所有正在运行的长期实例轮次
        let active_cancels: Vec<_> = self
            .inner
            .instance_cancels
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .map(|(_, tx)| tx.clone())
            .collect();
        for tx in active_cancels {
            let _ = tx.send(true);
        }
        let sched = {
            self.inner
                .scheduler_task
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
        };
        if let Some(handle) = sched {
            let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;
        }
        let mgr = self.current_manager();
        let inst_mgr = self.current_instance_manager();
        let single_fut = self.inner.sessions.shutdown(mgr.as_ref());
        let inst_fut = async {
            match inst_mgr {
                Some(m) => {
                    m.notify_eof();
                    tokio::time::timeout(Duration::from_secs(7), m.shutdown())
                        .await
                        .unwrap_or(false)
                }
                None => true,
            }
        };
        let (single_clean, inst_clean) = tokio::join!(single_fut, inst_fut);
        single_clean && inst_clean
    }
}
