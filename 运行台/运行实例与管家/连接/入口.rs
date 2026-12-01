//! R4 运行实例与管家 · 连接入口：组合卡带校验(C1)、本机绑定(R1)、单轮引擎(R2)、保险库(R3a)、
//! 轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、实例管家(R4d)与实时事件流(B5)，
//! 提供单次运行 + 长期运行实例全生命周期（热更新、独立记忆、自动恢复、自然语言与异常管家）。

#[path = "../代码/实际.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    card_rules::{self, CardStore},
    instance_policy::{self, BasePolicyBounds, PolicyOverrides},
    instance_scheduler::{self, RecoveryDecision},
    instance_steward::{self, StewardAction},
    instance_store::{
        InstanceRecord, InstanceStatus, InstanceStore, MemoryRoundEntry, PolicyOverrideSnap,
        TriggerKind, TriggerSpec, now_epoch_secs,
    },
    records_vault::RecordStore,
    run_engine::RunManager,
    safe_fs, strict_json,
    telemetry::{RunEvent, TraceCollector},
};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Notify, broadcast, watch},
    task::JoinHandle,
};

pub use actual::{
    ApiError, DesktopCard, DesktopConfig, DesktopInput, DesktopOutput, DesktopPushEvent,
    DesktopRole, api_error, project_run_report,
};

const CODE_PATH: &str = "运行台/运行实例与管家/代码/实际.rs";
static INSTANCE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct DesktopHost {
    inner: Arc<HostInner>,
}

struct HostInner {
    role: DesktopRole,
    config: DesktopConfig,
    cards: Arc<CardStore>,
    records: Arc<RecordStore>,
    instances: Arc<InstanceStore>,
    base_policy: BasePolicyBounds,
    manager: Option<RunManager>,
    entries: Mutex<BTreeMap<String, Arc<RunEntry>>>,
    admission: tokio::sync::Mutex<()>,
    closed: AtomicBool,
    events_tx: broadcast::Sender<DesktopPushEvent>,
    catchup_queue: Mutex<VecDeque<(String, String)>>,
    scheduler_stop: watch::Sender<bool>,
    scheduler_task: Mutex<Option<JoinHandle<()>>>,
}

struct RunEntry {
    card_id: String,
    inputs: Option<Map<String, Value>>,
    cancel: Option<watch::Sender<bool>>,
    result: Mutex<Option<Value>>,
    owner: Mutex<Option<JoinHandle<()>>>,
    wakeup: Arc<Notify>,
}

