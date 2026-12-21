//! R4 运行实例与管家 · 连接入口：组合卡带校验(C1)、本机绑定(R1)、单轮引擎(R2)、保险库(R3a)、
//! 轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、实例管家(R4d)、单次运行会话(R4e)与实时事件流(B5)，
//! 提供单次运行委托 + 长期运行实例全生命周期（热更新、独立记忆、自动恢复、自然语言与异常管家）。

#[path = "../code/impl.rs"]
mod actual;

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

static INSTANCE_SEQ: AtomicU64 = AtomicU64::new(1);

fn card_spec(card: &DesktopCard) -> SessionCardSpec {
    SessionCardSpec {
        id: card.id.clone(),
        path: card.path.clone(),
        digest: card.digest.clone(),
    }
}

fn card_public_input_specs(card: &DesktopCard) -> Vec<PublicInputSpec> {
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
    inner: Arc<HostInner>,
}

struct HostInner {
    role: DesktopRole,
    config_path: PathBuf,
    cards_root: PathBuf,
    runs_root: PathBuf,
    inst_records_dir: PathBuf,
    cards_registry: RwLock<Vec<DesktopCard>>,
    bindings_path: RwLock<Option<PathBuf>>,
    cards: Arc<CardStore>,
    records: Arc<RecordStore>,
    instance_records: Arc<RecordStore>,
    instances: Arc<InstanceStore>,
    base_policy: BasePolicyBounds,
    manager: RwLock<Option<RunManager>>,
    instance_manager: RwLock<Option<RunManager>>,
    release_lock: Mutex<()>,
    instance_exec_queue: tokio::sync::Mutex<()>,
    sessions: SingleRunHub,
    closed: AtomicBool,
    events_tx: broadcast::Sender<DesktopPushEvent>,
    catchup_queue: Mutex<VecDeque<(String, String)>>,
    instance_cancels: Arc<Mutex<BTreeMap<String, (u64, watch::Sender<bool>)>>>,
    scheduler_stop: watch::Sender<bool>,
    scheduler_task: Mutex<Option<JoinHandle<()>>>,
}

