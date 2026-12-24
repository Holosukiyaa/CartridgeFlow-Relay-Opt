//! R4e 单次运行会话 · 连接入口：封装桌面端单次运行的准入串行锁、同号重放、
//! 后台执行协程、B5 事件零延迟唤醒、Cancel 取消与关窗 7 秒排空。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    card_rules::CardStore,
    records_vault::RecordStore,
    run_engine::RunManager,
    safe_fs,
    telemetry::{RunEvent, TraceCollector},
};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Notify, watch};

pub use actual::{SessionCardSpec, SessionPushEvent};

const CODE_PATH: &str = "runtime/desktop_host/single_run_session/code/impl.rs";
const MAX_COMPLETED_ENTRIES: usize = 32;

struct HubState {
    entries: BTreeMap<String, Arc<actual::RunSlot>>,
    completed_order: VecDeque<String>,
}

impl HubState {
    fn mark_completed(&mut self, id: String) {
        self.completed_order.retain(|existing| existing != &id);
        self.completed_order.push_back(id);
        self.evict_completed_overflow();
    }

    fn evict_completed_overflow(&mut self) {
        let mut kept = VecDeque::with_capacity(self.completed_order.len());
        while let Some(id) = self.completed_order.pop_front() {
            if self.entries.get(&id).is_some_and(|s| s.is_finished()) {
                kept.push_back(id);
            }
        }
        while kept.len() > MAX_COMPLETED_ENTRIES {
            if let Some(oldest) = kept.pop_front() {
                if self.entries.get(&oldest).is_some_and(|s| s.is_finished()) {
                    self.entries.remove(&oldest);
                }
            }
        }
        self.completed_order = kept;
    }
}

pub struct SingleRunHub {
    state: Arc<Mutex<HubState>>,
    admission: tokio::sync::Mutex<()>,
}

impl SingleRunHub {
    /// 启动时从 R3a 运行记录库重建历史单次运行索引表。
    pub fn from_records(records: &RecordStore, cards: &[SessionCardSpec]) -> Self {
        let reports = records.reports();
        let mut entries = BTreeMap::new();
        let mut completed_order = VecDeque::new();
        for id in records.ordered_ids() {
            if let Some(report) = reports.get(&id)
                && let Some(card) = cards.iter().find(|c| report["card_digest"] == c.digest)
            {
                entries.insert(id.clone(), Arc::new(actual::RunSlot::completed(card.id.clone(), None)));
                completed_order.push_back(id);
            }
        }
        for (id, report) in &reports {
            if !entries.contains_key(id)
                && let Some(card) = cards.iter().find(|c| report["card_digest"] == c.digest)
            {
                entries.insert(id.clone(), Arc::new(actual::RunSlot::completed(card.id.clone(), None)));
                completed_order.push_back(id.clone());
            }
        }
        let mut hub_state = HubState {
            entries,
            completed_order,
        };
        hub_state.evict_completed_overflow();
        Self {
            state: Arc::new(Mutex::new(hub_state)),
            admission: tokio::sync::Mutex::new(()),
        }
    }