async fn wait_cancelled(receiver: Option<watch::Receiver<bool>>) {
    if let Some(mut rx) = receiver {
        while !*rx.borrow_and_update() {
            if rx.changed().await.is_err() {
                return;
            }
        }
    } else {
        std::future::pending::<()>().await;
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
        let bindings = config
            .bindings
            .as_str()
            .map(|p| Bindings::load_with_artifacts(Path::new(p), &config.cards_root, &config.runs_root))
            .transpose()?;
        let records = Arc::new(RecordStore::open(&config.runs_root)?);
        let instances = Arc::new(InstanceStore::open(&config.runs_root)?);
        let manager = bindings.map(|b| RunManager::new_persistent(cards.clone(), b, records.clone()));
        let entries = records
            .reports()
            .into_iter()
            .filter_map(|(id, report)| {
                let card = config.cards.iter().find(|c| report["card_digest"] == c.digest)?;
                Some((
                    id,
                    Arc::new(RunEntry {
                        card_id: card.id.clone(),
                        inputs: None,
                        cancel: None,
                        result: Mutex::new(None),
                        owner: Mutex::new(None),
                        wakeup: Arc::new(Notify::new()),
                    }),
                ))
            })
            .collect();

        let base_policy = BasePolicyBounds::default();
        let mut catchup_queue = VecDeque::new();

        // 重开 CF 时自动评估所有已存长期实例（I-037 / I-038：自动恢复、单次漏跑补做并提醒、连续多次漏跑待确认、unknown 绝不盲目重放）
        if let Ok(saved_instances) = instances.load_all() {
            for mut inst in saved_instances {
                let Some(card) = config.cards.iter().find(|c| c.id == inst.card_id && c.digest == inst.card_digest) else {
                    continue;
                };
                let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
                let overrides = PolicyOverrides {
                    max_auto_retries: inst.policy_overrides.max_auto_retries,
                    missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,
                    memory_max_entries: inst.policy_overrides.memory_max_entries,
                };
                let Ok(eff_policy) = instance_policy::resolve_policy(
                    &base_policy,
                    &overrides,
                    manager.is_some(),
                    &open_keys,
                    trace,
                ) else {
                    continue;
                };
                match instance_scheduler::evaluate_recovery(&inst, &eff_policy, now_epoch, trace) {
                    RecoveryDecision::KeepPaused | RecoveryDecision::ReadyManual => {}
                    RecoveryDecision::HoldUnknownSideEffect { message } => {
                        inst.status = InstanceStatus::NeedsAttention;
                        inst.notice = Some(message.clone());
                        inst.updated_at_epoch = now_epoch;
                        let _ = instances.save(&inst);
                        let _ = instances.append_log(&inst.id, "recovery_hold_unknown", &message);
                    }
                    RecoveryDecision::ResumeSchedule { next_due_epoch } => {
                        inst.status = InstanceStatus::Active;
                        inst.trigger.next_due_epoch = Some(next_due_epoch);
                        inst.notice = Some("重新打开 CF 后已自动恢复定时守护。".into());
                        inst.updated_at_epoch = now_epoch;
                        let _ = instances.save(&inst);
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
                        let _ = instances.save(&inst);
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
                        let _ = instances.save(&inst);
                        let _ = instances.append_log(&inst.id, "recovery_ask_user", &prompt);
                    }
                }
            }
        }

        let (events_tx, _) = broadcast::channel(256);
        let (scheduler_stop, _) = watch::channel(false);
        Ok(Self {
            inner: Arc::new(HostInner {
                role,
                config,
                cards,
                records,
                instances,
                base_policy,
                manager,
                entries: Mutex::new(entries),
                admission: tokio::sync::Mutex::new(()),
                closed: AtomicBool::new(false),
                events_tx,
                catchup_queue: Mutex::new(catchup_queue),
                scheduler_stop,
                scheduler_task: Mutex::new(None),
            }),
        })
    }

    pub fn role(&self) -> DesktopRole {
        self.inner.role
    }

    pub fn cards_root(&self) -> &Path {
        &self.inner.config.cards_root
    }

    pub fn runs_root(&self) -> &Path {
        &self.inner.config.runs_root
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.inner.events_tx.subscribe()
    }

    /// 启动后台长期实例定时守护与重开自动补做协程（关窗 shutdown 时自动退出）。
    pub fn start_scheduler(&self) {
        let mut slot = self.inner.scheduler_task.lock().unwrap();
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
        if self.inner.closed.load(Ordering::Acquire) || self.inner.manager.is_none() {
            return 0;
        }
        let mut executed = 0usize;
        // 1. 先处理单次漏跑自动补做队列
        loop {
            let next_item = { self.inner.catchup_queue.lock().unwrap().pop_front() };
            let Some((inst_id, reminder)) = next_item else {
                break;
            };
            if self
                .run_instance_round(&inst_id, "auto_catchup", Some(reminder), now_epoch, trace.clone())
                .await
                .is_ok()
            {
                executed += 1;
            }
        }

        // 2. 检查所有到点的活跃定时实例
        if let Ok(all) = self.inner.instances.load_all() {
            for inst in all {
                let due = instance_scheduler::is_interval_due(
                    inst.status == InstanceStatus::Active,
                    inst.trigger.kind == TriggerKind::Interval,
                    inst.trigger.next_due_epoch,
                    now_epoch,
                );
                if due {
                    if self
                        .run_instance_round(&inst.id, "interval_trigger", None, now_epoch, trace.clone())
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

    fn find_card(&self, id: &str) -> Result<&DesktopCard, ApiError> {
        if !safe_fs::is_valid_request_id(id) {
            return Err(api_error("input.invalid"));
        }
        self.inner
            .config
            .cards
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| api_error("operation.denied"))
    }

    fn find_entry(&self, card: &DesktopCard, id: &str) -> Result<Arc<RunEntry>, ApiError> {
        if !safe_fs::is_valid_request_id(id) {
            return Err(api_error("input.invalid"));
        }
        let entry = self
            .inner
            .entries
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| api_error("run.unavailable"))?;
        if entry.card_id != card.id {
            return Err(api_error("operation.denied"));
        }
        Ok(entry)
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
                | "instance_toggle"
                | "instance_wake"
                | "instance_resolve_missed"
                | "instance_detail"
                | "steward_ask"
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
            } => self.start(self.find_card(&card_id)?, request_id, inputs).await,
            actual::DesktopRequest::Read {
                card_id,
                request_id,
            } => self.read(self.find_card(&card_id)?, &request_id).await,
            actual::DesktopRequest::Cancel {
                card_id,
                request_id,
            } => {
                let entry = self.find_entry(self.find_card(&card_id)?, &request_id)?;
                let accepted = entry.cancel.as_ref().is_some_and(|tx| tx.send(true).is_ok());
                Ok(json!({"accepted": accepted}))
            }
            actual::DesktopRequest::InstanceList {} => self.instance_list(),
            actual::DesktopRequest::InstanceCreate {
                card_id,
                name,
                trigger_kind,
                interval_secs,
                inputs,
                missed_ask_threshold,
            } => {
                self.instance_create(
                    &card_id,
                    &name,
                    &trigger_kind,
                    interval_secs,
                    inputs,
                    missed_ask_threshold,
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
            actual::DesktopRequest::StewardAsk {
                instance_id,
                message,
            } => self.steward_ask(&instance_id, &message, trace).await,
        }
    }

    fn serialize_instance_view(&self, inst: &InstanceRecord) -> Value {
        let mem_count = self
            .inner
            .instances
            .read_memory(&inst.id)
            .map(|m| m.rounds.len())
            .unwrap_or(0);
        json!({
            "id": inst.id,
            "name": inst.name,
            "card_id": inst.card_id,
            "status": inst.status,
            "trigger": inst.trigger,
            "active_inputs": inst.active_inputs,
            "pending_inputs": inst.pending_inputs,
            "has_pending_hot_update": inst.pending_inputs.is_some(),
            "missed_pending_count": inst.missed_pending_count,
            "total_rounds": inst.total_rounds,
            "last_round_id": inst.last_round_id,
            "last_round_status": inst.last_round_status,
            "memory_count": mem_count,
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
        let items: Vec<Value> = all
            .iter()
            .filter(|inst| self.inner.config.cards.iter().any(|c| c.id == inst.card_id))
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
        supplied: Map<String, Value>,
        missed_ask_threshold: Option<u32>,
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
            self.inner.manager.is_some(),
            &open_keys,
            trace,
        )
        .map_err(|_| api_error("input.invalid"))?;

        let now = now_epoch_secs();
        let trigger = match trigger_kind {
            "manual" => TriggerSpec {
                kind: TriggerKind::Manual,
                interval_secs: None,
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
                    last_run_at_epoch: None,
                    next_due_epoch: Some(instance_scheduler::compute_next_due_after(now, secs)),
                }
            }
            _ => return Err(api_error("input.invalid")),
        };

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
        let mut inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let now = now_epoch_secs();
        match action {
            "pause" => {
                inst.status = InstanceStatus::Paused;
                inst.notice = Some("实例已手动暂停，重开 CF 后也将保持暂停。".into());
                inst.updated_at_epoch = now;
                self.inner
                    .instances
                    .save(&inst)
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self.inner.instances.append_log(instance_id, "paused", "用户手动暂停实例");
            }
            "resume" => {
                inst.status = InstanceStatus::Active;
                inst.missed_pending_count = 0;
                if inst.trigger.kind == TriggerKind::Interval {
                    let secs = inst.trigger.interval_secs.unwrap_or(60);
                    inst.trigger.next_due_epoch =
                        Some(instance_scheduler::compute_next_due_after(now, secs));
                }
                inst.notice = Some("实例已恢复守护。".into());
                inst.updated_at_epoch = now;
                self.inner
                    .instances
                    .save(&inst)
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self.inner.instances.append_log(instance_id, "resumed", "用户手动恢复实例");
            }
            _ => return Err(api_error("input.invalid")),
        }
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
            self.inner.manager.is_some(),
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
        Ok(json!({
            "instance": self.serialize_instance_view(&inst),
            "policy": eff_policy,
            "memory": memory,
            "logs": logs,
        }))
    }

    async fn steward_ask(
        &self,
        instance_id: &str,
        message: &str,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        let trimmed = message.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 2000 {
            return Err(api_error("input.invalid"));
        }
        let inst = self
            .inner
            .instances
            .load(instance_id)
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?.clone();
        let open_keys: Vec<String> = card.inputs.iter().map(|i| i.key.clone()).collect();
        let overrides = PolicyOverrides {
            max_auto_retries: inst.policy_overrides.max_auto_retries,
            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,
            memory_max_entries: inst.policy_overrides.memory_max_entries,
        };
        let eff_policy = instance_policy::resolve_policy(
            &self.inner.base_policy,
            &overrides,
            self.inner.manager.is_some(),
            &open_keys,
            trace.as_ref(),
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

        let public_view = instance_steward::build_public_view(
            &inst,
            &eff_policy,
            &open_keys,
            &memory,
            &logs,
            None,
        );
        let (reply, approved_action) =
            instance_steward::handle_natural_language(&public_view, trimmed, trace.as_ref())
                .await
                .map_err(|_| api_error("run.unavailable"))?;

        if let Some(action) = approved_action {
            match action {
                StewardAction::PauseInstance => {
                    let _ = self.instance_toggle(instance_id, "pause")?;
                }
                StewardAction::ResumeInstance => {
                    let _ = self.instance_toggle(instance_id, "resume")?;
                }
                StewardAction::StagePublicHotUpdate { updates } => {
                    let _ = self
                        .instance_update_inputs(instance_id, updates, trace.as_ref())
                        .await?;
                }
                StewardAction::WakeRound => {
                    let _ = self
                        .run_instance_round(
                            instance_id,
                            "steward_wake",
                            None,
                            now_epoch_secs(),
                            trace.clone(),
                        )
                        .await?;
                }
                StewardAction::ResolveMissedCatchUp => {
                    let _ = self
                        .instance_resolve_missed(instance_id, "catch_up_once", trace.clone())
                        .await?;
                }
                StewardAction::ResolveMissedSkip => {
                    let _ = self
                        .instance_resolve_missed(instance_id, "skip_to_next", trace.clone())
                        .await?;
                }
                StewardAction::InspectPublicStatus
                | StewardAction::LimitedFallback { .. }
                | StewardAction::SearchWebMaterial { .. }
                | StewardAction::RefuseForbidden { .. } => {}
            }
        }

        let log_kind = if reply.boundary_denied {
            "steward_denied"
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
            "reply": reply,
            "instance": self.serialize_instance_view(&latest),
        }))
    }

    async fn run_instance_round(
        &self,
        instance_id: &str,
        trigger_reason: &str,
        custom_notice: Option<String>,
        now_epoch: u64,
        trace: Option<TraceCollector>,
    ) -> Result<Value, ApiError> {
        let manager = self
            .inner
            .manager
            .as_ref()
            .ok_or_else(|| api_error("run.denied"))?
            .clone();
        let (mut inst, active_inputs, hot_applied) = self
            .inner
            .instances
            .commit_inputs_for_round(instance_id, trace.as_ref())
            .map_err(|_| api_error("run.unavailable"))?;
        let card = self.find_card(&inst.card_id)?.clone();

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

        for attempt in 0..max_attempts {
            attempts_used = attempt + 1;
            let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);
            round_id = if attempt == 0 {
                format!("{}-r{}-{}", inst.id, round_no, seq)
            } else {
                format!("{}-r{}-try{}-{}", inst.id, round_no, attempts_used, seq)
            };
            let _ = self.inner.instances.append_log(
                instance_id,
                if attempt == 0 { "round_started" } else { "round_auto_retry" },
                &format!(
                    "触发第 {} 轮执行（第 {} 次尝试，原因：{trigger_reason}，单号：{round_id}）",
                    round_no, attempts_used
                ),
            );
            let result = manager
                .call_traced(
                    round_id.clone(),
                    card.path.clone(),
                    active_inputs.clone(),
                    Some(card.digest.clone()),
                    std::future::pending(),
                    trace.clone(),
                )
                .await
                .map_err(|_| api_error("run.unavailable"))?;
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

        let integrity = if report.get("record_path").is_some() {
            "verified"
        } else {
            "not_recorded"
        };
        let projected = project_run_report(&card, &round_id, &report, integrity);

        inst.total_rounds += 1;
        inst.last_round_id = Some(round_id.clone());
        inst.last_round_status = Some(status.clone());
        inst.trigger.last_run_at_epoch = Some(now_epoch);
        if inst.trigger.kind == TriggerKind::Interval {
            let secs = inst.trigger.interval_secs.unwrap_or(60);
            inst.trigger.next_due_epoch =
                Some(instance_scheduler::compute_next_due_after(now_epoch, secs));
        }

        let mut steward_diagnosis = None;
        if status == "unknown" || status == "failed" {
            let err_code = if status == "unknown" {
                "unknown"
            } else {
                report["error"]["code"].as_str().unwrap_or("run.failed")
            };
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
            let view = instance_steward::build_public_view(
                &inst,
                &eff_policy,
                &open_keys,
                &mem_snap,
                &log_snap,
                None,
            );
            let diag = instance_steward::diagnose_failure(&view, err_code, trace.as_ref());
            inst.status = InstanceStatus::NeedsAttention;
            inst.notice = Some(format!("{} {}", diag.summary, diag.recommended_action));
            let _ = self.inner.instances.append_log(
                instance_id,
                "steward_diagnosis",
                &diag.summary,
            );
            steward_diagnosis = Some(diag);
        } else if let Some(msg) = custom_notice {
            inst.notice = Some(msg);
        } else if hot_applied {
            inst.notice = Some("热更新参数已在本轮自动生效并完成执行。".into());
        } else {
            inst.notice = Some(format!("最近一轮（{round_id}）状态：{status}"));
        }
        inst.updated_at_epoch = now_epoch;
        self.inner
            .instances
            .save(&inst)
            .map_err(|_| api_error("run.unavailable"))?;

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
                None
            },
        };
        let _ = self.inner.instances.append_memory_round(
            instance_id,
            mem_entry,
            eff_policy.memory_max_entries,
            trace.as_ref(),
        );
        let _ = self.inner.instances.append_log(
            instance_id,
            "round_finished",
            &format!("第 {} 轮结束（单号：{round_id}，状态：{status}，尝试 {attempts_used} 次）", inst.total_rounds),
        );

        // 也把记录登记到单次记录视图表里，方便按 request_id 统一查看
        self.inner.entries.lock().unwrap().insert(
            round_id.clone(),
            Arc::new(RunEntry {
                card_id: card.id.clone(),
                inputs: None,
                cancel: None,
                result: Mutex::new(Some(report)),
                owner: Mutex::new(None),
                wakeup: Arc::new(Notify::new()),
            }),
        );
        self.emit_instance_updated(&card.id, &inst.id, &status);

        Ok(json!({
            "instance": self.serialize_instance_view(&inst),
            "round": projected,
            "hot_update_applied": hot_applied,
            "attempts": attempts_used,
            "steward_diagnosis": steward_diagnosis,
        }))
    }

    async fn catalog(&self) -> Result<Value, ApiError> {
        let cards: Vec<Value> = self
            .inner
            .config
            .cards
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "title": c.title,
                    "digest": c.digest,
                    "inputs": c.inputs,
                    "outputs": c.outputs,
                })
            })
            .collect();
        let entries: Vec<_> = self
            .inner
            .entries
            .lock()
            .unwrap()
            .iter()
            .map(|(id, e)| (id.clone(), e.card_id.clone()))
            .collect();
        let mut runs = Vec::new();
        for (id, card_id) in entries {
            let status = self
                .read(self.find_card(&card_id)?, &id)
                .await
                .map(|v| v["status"].clone())
                .unwrap_or(json!("unknown"));
            runs.push(json!({"card_id": card_id, "request_id": id, "status": status}));
        }
        Ok(json!({
            "role": self.inner.role.as_str(),
            "can_run": self.inner.manager.is_some(),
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
        self.find_entry(card, id)?;
        let live = self.inner.manager.as_ref().and_then(|m| m.snapshot(id));
        let (records, owned_id, snapshot) = (self.inner.records.clone(), id.to_owned(), live.clone());
        let value = tokio::task::spawn_blocking(move || records.read(&owned_id, snapshot))
            .await
            .map_err(|_| api_error("record.integrity"))?;
        if let Some(report) = value.pointer("/record/payload/result") {
            if report["card_digest"] != card.digest || report["request_id"] != id {
                return Err(api_error("record.integrity"));
            }
            return Ok(project_run_report(
                card,
                id,
                report,
                value["integrity"].as_str().unwrap_or("interrupted"),
            ));
        }
        if value["error"]["code"] == "record.not_found" {
            if let Some(live) = live.filter(|_| !self.inner.records.reports().contains_key(id)) {
                return Ok(project_run_report(card, id, &live, "pending"));
            }
            return Err(api_error("run.unavailable"));
        }
        Err(api_error("record.integrity"))
    }

    async fn start(
        &self,
        card: &DesktopCard,
        id: String,
        supplied: Map<String, Value>,
    ) -> Result<Value, ApiError> {
        if !safe_fs::is_valid_request_id(&id) {
            return Err(api_error("input.invalid"));
        }
        let manager = self
            .inner
            .manager
            .as_ref()
            .ok_or_else(|| api_error("run.denied"))?;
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

        let _admission = self.inner.admission.lock().await;
        if self.inner.closed.load(Ordering::Acquire) {
            return Err(api_error("run.unavailable"));
        }
        let previous = self.inner.entries.lock().unwrap().get(&id).cloned();
        if let Some(entry) = previous {
            if entry.card_id != card.id || entry.inputs.as_ref().is_some_and(|old| old != &inputs) {
                return Err(api_error("run.conflict"));
            }
            let result = manager
                .call_pinned(
                    id.clone(),
                    card.path.clone(),
                    inputs,
                    card.digest.clone(),
                    wait_cancelled(entry.cancel.as_ref().map(watch::Sender::subscribe)),
                )
                .await
                .map_err(|_| api_error("run.unavailable"))?;
            let report = result
                .structured_content
                .ok_or_else(|| api_error("run.unavailable"))?;
            if report["status"] == "rejected" {
                return Err(api_error(report["error"]["code"].as_str().unwrap_or("")));
            }
            return self.read(card, &id).await;
        }

        let (cancel, receiver) = watch::channel(false);
        let wakeup = Arc::new(Notify::new());
        let entry = Arc::new(RunEntry {
            card_id: card.id.clone(),
            inputs: Some(inputs.clone()),
            cancel: Some(cancel),
            result: Mutex::new(None),
            owner: Mutex::new(None),
            wakeup: wakeup.clone(),
        });
        self.inner
            .entries
            .lock()
            .unwrap()
            .insert(id.clone(), entry.clone());

        let trace = TraceCollector::new(format!("desktop-{}", id));
        trace.enter("R4", CODE_PATH, json!({"card_id": card.id, "request_id": id}));
        let mut rx_bus = trace.subscribe();
        let events_tx = self.inner.events_tx.clone();
        let forward_wakeup = wakeup.clone();
        let forward_card_id = card.id.clone();
        let forwarder = tokio::spawn(async move {
            while let Ok(ev) = rx_bus.recv().await {
                match ev {
                    RunEvent::RoomExited { ref room_id, .. } if room_id == "R2a" => {
                        forward_wakeup.notify_waiters();
                    }
                    RunEvent::StepStatusChanged {
                        request_id,
                        step_id,
                        status,
                    } => {
                        let _ = events_tx.send(DesktopPushEvent {
                            kind: "step".into(),
                            card_id: forward_card_id.clone(),
                            request_id,
                            step_id: Some(step_id),
                            status,
                        });
                        forward_wakeup.notify_waiters();
                    }
                    RunEvent::RunSettled { request_id, status } => {
                        let _ = events_tx.send(DesktopPushEvent {
                            kind: "settled".into(),
                            card_id: forward_card_id.clone(),
                            request_id,
                            step_id: None,
                            status,
                        });
                        forward_wakeup.notify_waiters();
                    }
                    _ => {}
                }
            }
        });

        let (inner, running, run_id, card_path, digest, mgr) = (
            self.inner.clone(),
            entry.clone(),
            id.clone(),
            card.path.clone(),
            card.digest.clone(),
            manager.clone(),
        );
        let owner = tokio::spawn(async move {
            let report = mgr
                .call_traced(
                    run_id.clone(),
                    card_path,
                    inputs,
                    Some(digest),
                    wait_cancelled(Some(receiver)),
                    Some(trace.clone()),
                )
                .await
                .ok()
                .and_then(|r| r.structured_content)
                .unwrap_or_else(|| json!({"status": "rejected", "error": {"code": "run.unavailable"}}));
            let final_status = report["status"].as_str().unwrap_or("unknown").to_owned();
            trace.exit("R4", CODE_PATH, json!({"status": final_status}));
            *running.result.lock().unwrap() = Some(report);
            if !inner.records.reports().contains_key(&run_id) && mgr.snapshot(&run_id).is_none() {
                inner.entries.lock().unwrap().remove(&run_id);
            }
            let _ = inner.events_tx.send(DesktopPushEvent {
                kind: "settled".into(),
                card_id: running.card_id.clone(),
                request_id: run_id,
                step_id: None,
                status: final_status,
            });
            running.wakeup.notify_waiters();
            forwarder.abort();
        });
        *entry.owner.lock().unwrap() = Some(owner);

        loop {
            let notified = wakeup.notified();
            let result = { entry.result.lock().unwrap().clone() };
            if let Some(report) = result {
                if self.inner.records.reports().contains_key(&id) {
                    return self.read(card, &id).await;
                }
                if report["status"] == "rejected" {
                    return Err(api_error(report["error"]["code"].as_str().unwrap_or("")));
                }
                return Ok(project_run_report(card, &id, &report, "not_recorded"));
            }
            if let Some(live) = self.inner.manager.as_ref().and_then(|m| m.snapshot(&id)) {
                return Ok(project_run_report(card, &id, &live, "pending"));
            }
            let owner_done = {
                entry
                    .owner
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|h| h.is_finished())
            };
            if owner_done {
                self.inner.entries.lock().unwrap().remove(&id);
                return Err(api_error("run.unavailable"));
            }
            let _ = tokio::time::timeout(Duration::from_millis(50), notified).await;
        }
    }

    pub async fn shutdown(&self) -> bool {
        self.inner.closed.store(true, Ordering::Release);
        let _ = self.inner.scheduler_stop.send(true);
        let sched = { self.inner.scheduler_task.lock().unwrap().take() };
        if let Some(handle) = sched {
            let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;
        }
        let entries: Vec<_> = self
            .inner
            .entries
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect();
        for entry in &entries {
            if let Some(cancel) = &entry.cancel {
                let _ = cancel.send(true);
            }
        }
        if let Some(manager) = &self.inner.manager {
            manager.notify_eof();
        }
        tokio::time::timeout(Duration::from_secs(7), async {
            let mut clean = match &self.inner.manager {
                Some(m) => m.shutdown().await,
                None => true,
            };
            for entry in entries {
                let owner = entry.owner.lock().unwrap().take();
                if let Some(owner) = owner {
                    clean &= owner.await.is_ok();
                }
            }
            clean
        })
        .await
        .unwrap_or(false)
    }
}