/// 只有在收到显式 `true` 取消信号时才触发取消；若发送端正常 drop，永不误判为取消。
async fn wait_instance_cancel(mut rx: watch::Receiver<bool>) {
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
struct InstanceRunGuard {
    cancels: Arc<Mutex<BTreeMap<String, (u64, watch::Sender<bool>)>>>,
    instance_id: String,
    token: u64,
}

impl Drop for InstanceRunGuard {
    fn drop(&mut self) {
        let mut map = self.cancels.lock().unwrap_or_else(|e| e.into_inner());
        if map.get(&self.instance_id).is_some_and(|(t, _)| *t == self.token) {
            map.remove(&self.instance_id);
        }
    }
}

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

    fn cards_snapshot(&self) -> Vec<DesktopCard> {
        self.inner
            .cards_registry
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn current_manager(&self) -> Option<RunManager> {
        self.inner
            .manager
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn current_instance_manager(&self) -> Option<RunManager> {
        self.inner
            .instance_manager
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn has_manager(&self) -> bool {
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
    fn reload_cards_and_bindings_in_place(&self) -> Result<Vec<DesktopCard>, String> {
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
        let reloaded = actual::load_config_core(&self.inner.config_path, &inspect_fn, &deps)?;
        let new_bindings_path = reloaded
            .bindings
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let new_bindings = new_bindings_path
            .as_deref()
            .map(|p| Bindings::load_with_artifacts(p, &self.inner.cards_root, &self.inner.runs_root))
            .transpose()?;
        let new_inst_bindings = new_bindings_path
            .as_deref()
            .map(|p| Bindings::load_with_artifacts(p, &self.inner.cards_root, &self.inner.inst_records_dir))
            .transpose()?;

        let new_mgr = new_bindings.map(|b| {
            RunManager::new_persistent(self.inner.cards.clone(), b, self.inner.records.clone())
        });
        let new_inst_mgr = new_inst_bindings.map(|b| {
            RunManager::new_rolling_persistent(
                self.inner.cards.clone(),
                b,
                self.inner.instance_records.clone(),
                32,
            )
        });

        let new_cards = reloaded.cards;
        {
            *self.inner.cards_registry.write().unwrap_or_else(|e| e.into_inner()) = new_cards.clone();
            *self.inner.bindings_path.write().unwrap_or_else(|e| e.into_inner()) = new_bindings_path;
            *self.inner.manager.write().unwrap_or_else(|e| e.into_inner()) = new_mgr;
            *self.inner.instance_manager.write().unwrap_or_else(|e| e.into_inner()) = new_inst_mgr;
        }

        // 将所有受影响实例的 card_digest 原子同步到新版本，彻底消除 card.changed 中断
        if let Ok(all_insts) = self.inner.instances.load_all() {
            let now = now_epoch_secs();
            for inst in all_insts {
                if let Some(card) = new_cards.iter().find(|c| c.id == inst.card_id)
                    && card.digest != inst.card_digest
                {
                    let new_d = card.digest.clone();
                    let _ = self.inner.instances.update(&inst.id, |latest| {
                        latest.card_digest = new_d.clone();
                        latest.updated_at_epoch = now;
                    });
                }
            }
        }
        Ok(new_cards)
    }

    /// 检查并安全激活待生效的不可变版本槽（`pending_release.json`）；若指定卡带当前存在在途轮次，跳过等待下一轮次边界。
    pub fn promote_pending_and_reload_if_needed(
        &self,
        only_card_id: Option<&str>,
        allow_active_instance_id: Option<&str>,
        now_epoch: u64,
    ) -> Result<Value, String> {
        let _rel_guard = self.inner.release_lock.lock().unwrap_or_else(|e| e.into_inner());
        let pending_ids = actual::list_pending_release_card_ids(&self.inner.cards_root);
        let mut activated: Vec<Value> = Vec::new();
        let mut deferred: Vec<String> = Vec::new();

        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("卡带规则校验未通过：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算卡带摘要".to_owned())
        };

        for cid in pending_ids {
            if let Some(target) = only_card_id
                && cid != target
            {
                continue;
            }
            // 检查该卡带是否有其他在途运行实例，避免撕裂正在跑的轮次
            let busy_other = {
                let cancels = self.inner.instance_cancels.lock().unwrap_or_else(|e| e.into_inner());
                let active_ids: Vec<String> = cancels.keys().cloned().collect();
                drop(cancels);
                active_ids.into_iter().any(|aid| {
                    if allow_active_instance_id == Some(aid.as_str()) {
                        return false;
                    }
                    self.inner
                        .instances
                        .load(&aid)
                        .is_ok_and(|r| r.card_id == cid)
                })
            };
            if busy_other {
                deferred.push(cid);
                continue;
            }
            let Some(pending) = actual::read_pending_release(&self.inner.cards_root, &cid) else {
                continue;
            };
            let ptr = actual::activate_release_rev_on_disk(
                &self.inner.config_path,
                &self.inner.cards_root,
                &cid,
                &pending.target_rev,
                false,
                None,
                now_epoch,
                &validate_card_fn,
            )?;
            if let Ok(all_insts) = self.inner.instances.load_all() {
                for inst in all_insts.into_iter().filter(|i| i.card_id == cid) {
                    let _ = self.inner.instances.append_log(
                        &inst.id,
                        "release_activated",
                        &format!(
                            "热更新版本槽 {} 已无感激活（上一版本：{}，进入金丝雀验证）",
                            ptr.current_rev,
                            ptr.previous_rev.as_deref().unwrap_or("无")
                        ),
                    );
                    self.emit_instance_updated(&cid, &inst.id, "release_activated");
                }
            }
            activated.push(json!({
                "card_id": cid,
                "current_rev": ptr.current_rev,
                "previous_rev": ptr.previous_rev,
                "digest": ptr.digest,
                "canary_status": ptr.canary_status,
            }));
        }

        // 若有待激活版本落地，或外部离线改写了 runtime.json，同步热重载内存注册表与 Bindings
        let need_reload = !activated.is_empty() || only_card_id.is_none();
        let mut reloaded_cards = 0usize;
        if need_reload {
            let cards = self.reload_cards_and_bindings_in_place()?;
            reloaded_cards = cards.len();
        }
        Ok(json!({
            "ok": true,
            "activated": activated,
            "deferred": deferred,
            "reloaded_cards": reloaded_cards,
        }))
    }

    /// 供远程热发版通道（B6 `POST /api/deploy-release`）将文件包写入不可变版本槽，空闲时自动激活，忙时安全排队。
    pub fn deploy_release_bundle(
        &self,
        card_id: &str,
        files: &[(String, Vec<u8>)],
        view: Option<&Value>,
        note: Option<&str>,
        activate_if_idle: bool,
    ) -> Result<Value, String> {
        let now = now_epoch_secs();
        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("卡带规则校验未通过：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算卡带摘要".to_owned())
        };
        let pending = actual::stage_remote_bundle_release(
            &self.inner.cards_root,
            card_id,
            files,
            view,
            note,
            now,
            &validate_card_fn,
        )?;
        let promotion = if activate_if_idle {
            self.promote_pending_and_reload_if_needed(Some(card_id), None, now)
                .ok()
        } else {
            None
        };
        let activated_now = promotion
            .as_ref()
            .and_then(|p| p["activated"].as_array())
            .is_some_and(|a| !a.is_empty());
        Ok(json!({
            "ok": true,
            "card_id": card_id,
            "release_rev": pending.target_rev,
            "digest": pending.digest,
            "activated_now": activated_now,
            "pending_activation": !activated_now,
        }))
    }

    /// 回滚指定卡带到上一稳定版本（或显式目标版本），原子恢复文件与绑定并进程内热切换。
    fn rollback_card_release_internal(
        &self,
        card_id: &str,
        target_rev: Option<&str>,
        reason: Option<&str>,
        now_epoch: u64,
        is_auto: bool,
    ) -> Result<Value, String> {
        let _rel_guard = self.inner.release_lock.lock().unwrap_or_else(|e| e.into_inner());
        let ptr_now = actual::read_release_pointer(&self.inner.cards_root, card_id)
            .ok_or_else(|| format!("卡带 `{card_id}` 尚未建立版本槽记录，无法回滚"))?;
        let chosen_rev = target_rev
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| ptr_now.previous_rev.clone())
            .ok_or_else(|| format!("卡带 `{card_id}` 没有可回滚的上一版本"))?;
        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("回滚目标版本校验失败：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算回滚版本摘要".to_owned())
        };
        let reason_str = reason.unwrap_or(if is_auto {
            "新版本金丝雀轮次连续失败，自动回滚至上一稳定版本"
        } else {
            "操作者手动触发版本回滚"
        });
        let rolled = actual::activate_release_rev_on_disk(
            &self.inner.config_path,
            &self.inner.cards_root,
            card_id,
            &chosen_rev,
            true,
            Some(reason_str),
            now_epoch,
            &validate_card_fn,
        )?;
        self.reload_cards_and_bindings_in_place()?;

        if let Ok(all_insts) = self.inner.instances.load_all() {
            for inst in all_insts.into_iter().filter(|i| i.card_id == card_id) {
                let kind = if is_auto { "release_auto_rollback" } else { "release_manual_rollback" };
                let msg = format!(
                    "{}：已从 {} 回滚至 {}（原因：{}）",
                    if is_auto { "金丝雀自动回滚" } else { "版本手动回滚" },
                    ptr_now.current_rev,
                    rolled.current_rev,
                    reason_str
                );
                let _ = self.inner.instances.append_log(&inst.id, kind, &msg);
                let _ = self.inner.instances.update(&inst.id, |latest| {
                    latest.card_digest = rolled.digest.clone();
                    if is_auto {
                        latest.notice = Some(msg.clone());
                    }
                    latest.updated_at_epoch = now_epoch;
                });
                let briefing = json!({
                    "id": format!("brief-rb-{now_epoch}"),
                    "instance_id": inst.id,
                    "trigger": kind,
                    "severity": if is_auto { "critical" } else { "info" },
                    "summary": msg,
                    "recommended_action": "产线已自动恢复到上一稳定版本继续运行；请在作者设计台复现修复新版本后再重新发布。",
                    "created_at_epoch": now_epoch,
                    "acknowledged": false,
                });
                let _ = self.inner.instances.update_steward_state(&inst.id, |st| {
                    st.latest_briefing = Some(briefing.clone());
                    st.messages.push(json!({
                        "id": format!("msg-rb-{now_epoch}"),
                        "role": "assistant",
                        "kind": "briefing",
                        "timestamp_epoch": now_epoch,
                        "text": format!("【版本回滚通知】{msg}"),
                        "briefing": briefing,
                    }));
                });
                self.emit_instance_updated(card_id, &inst.id, "release_rolled_back");
            }
        }
        Ok(json!({
            "ok": true,
            "card_id": card_id,
            "from_rev": ptr_now.current_rev,
            "current_rev": rolled.current_rev,
            "digest": rolled.digest,
            "canary_status": rolled.canary_status,
            "reason": reason_str,
        }))
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.inner.events_tx.subscribe()
    }

    /// 启动后台长期实例定时守护与重开自动补做协程（关窗 shutdown 时自动退出）。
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

        // 2. 检查所有到点的活跃定时实例（先检查限时自动停机截止时间）
        if let Ok(all) = self.inner.instances.load_all() {
            for inst in all {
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

    fn find_card(&self, id: &str) -> Result<DesktopCard, ApiError> {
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

    fn emit_instance_updated(&self, card_id: &str, instance_id: &str, status: &str) {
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

    fn load_steward_engine(&self) -> StewardEngineConfig {
        self.inner
            .instances
            .read_steward_engine_raw()
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value::<StewardEngineConfig>(v).ok())
            .unwrap_or_default()
    }

    fn serialize_instance_view(&self, inst: &InstanceRecord) -> Value {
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

    fn instance_list(&self) -> Result<Value, ApiError> {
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
    async fn instance_create(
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

    async fn instance_update_inputs(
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

    fn instance_toggle(&self, instance_id: &str, action: &str) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        let inst = match action {
            "pause" => {
                // 先原子落盘 Paused，再向在途轮次广播取消，确保轮次收尾合并时绝不覆盖 Paused。
                let updated = self
                    .inner
                    .instances
                    .update(instance_id, |inst| {
                        inst.status = InstanceStatus::Paused;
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

    async fn instance_resolve_missed(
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

    fn instance_detail(&self, instance_id: &str, trace: Option<&TraceCollector>) -> Result<Value, ApiError> {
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
    fn instance_update_trigger(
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

    fn build_instance_public_view(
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

    async fn execute_approved_instance_action(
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

    async fn steward_ask(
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

    fn steward_history(&self, instance_id: &str) -> Result<Value, ApiError> {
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

    fn steward_ack_briefing(&self, instance_id: &str) -> Result<Value, ApiError> {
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

    fn build_fleet_public_view(&self) -> Result<(FleetPublicView, Vec<(String, instance_steward::StewardPublicView)>), ApiError> {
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

    fn fleet_overview(&self, _trace: Option<&TraceCollector>) -> Result<Value, ApiError> {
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

    async fn fleet_ask(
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

    async fn steward_confirm_proposal(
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

    fn steward_engine_get(&self) -> Result<Value, ApiError> {
        let engine = self.load_steward_engine();
        Ok(json!({
            "config": instance_steward::engine_public_view(&engine),
            "provider_presets": instance_steward::provider_presets_json(),
            "agent_drivers": instance_steward::probe_agent_drivers(),
        }))
    }

    fn steward_engine_save(&self, patch: &Value) -> Result<Value, ApiError> {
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

    async fn steward_engine_test(&self) -> Result<Value, ApiError> {
        let engine = self.load_steward_engine();
        let sandbox = self.inner.instances.steward_sandbox_dir();
        Ok(instance_steward::test_steward_engine(&engine, &sandbox).await)
    }

    async fn run_instance_round(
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

        // 轮次边界零停机热更新：在持有串行执行锁且本轮尚未启动任何子进程前，自动激活该卡带待生效的新版本槽
        if let Ok(pre_inst) = self.inner.instances.load(instance_id) {
            if actual::read_pending_release(&self.inner.cards_root, &pre_inst.card_id).is_some() {
                let _ = self.promote_pending_and_reload_if_needed(
                    Some(&pre_inst.card_id),
                    Some(instance_id),
                    now_epoch,
                );
            }
        }

        // 定时/自动触发前先检查是否已触及 100% 日预算红线：若开启超限软停，则自动暂停不继续烧耗
        if matches!(trigger_reason, "interval_trigger" | "daily_trigger" | "auto_catchup") {
            if let Ok(pre_inst) = self.inner.instances.load(instance_id) {
                let rollup = self.inner.instances.compute_usage_rollup(now_epoch);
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
                        latest.notice = Some(msg.into());
                        latest.updated_at_epoch = now_epoch;
                    }) {
                        let _ = self.inner.instances.append_log(instance_id, "budget_soft_paused", msg);
                        self.emit_instance_updated(&paused.card_id, &paused.id, "budget_paused");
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
                format!("{}-r{}-{}-{}", inst.id, round_no, now_epoch, seq)
            } else {
                format!("{}-r{}-try{}-{}-{}", inst.id, round_no, attempts_used, now_epoch, seq)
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
        drop(_run_guard);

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
                now_epoch,
            );
            if let Some(ref sp) = step_progress_summary {
                briefing.summary = format!("{sp}。{}", briefing.summary);
            }
            if let Ok(b_val) = serde_json::to_value(&briefing) {
                let _ = self.inner.instances.update_steward_state(instance_id, |st| {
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
            steward_diagnosis = Some(diag);
        }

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
                latest.trigger.last_run_at_epoch = Some(now_epoch);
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
                if let Some(rem) = latest.watchdog.max_rounds_remaining {
                    if rem <= 1 {
                        latest.watchdog.max_rounds_remaining = None;
                        quota_completed_reason = Some("已完成预定定量轮数目标，自动暂停归档。");
                    } else {
                        latest.watchdog.max_rounds_remaining = Some(rem - 1);
                    }
                }
                if let Some(stop_at) = latest.watchdog.auto_pause_at_epoch
                    && now_epoch >= stop_at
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
                        latest.status = InstanceStatus::NeedsAttention;
                        latest.notice = Some(msg);
                    } else if let Some(msg) = custom_notice {
                        latest.notice = Some(msg);
                    } else if hot_applied {
                        latest.notice = Some("热更新参数已在本轮自动生效并完成执行。".into());
                    } else {
                        latest.notice = Some(format!("最近一轮（{round_id_for_merge}）状态：{status_for_merge}"));
                    }
                }
                latest.updated_at_epoch = now_epoch;
            })
            .map_err(|_| api_error("run.unavailable"))?;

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
            timestamp_epoch: now_epoch,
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
        let mut budget_event_status: Option<&'static str> = None;
        let mut budget_alert_val: Option<Value> = None;
        if let Some(ref u) = usage_opt {
            let ledger_entry = UsageLedgerEntry {
                timestamp_epoch: now_epoch,
                instance_id: saved_inst.id.clone(),
                instance_name: saved_inst.name.clone(),
                card_id: card.id.clone(),
                round_id: round_id.clone(),
                source: "round".into(),
                input_tokens: u.input_tokens,
                output_tokens: u.output_tokens,
                total_tokens: u.total_tokens,
                image_count: u.image_count,
                audio_chars: u.audio_chars,
                est_cost_usd: u.est_cost_usd,
                calls: u.calls,
                provider: u.provider.clone(),
                model: u.model.clone(),
            };
            let _ = self.inner.instances.append_usage_entry(&ledger_entry);

            let rollup = self.inner.instances.compute_usage_rollup(now_epoch);
            let inst_u = rollup.by_instance.iter().find(|x| x.instance_id == saved_inst.id);

            // 1) 单轮 Token 飙升硬顶熔断告警
            if let Some(spike_lim) = saved_inst.watchdog.round_token_spike_limit.filter(|&l| l > 0)
                && u.total_tokens >= spike_lim
            {
                let msg = format!(
                    "单轮资源消耗异常飙升：本轮消耗 {} tokens（已达单轮阈值 {} tokens，估算 ${:.4}），请检查模型上下文或重试循环。",
                    u.total_tokens, spike_lim, u.est_cost_usd
                );
                let _ = self.inner.instances.append_log(instance_id, "budget_spike_alert", &msg);
                let b_val = json!({
                    "id": format!("brief-spike-{now_epoch}"),
                    "instance_id": saved_inst.id,
                    "trigger": "budget_spike",
                    "severity": "critical",
                    "summary": msg,
                    "recommended_action": "建议检查本轮输出日志与上游输入长度，避免下一轮继续异常消耗。",
                    "created_at_epoch": now_epoch,
                    "acknowledged": false,
                });
                let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                    st.latest_briefing = Some(b_val.clone());
                    st.messages.push(json!({
                        "id": format!("msg-spike-{now_epoch}"),
                        "role": "assistant",
                        "kind": "briefing",
                        "timestamp_epoch": now_epoch,
                        "text": format!("【单轮消耗熔断预警】{msg}"),
                        "briefing": b_val,
                    }));
                });
                let _ = self.inner.instances.update(instance_id, |latest| {
                    latest.notice = Some(msg.clone());
                    if latest.status == InstanceStatus::Active {
                        latest.status = InstanceStatus::NeedsAttention;
                    }
                    latest.updated_at_epoch = now_epoch;
                });
                budget_event_status = Some("budget_alert");
                budget_alert_val = Some(b_val);
            }

            // 2) 红线 100% 软停（本轮已经安全落盘，绝不腰斩产物，收官后自动切 Paused）
            let inst_critical = inst_u.is_some_and(|x| x.alert_level == "critical");
            let fleet_critical = rollup.fleet_alert_level == "critical";
            let should_soft_pause = (inst_critical && saved_inst.watchdog.budget_pause_on_limit)
                || (fleet_critical && rollup.fleet_budget.pause_all_on_limit);
            if should_soft_pause {
                let msg = if fleet_critical {
                    format!(
                        "全局单日资源预算已达红线（今日累计 {} tokens / ${:.4}，占比 {:.0}%），本轮安全落盘后已自动软停。",
                        rollup.today.total_tokens, rollup.today.est_cost_usd, rollup.fleet_pct_used
                    )
                } else {
                    let iu = inst_u.unwrap();
                    format!(
                        "本实例单日资源预算已达红线（今日累计 {} tokens / ${:.4}，占比 {:.0}%），本轮安全落盘后已自动软停。",
                        iu.today_tokens, iu.today_cost_usd, iu.pct_used
                    )
                };
                let _ = self.inner.instances.append_log(instance_id, "budget_soft_paused", &msg);
                let _ = self.inner.instances.update(instance_id, |latest| {
                    latest.status = InstanceStatus::Paused;
                    latest.notice = Some(msg.clone());
                    latest.updated_at_epoch = now_epoch;
                });
                let b_val = json!({
                    "id": format!("brief-budget-stop-{now_epoch}"),
                    "instance_id": saved_inst.id,
                    "trigger": "budget_soft_paused",
                    "severity": "critical",
                    "summary": msg,
                    "recommended_action": "如需今日继续跑，请在运行台调高单日预算阈值后再恢复实例。",
                    "created_at_epoch": now_epoch,
                    "acknowledged": false,
                });
                let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                    st.latest_briefing = Some(b_val.clone());
                    st.messages.push(json!({
                        "id": format!("msg-bstop-{now_epoch}"),
                        "role": "assistant",
                        "kind": "briefing",
                        "timestamp_epoch": now_epoch,
                        "text": format!("【预算红线软停】{msg}"),
                        "briefing": b_val,
                    }));
                });
                budget_event_status = Some("budget_paused");
                budget_alert_val = Some(b_val);
            } else {
                // 3) 黄线预警（同自然日仅推一次，绝不刷屏、绝不打断生产）
                let inst_warn = inst_u.is_some_and(|x| x.alert_level == "warn");
                let fleet_warn = rollup.fleet_alert_level == "warn";
                if inst_warn || fleet_warn {
                    let day_key = (now_epoch.saturating_add(8 * 3600)) / 86_400;
                    let last_warn_day = updated_mem
                        .as_ref()
                        .and_then(|m| m.facts.get("last_budget_warn_day"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    if day_key > last_warn_day {
                        let _ = self.inner.instances.update_memory_facts(instance_id, |facts| {
                            facts.insert("last_budget_warn_day".into(), json!(day_key));
                        });
                        let msg = if fleet_warn {
                            format!(
                                "全局单日资源消耗已达黄线预警（今日 {} tokens / ${:.4}，已用 {:.0}%，阈值 {}%），产线继续正常运行。",
                                rollup.today.total_tokens,
                                rollup.today.est_cost_usd,
                                rollup.fleet_pct_used,
                                rollup.fleet_budget.warn_pct
                            )
                        } else {
                            let iu = inst_u.unwrap();
                            format!(
                                "本实例单日资源消耗已达黄线预警（今日 {} tokens / ${:.4}，已用 {:.0}%，阈值 {}%），产线继续正常运行。",
                                iu.today_tokens, iu.today_cost_usd, iu.pct_used, iu.warn_pct
                            )
                        };
                        let _ = self.inner.instances.append_log(instance_id, "budget_warn", &msg);
                        let b_val = json!({
                            "id": format!("brief-budget-warn-{now_epoch}"),
                            "instance_id": saved_inst.id,
                            "trigger": "budget_warn",
                            "severity": "warning",
                            "summary": msg,
                            "recommended_action": "请关注今日剩余额度或适时调整预算阈值。",
                            "created_at_epoch": now_epoch,
                            "acknowledged": false,
                        });
                        let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                            st.latest_briefing = Some(b_val.clone());
                            st.messages.push(json!({
                                "id": format!("msg-bwarn-{now_epoch}"),
                                "role": "assistant",
                                "kind": "briefing",
                                "timestamp_epoch": now_epoch,
                                "text": format!("【预算黄线提醒】{msg}"),
                                "briefing": b_val,
                            }));
                        });
                        if budget_event_status.is_none() {
                            budget_event_status = Some("budget_warn");
                            budget_alert_val = Some(b_val);
                        }
                    }
                }
            }
        }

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
                let _ = actual::write_release_pointer(&self.inner.cards_root, &ptr);
                let _ = self.inner.instances.append_log(
                    instance_id,
                    "release_canary_passed",
                    &format!("新版本槽 {} 首轮运行成功，金丝雀转正为 healthy", ptr.current_rev),
                );
            } else if matches!(status.as_str(), "failed" | "unknown") && ptr.previous_rev.is_some() {
                ptr.canary_failures = ptr.canary_failures.saturating_add(1);
                let fatal_code = matches!(
                    raw_err_code.as_deref().unwrap_or(""),
                    "run.binding" | "run.denied" | "run.tool" | "card.changed" | "run.card_changed" | "run.arguments" | "run.inputs"
                );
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
                        now_epoch,
                        true,
                    ) {
                        canary_rollback_val = Some(rb);
                    }
                } else {
                    let _ = actual::write_release_pointer(&self.inner.cards_root, &ptr);
                }
            }
        }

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
                        now_epoch,
                        ai_note.as_deref(),
                    );
                    if let Ok(b_val) = serde_json::to_value(&briefing) {
                        let _ = self.inner.instances.update_steward_state(instance_id, |st| {
                            st.latest_briefing = Some(b_val.clone());
                            st.messages.push(json!({
                                "id": format!("msg-wd-{now_epoch}"),
                                "role": "assistant",
                                "kind": "briefing",
                                "timestamp_epoch": now_epoch,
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
            if now_epoch >= last_handoff_ep.saturating_add(1800) {
                let cards_root = self.inner.cards_root.clone();
                let card_rel = card.path.clone();
                let fresh_cnt = tokio::task::spawn_blocking(move || {
                    actual::probe_card_fresh_unbroadcast_count(&cards_root, &card_rel, now_epoch)
                })
                .await
                .ok()
                .flatten();
                if let Some(cnt) = fresh_cnt.filter(|&c| c >= min_fresh) {
                    let _ = self
                        .inner
                        .instances
                        .update_memory_facts(instance_id, |facts| {
                            facts.insert("last_auto_handoff_epoch".into(), json!(now_epoch));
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
                .run_reflection_core(instance_id, "scheduled_reflection", now_epoch, trace.as_ref())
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
    fn instance_update_watchdog(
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

    fn usage_overview(&self) -> Result<Value, ApiError> {
        let rollup = self.inner.instances.compute_usage_rollup(now_epoch_secs());
        Ok(json!({
            "ok": true,
            "usage": rollup,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn budget_update(
        &self,
        scope: &str,
        instance_id: Option<&str>,
        daily_token_limit: Option<u64>,
        daily_cost_limit_usd: Option<f64>,
        warn_pct: Option<u32>,
        round_token_spike_limit: Option<u64>,
        pause_on_limit: Option<bool>,
    ) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        match scope.trim() {
            "fleet" => {
                let mut cfg: FleetBudgetConfig = self.inner.instances.read_fleet_budget();
                if let Some(tl) = daily_token_limit {
                    cfg.daily_token_limit = if tl == 0 { None } else { Some(tl) };
                }
                if let Some(cl) = daily_cost_limit_usd
                    && cl.is_finite()
                {
                    cfg.daily_cost_limit_usd = if cl <= 0.0 { None } else { Some(cl) };
                }
                if let Some(wp) = warn_pct {
                    cfg.warn_pct = wp.clamp(10, 95);
                }
                if let Some(pl) = pause_on_limit {
                    cfg.pause_all_on_limit = pl;
                }
                cfg.updated_at_epoch = now;
                let saved = self
                    .inner
                    .instances
                    .save_fleet_budget(&cfg)
                    .map_err(|_| api_error("run.unavailable"))?;
                let rollup = self.inner.instances.compute_usage_rollup(now);
                Ok(json!({
                    "ok": true,
                    "scope": "fleet",
                    "fleet_budget": saved,
                    "usage": rollup,
                }))
            }
            "instance" => {
                let iid = instance_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| api_error("input.invalid"))?;
                let saved = self
                    .inner
                    .instances
                    .update(iid, |inst| {
                        if let Some(tl) = daily_token_limit {
                            inst.watchdog.daily_token_limit = if tl == 0 { None } else { Some(tl) };
                        }
                        if let Some(cl) = daily_cost_limit_usd
                            && cl.is_finite()
                        {
                            inst.watchdog.daily_cost_limit_usd = if cl <= 0.0 { None } else { Some(cl) };
                        }
                        if let Some(wp) = warn_pct {
                            inst.watchdog.budget_warn_pct = wp.clamp(10, 95);
                        }
                        if let Some(sp) = round_token_spike_limit {
                            inst.watchdog.round_token_spike_limit = if sp == 0 { None } else { Some(sp) };
                        }
                        if let Some(pl) = pause_on_limit {
                            inst.watchdog.budget_pause_on_limit = pl;
                        }
                        inst.updated_at_epoch = now;
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self.inner.instances.append_log(
                    iid,
                    "budget_updated",
                    &format!(
                        "更新资源预算阈值：日 Token 上限 {} · 日费用上限 {} · 黄线 {}% · 单轮熔断 {} · 超限软停 {}",
                        saved
                            .watchdog
                            .daily_token_limit
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "不限".into()),
                        saved
                            .watchdog
                            .daily_cost_limit_usd
                            .map(|v| format!("${v:.2}"))
                            .unwrap_or_else(|| "不限".into()),
                        saved.watchdog.budget_warn_pct,
                        saved
                            .watchdog
                            .round_token_spike_limit
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "不限".into()),
                        if saved.watchdog.budget_pause_on_limit { "开启" } else { "关闭" },
                    ),
                );
                self.emit_instance_updated(&saved.card_id, &saved.id, "budget_updated");
                let rollup = self.inner.instances.compute_usage_rollup(now);
                Ok(json!({
                    "ok": true,
                    "scope": "instance",
                    "instance": self.serialize_instance_view(&saved),
                    "usage": rollup,
                }))
            }
            _ => Err(api_error("input.invalid")),
        }
    }

    fn card_releases_list(&self, card_id: Option<&str>) -> Result<Value, ApiError> {
        let cards = self.cards_snapshot();
        Ok(actual::list_card_releases(&self.inner.cards_root, &cards, card_id))
    }

    fn card_hot_reload(&self) -> Result<Value, ApiError> {
        match self.promote_pending_and_reload_if_needed(None, None, now_epoch_secs()) {
            Ok(v) => Ok(v),
            Err(msg) => Ok(json!({ "ok": false, "error": msg })),
        }
    }

    fn card_rollback_release(
        &self,
        card_id: &str,
        target_rev: Option<&str>,
        reason: Option<&str>,
    ) -> Result<Value, ApiError> {
        if !safe_fs::is_valid_request_id(card_id) {
            return Err(api_error("input.invalid"));
        }
        // 若该卡带正在执行轮次，拒绝原地回滚避免撕裂在途子进程
        let busy = {
            let cancels = self.inner.instance_cancels.lock().unwrap_or_else(|e| e.into_inner());
            let ids: Vec<String> = cancels.keys().cloned().collect();
            drop(cancels);
            ids.into_iter().any(|aid| {
                self.inner
                    .instances
                    .load(&aid)
                    .is_ok_and(|r| r.card_id == card_id)
            })
        };
        if busy {
            return Ok(json!({
                "ok": false,
                "error": format!("卡带 `{card_id}` 当前有正在执行的轮次，请等待本轮结束后再触发回滚。")
            }));
        }
        match self.rollback_card_release_internal(card_id, target_rev, reason, now_epoch_secs(), false) {
            Ok(v) => Ok(v),
            Err(msg) => Ok(json!({ "ok": false, "error": msg })),
        }
    }

    async fn run_reflection_core(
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

    async fn instance_run_reflection(
        &self,
        instance_id: &str,
        trace: Option<&TraceCollector>,
    ) -> Result<Value, ApiError> {
        self.run_reflection_core(instance_id, "manual_reflection", now_epoch_secs(), trace)
            .await
    }

    fn instance_delete(&self, instance_id: &str) -> Result<Value, ApiError> {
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

    async fn catalog(&self) -> Result<Value, ApiError> {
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

    async fn inspect(&self, card_id: &str) -> Result<Value, ApiError> {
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

    async fn read(&self, card: &DesktopCard, id: &str) -> Result<Value, ApiError> {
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

    async fn start(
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