    /// 供长期实例每轮结束后把 round_id 登记进单次运行视图表（按 FIFO 封顶 32 条已完成槽位，永不驱逐在途槽位）。
    pub fn register_completed(&self, request_id: String, card_id: String, report: Value) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.entries.insert(
            request_id.clone(),
            Arc::new(actual::RunSlot::completed(card_id, Some(report))),
        );
        state.mark_completed(request_id);
    }

    pub fn list_entries(&self) -> Vec<(String, String)> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .iter()
            .map(|(id, slot)| (id.clone(), slot.card_id.clone()))
            .collect()
    }

    fn find_slot(&self, card_id: &str, id: &str) -> Result<Arc<actual::RunSlot>, &'static str> {
        if !safe_fs::is_valid_request_id(id) {
            return Err("input.invalid");
        }
        let slot = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .get(id)
            .cloned()
            .ok_or("run.unavailable")?;
        if slot.card_id != card_id {
            return Err("operation.denied");
        }
        Ok(slot)
    }

    pub fn cancel(&self, card_id: &str, request_id: &str) -> Result<bool, &'static str> {
        let slot = self.find_slot(card_id, request_id)?;
        Ok(slot.trigger_cancel())
    }

    /// 读取并复验单次运行状态（优先主 R3a 持久记录，其次长期实例滚动记录库，再其次 R2 内存快照与缓存）。
    #[allow(clippy::too_many_arguments)]
    pub async fn read(
        &self,
        card: &SessionCardSpec,
        id: &str,
        manager: Option<&RunManager>,
        records: &Arc<RecordStore>,
        extra_manager: Option<&RunManager>,
        extra_records: Option<&Arc<RecordStore>>,
        project: impl Fn(&Value, &str) -> Value,
    ) -> Result<Value, &'static str> {
        let slot = self.find_slot(&card.id, id)?;
        let live = manager.and_then(|m| m.snapshot(id));
        let (records_arc, owned_id, snapshot) = (records.clone(), id.to_owned(), live.clone());
        let value = tokio::task::spawn_blocking(move || records_arc.read(&owned_id, snapshot))
            .await
            .map_err(|_| "record.integrity")?;
        if let Some(report) = value.pointer("/record/payload/result") {
            if report["card_digest"] != card.digest || report["request_id"] != id {
                return Err("record.integrity");
            }
            return Ok(project(report, value["integrity"].as_str().unwrap_or("interrupted")));
        }
        if value["error"]["code"] == "record.not_found" {
            if let Some(extra_rec) = extra_records {
                let extra_live = extra_manager.and_then(|m| m.snapshot(id));
                let (extra_arc, extra_id, extra_snap) =
                    (extra_rec.clone(), id.to_owned(), extra_live);
                let extra_val =
                    tokio::task::spawn_blocking(move || extra_arc.read(&extra_id, extra_snap))
                        .await
                        .map_err(|_| "record.integrity")?;
                if let Some(report) = extra_val.pointer("/record/payload/result") {
                    if report["card_digest"] != card.digest || report["request_id"] != id {
                        return Err("record.integrity");
                    }
                    return Ok(project(
                        report,
                        extra_val["integrity"].as_str().unwrap_or("interrupted"),
                    ));
                }
                if extra_val["error"]["code"] != "record.not_found" {
                    return Err("record.integrity");
                }
            }
            if let Some(live) = live.filter(|_| !records.reports().contains_key(id)) {
                return Ok(project(&live, "pending"));
            }
            if let Some(cached) = slot.result.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                return Ok(project(&cached, "rolling"));
            }
            return Err("run.unavailable");
        }
        Err("record.integrity")
    }

    /// 受理一次单次运行：复验卡带摘要 -> 准入串行锁 -> 同号重放或拉起后台任务与 B5 事件转发。
    #[allow(clippy::too_many_arguments)]
    pub async fn start(
        &self,
        card: &SessionCardSpec,
        id: String,
        supplied: Map<String, Value>,
        cards_store: &Arc<CardStore>,
        manager: Option<&RunManager>,
        records: &Arc<RecordStore>,
        closed: &AtomicBool,
        materialize: impl Fn(Map<String, Value>, &Value) -> Result<Map<String, Value>, String>,
        project: impl Fn(&Value, &str) -> Value,
        emit_event: Arc<dyn Fn(SessionPushEvent) + Send + Sync>,
    ) -> Result<Value, &'static str> {
        if !safe_fs::is_valid_request_id(&id) {
            return Err("input.invalid");
        }
        let manager = manager.ok_or("run.denied")?;
        let (store, path) = (cards_store.clone(), card.path.clone());
        let snapshot = tokio::task::spawn_blocking(move || store.inspect(&path, true))
            .await
            .map_err(|_| "run.unavailable")?;
        if snapshot["validation"]["digest"] != card.digest {
            return Err("card.changed");
        }
        let inputs = materialize(supplied, &snapshot["card"]).map_err(|_| "input.invalid")?;

        let _admission = self.admission.lock().await;
        if closed.load(Ordering::Acquire) {
            return Err("run.unavailable");
        }
        let previous = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .get(&id)
            .cloned();
        if let Some(slot) = previous {
            if !slot.is_same_request(&card.id, &inputs) {
                return Err("run.conflict");
            }
            let result = manager
                .call_pinned(
                    id.clone(),
                    card.path.clone(),
                    inputs,
                    card.digest.clone(),
                    actual::wait_cancelled(slot.cancel.as_ref().map(watch::Sender::subscribe)),
                )
                .await
                .map_err(|_| "run.unavailable")?;
            let report = result.structured_content.ok_or("run.unavailable")?;
            if report["status"] == "rejected" {
                return Err(match report["error"]["code"].as_str().unwrap_or("") {
                    "run.card" | "run.card_changed" | "card.changed" => "card.changed",
                    "run.conflict" => "run.conflict",
                    "run.inputs" | "run.arguments" | "run.limit" | "input.invalid" => "input.invalid",
                    "run.binding" | "run.denied" => "run.denied",
                    "run.integrity" | "record.integrity" => "record.integrity",
                    "operation.denied" => "operation.denied",
                    "run.cancelled" => "run.cancelled",
                    "run.timeout" => "run.timeout",
                    "run.cleanup" => "run.cleanup",
                    "run.busy" => "run.busy",
                    "run.capacity" => "run.capacity",
                    _ => "run.unavailable",
                });
            }
            return self.read(card, &id, Some(manager), records, None, None, project).await;
        }

        let (cancel, receiver) = watch::channel(false);
        let wakeup = Arc::new(Notify::new());
        let slot = Arc::new(actual::RunSlot::running(
            card.id.clone(),
            inputs.clone(),
            cancel,
            wakeup.clone(),
        ));
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .insert(id.clone(), slot.clone());

        let trace = TraceCollector::new(format!("desktop-{}", id));
        trace.enter("R4e", CODE_PATH, json!({"card_id": card.id, "request_id": id}));
        let mut rx_bus = trace.subscribe();
        let forward_emit = emit_event.clone();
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
                        forward_emit(SessionPushEvent {
                            kind: "step".into(),
                            card_id: forward_card_id.clone(),
                            request_id,
                            step_id: Some(step_id),
                            status,
                        });
                        forward_wakeup.notify_waiters();
                    }
                    RunEvent::RunSettled { .. } => {
                        forward_wakeup.notify_waiters();
                    }
                    _ => {}
                }
            }
        });

        let (state_arc, records_arc, running, run_id, card_path, digest, mgr, settle_emit) = (
            self.state.clone(),
            records.clone(),
            slot.clone(),
            id.clone(),
            card.path.clone(),
            card.digest.clone(),
            manager.clone(),
            emit_event,
        );
        let owner = tokio::spawn(async move {
            let report = mgr
                .call_traced(
                    run_id.clone(),
                    card_path,
                    inputs,
                    Some(digest),
                    actual::wait_cancelled(Some(receiver)),
                    Some(trace.clone()),
                )
                .await
                .ok()
                .and_then(|r| r.structured_content)
                .unwrap_or_else(|| json!({"status": "rejected", "error": {"code": "run.unavailable"}}));
            let final_status = report["status"].as_str().unwrap_or("unknown").to_owned();
            trace.exit("R4e", CODE_PATH, json!({"status": final_status}));
            *running.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(report);
            {
                let mut state = state_arc.lock().unwrap_or_else(|e| e.into_inner());
                if !records_arc.reports().contains_key(&run_id) && mgr.snapshot(&run_id).is_none() {
                    state.entries.remove(&run_id);
                    state.completed_order.retain(|existing| existing != &run_id);
                } else {
                    state.mark_completed(run_id.clone());
                }
            }
            settle_emit(SessionPushEvent {
                kind: "settled".into(),
                card_id: running.card_id.clone(),
                request_id: run_id,
                step_id: None,
                status: final_status,
            });
            running.wakeup.notify_waiters();
            forwarder.abort();
        });
        *slot.owner.lock().unwrap_or_else(|e| e.into_inner()) = Some(owner);

        loop {
            let notified = wakeup.notified();
            let result = { slot.result.lock().unwrap_or_else(|e| e.into_inner()).clone() };
            if let Some(report) = result {
                if records.reports().contains_key(&id) {
                    return self.read(card, &id, Some(manager), records, None, None, project).await;
                }
                if report["status"] == "rejected" {
                    return Err(match report["error"]["code"].as_str().unwrap_or("") {
                        "run.card" | "run.card_changed" | "card.changed" => "card.changed",
                        "run.conflict" => "run.conflict",
                        "run.inputs" | "run.arguments" | "run.limit" | "input.invalid" => "input.invalid",
                        "run.binding" | "run.denied" => "run.denied",
                        "run.integrity" | "record.integrity" => "record.integrity",
                        "operation.denied" => "operation.denied",
                        "run.cancelled" => "run.cancelled",
                        "run.timeout" => "run.timeout",
                        "run.cleanup" => "run.cleanup",
                        "run.busy" => "run.busy",
                        "run.capacity" => "run.capacity",
                        _ => "run.unavailable",
                    });
                }
                return Ok(project(&report, "not_recorded"));
            }
            if let Some(live) = manager.snapshot(&id) {
                return Ok(project(&live, "pending"));
            }
            let owner_done = {
                slot.owner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .is_some_and(|h| h.is_finished())
            };
            if owner_done {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                state.entries.remove(&id);
                state.completed_order.retain(|existing| existing != &id);
                return Err("run.unavailable");
            }
            let _ = tokio::time::timeout(Duration::from_millis(50), notified).await;
        }
    }

    /// 关窗时向所有在途单次运行广播取消信号，并在 7 秒内等待引擎与协程排空。
    pub async fn shutdown(&self, manager: Option<&RunManager>) -> bool {
        let slots: Vec<_> = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .values()
            .cloned()
            .collect();
        for slot in &slots {
            let _ = slot.trigger_cancel();
        }
        if let Some(m) = manager {
            m.notify_eof();
        }
        tokio::time::timeout(Duration::from_secs(7), async {
            let mut clean = match manager {
                Some(m) => m.shutdown().await,
                None => true,
            };
            for slot in slots {
                let owner = slot.owner.lock().unwrap_or_else(|e| e.into_inner()).take();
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
