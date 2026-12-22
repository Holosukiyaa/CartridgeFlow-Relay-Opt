//! R2 单轮执行引擎 · 连接入口：将准入(R2a) → 预检(R2b) → 按步执行(R2c) → 取消清理(R2d) 与运行记录库(R3a) 拼成一条完整单轮流水线。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    card_rules::CardStore,
    records_vault::{CommitFence, PublishFailure, RecordStore},
    run_admission::{
        self, AdmissionBook, Failure, IoOutcome, SlotCheck, check_existing_slot, stop_report,
        tool_response, try_admit_slot,
    },
    run_cleanup::{
        self, CLEANUP_BUDGET, EOF_SHUTDOWN_BUDGET, PostCleanupDecision, decide_post_cleanup,
        eof_time,
    },
    run_executor,
    run_preflight::{self, Connection},
    telemetry::{RunEvent, TraceCollector},
};
use rmcp::{ErrorData, RoleClient, model::CallToolResult, service::RequestHandle};
use serde_json::{Map, Value, json};
use std::{
    future::Future,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    sync::{oneshot, watch},
    time::{Instant, sleep_until, timeout_at},
};

const CODE_PATH: &str = "runtime/run_engine/code/impl.rs";

#[derive(Clone)]
pub struct RunManager {
    inner: Arc<Manager>,
}

struct Manager {
    store: Arc<CardStore>,
    bindings: Bindings,
    records: Option<Arc<RecordStore>>,
    state: Mutex<AdmissionBook>,
    eof: watch::Sender<Option<Instant>>,
}

struct ActiveRun {
    manager: Arc<Manager>,
    card: Value,
    inputs: Value,
    report: Value,
    connections: Vec<Connection>,
    pending: Option<RequestHandle<RoleClient>>,
    inflight: Option<usize>,
    local_step: Option<usize>,
    cancel: Arc<AtomicBool>,
    commit: Arc<CommitFence>,
    io: Option<tokio::task::JoinHandle<IoOutcome>>,
    trace: Option<TraceCollector>,
}

impl RunManager {
    pub fn new(store: Arc<CardStore>, bindings: Bindings) -> Self {
        let (eof, _) = watch::channel(None);
        Self {
            inner: Arc::new(Manager {
                store,
                bindings,
                records: None,
                state: Mutex::new(AdmissionBook::default()),
                eof,
            }),
        }
    }

    pub fn new_rolling_persistent(
        store: Arc<CardStore>,
        bindings: Bindings,
        records: Arc<RecordStore>,
        max_cached_rounds: usize,
    ) -> Self {
        let mut manager = Self::new(store, bindings);
        if let Some(inner) = Arc::get_mut(&mut manager.inner) {
            let book = inner.state.get_mut().unwrap_or_else(|e| e.into_inner());
            let saved = records.reports();
            book.order.extend(records.ordered_ids());
            book.accepted = saved;
            book.rolling_limit = Some(max_cached_rounds.max(1));
            inner.records = Some(records);
        }
        manager
    }

    pub fn new_persistent(
        store: Arc<CardStore>,
        bindings: Bindings,
        records: Arc<RecordStore>,
    ) -> Self {
        let manager = Self::new(store, bindings);
        {
            let mut book = manager.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            book.accepted = records.reports();
        }
        let mut manager = manager;
        if let Some(inner) = Arc::get_mut(&mut manager.inner) {
            inner.records = Some(records);
        }
        manager
    }

    pub fn snapshot(&self, id: &str) -> Option<Value> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .accepted
            .get(id)
            .filter(|report| report["status"] == "running")
            .cloned()
    }

    pub async fn call(
        &self,
        request_id: String,
        path: String,
        inputs: Map<String, Value>,
        cancelled: impl Future<Output = ()> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_inner(request_id, path, inputs, None, cancelled, None)
            .await
    }

    pub async fn call_pinned(
        &self,
        request_id: String,
        path: String,
        inputs: Map<String, Value>,
        expected_digest: String,
        cancelled: impl Future<Output = ()> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_inner(request_id, path, inputs, Some(expected_digest), cancelled, None)
            .await
    }

    pub async fn call_traced(
        &self,
        request_id: String,
        path: String,
        inputs: Map<String, Value>,
        expected_digest: Option<String>,
        cancelled: impl Future<Output = ()> + Send + 'static,
        trace: Option<TraceCollector>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_inner(request_id, path, inputs, expected_digest, cancelled, trace)
            .await
    }

    async fn call_inner(
        &self,
        request_id: String,
        path: String,
        inputs: Map<String, Value>,
        expected_digest: Option<String>,
        cancelled: impl Future<Output = ()> + Send + 'static,
        trace: Option<TraceCollector>,
    ) -> Result<CallToolResult, ErrorData> {
        if !run_admission::valid_id(&request_id) {
            return Err(ErrorData::invalid_params("Invalid run arguments.", None));
        }
        if let Some(t) = &trace {
            t.enter(
                "R2",
                CODE_PATH,
                json!({"request_id": request_id, "path": path}),
            );
        }
        let inputs = Value::Object(inputs);
        let snapshot = self.inner.store.inspect_traced(&path, true, trace.as_ref());

        // 步骤 1：R2a 准入与幂等（卡带核验、摘要钉死、输入/静态参数边界检查）
        let (card, mut report) = match run_admission::screen_request(
            &request_id,
            &snapshot,
            &inputs,
            expected_digest.as_deref(),
            trace.as_ref(),
        ) {
            Ok(pair) => pair,
            Err(rejected) => {
                if let Some(t) = &trace {
                    let code = rejected["error"]["code"].as_str().unwrap_or("run.card");
                    t.fail("R2", CODE_PATH, "R2a", code, "准入检查拒绝该次运行");
                }
                return Ok(tool_response(rejected));
            }
        };

        // 步骤 1b：先查已有槽位（同 ID 幂等重放或冲突拒绝）
        let existing = {
            let book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            check_existing_slot(&book, &request_id, &report["card_digest"], &report["input_digest"])
        };
        if let Some(check) = existing {
            match check {
                Err(code) => {
                    stop_report(&mut report, "rejected", code, "$.request_id");
                    run_admission::record_slot_reject(trace.as_ref(), code, "相同 request_id 携带了不同卡带或输入");
                    if let Some(t) = &trace {
                        t.fail("R2", CODE_PATH, "R2a", code, "请求号冲突");
                    }
                    return Ok(tool_response(report));
                }
                Ok(mut previous) => {
                    if previous["status"] != "running" {
                        if let Some(records) = self.inner.records.clone() {
                            let id = request_id.clone();
                            match tokio::time::timeout(
                                CLEANUP_BUDGET,
                                tokio::task::spawn_blocking(move || records.replay(&id)),
                            )
                            .await
                            {
                                Ok(Ok(Ok(saved))) => previous = saved,
                                _ => {
                                    stop_report(&mut report, "rejected", "run.integrity", "$.request_id");
                                    if let Some(t) = &trace {
                                        t.fail("R2", CODE_PATH, "R3a", "run.integrity", "重放历史运行记录时完整性校验失败");
                                    }
                                    return Ok(tool_response(report));
                                }
                            }
                        }
                    }
                    if let Some(t) = &trace {
                        t.exit("R2", CODE_PATH, json!({"replayed": true, "status": previous["status"]}));
                    }
                    return Ok(tool_response(previous));
                }
            }
        }

        // 步骤 1c：原子抢占单并发执行槽位与 32 条永久配额
        let (sender, receiver) = oneshot::channel();
        let active_run = ActiveRun {
            manager: self.inner.clone(),
            card,
            inputs,
            report: report.clone(),
            connections: Vec::new(),
            pending: None,
            inflight: None,
            local_step: None,
            cancel: Arc::new(AtomicBool::new(false)),
            commit: Arc::new(CommitFence::default()),
            io: None,
            trace: trace.clone(),
        };
        {
            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            let eof_reached = self.inner.eof.borrow().is_some();
            match try_admit_slot(&mut book, &request_id, &report, eof_reached) {
                SlotCheck::Replay(prev) => {
                    if let Some(t) = &trace {
                        t.exit("R2", CODE_PATH, json!({"replayed": true, "status": prev["status"]}));
                    }
                    return Ok(tool_response(prev));
                }
                SlotCheck::Conflict => {
                    stop_report(&mut report, "rejected", "run.conflict", "$.request_id");
                    run_admission::record_slot_reject(trace.as_ref(), "run.conflict", "并发请求号冲突");
                    if let Some(t) = &trace {
                        t.fail("R2", CODE_PATH, "R2a", "run.conflict", "并发请求号冲突");
                    }
                    return Ok(tool_response(report));
                }
                SlotCheck::Rejected(code) => {
                    stop_report(&mut report, "rejected", code, "$.request_id");
                    run_admission::record_slot_reject(trace.as_ref(), code, "单并发闸门或 32 条槽位配额拒绝准入");
                    if let Some(t) = &trace {
                        t.fail("R2", CODE_PATH, "R2a", code, "槽位闸门拒绝");
                    }
                    return Ok(tool_response(report));
                }
                SlotCheck::Admit => {
                    book.owner = Some(tokio::spawn(async move {
                        let final_report = active_run.run(cancelled).await;
                        let _ = sender.send(final_report);
                    }));
                }
            }
        }

        match receiver.await {
            Ok(body) => {
                if let Some(t) = &trace {
                    let status = body["status"].as_str().unwrap_or("failed");
                    t.emit_event(RunEvent::RunSettled {
                        request_id,
                        status: status.to_owned(),
                    });
                    if status == "succeeded" {
                        t.exit("R2", CODE_PATH, actual::summarize_report(&body));
                    } else {
                        let code = body["error"]["code"].as_str().unwrap_or("run.result");
                        let root = actual::classify_root_room(code);
                        let msg = body["error"]["message"].as_str().unwrap_or("运行未成功");
                        t.fail("R2", CODE_PATH, root, code, msg);
                    }
                }
                Ok(tool_response(body))
            }
            Err(_) => Err(ErrorData::internal_error("Run owner unavailable.", None)),
        }
    }

    pub fn notify_eof(&self) {
        self.inner.eof.send_if_modified(|time| {
            if time.is_some() {
                false
            } else {
                *time = Some(Instant::now());
                true
            }
        });
    }

    /// 返回 false 意味着进程级清理未被完全确认（绝不静默吞掉未确认子进程）。
    pub async fn shutdown(&self) -> bool {
        self.notify_eof();
        let deadline = self
            .inner
            .eof
            .borrow()
            .unwrap_or_else(Instant::now)
            + EOF_SHUTDOWN_BUDGET;
        let owner = {
            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            if book.owner_joining {
                return false;
            }
            let owner = book.owner.take();
            book.owner_joining = owner.is_some();
            owner
        };
        if let Some(mut owner) = owner {
            let joined = timeout_at(deadline, &mut owner).await;
            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
            book.owner_joining = false;
            if !matches!(&joined, Ok(Ok(()))) {
                book.owner_failed = true;
                if joined.is_err() {
                    book.owner = Some(owner);
                }
            }
        }
        let book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        !book.owner_failed
            && !book.owner_joining
            && book.active.is_none()
            && !book
                .accepted
                .values()
                .any(|report| report["cleanup_unconfirmed"] == true)
    }
}

impl ActiveRun {
    async fn finish_io(&mut self) -> Result<(), Failure> {
        let Some(job) = self.io.as_mut() else {
            return Err(Failure::new("run.storage", "$", "后台持久化任务句柄缺失"));
        };
        let result = job.await;
        self.io = None;
        let (report, result) =
            result.map_err(|_| Failure::new("run.storage", "$", "后台持久化任务意外中断"))?;
        self.report = report;
        result.map_err(|code| Failure::new(code, "$", "后台持久化或导入返回失败"))
    }

    async fn settle_io(&mut self, deadline: Instant) -> bool {
        let Some(mut job) = self.io.take() else {
            return true;
        };
        match timeout_at(deadline, &mut job).await {
            Ok(Ok((report, _))) => {
                if let Some(files) = report.get("artifacts") {
                    self.report["artifacts"] = files.clone();
                }
                true
            }
            _ => {
                self.manager.state.lock().unwrap_or_else(|e| e.into_inner()).unfinished_io.push(job);
                false
            }
        }
    }

    async fn run(mut self, cancelled: impl Future<Output = ()> + Send + 'static) -> Value {
        let deadline = Instant::now() + self.manager.bindings.timeout;
        let eof = self.manager.eof.subscribe();
        let cancel = self.cancel.clone();
        let publication = Arc::new(Mutex::new(false));
        let publishing = publication.clone();
        let commit = self.commit.clone();
        let (stop_tx, mut stopped) = watch::channel(None);

        let watcher = tokio::spawn(async move {
            let reason = tokio::select! {
                biased;
                time = eof_time(eof) => ("run.cancelled", time),
                _ = cancelled => ("run.cancelled", Instant::now()),
                _ = sleep_until(deadline) => ("run.timeout", deadline),
            };
            let publishing = publishing.lock().unwrap_or_else(|e| e.into_inner());
            if *publishing {
                commit.cancel();
            }
            cancel.store(true, Ordering::Release);
            stop_tx.send_replace(Some(reason));
        });

        let outcome = tokio::select! {
            biased;
            _ = stopped.changed() => {
                let code = stopped.borrow().map(|(c, _)| c).unwrap_or("run.cancelled");
                Err(Failure::new(code, "$", "运行期间触发取消、EOF 或超时"))
            }
            result = self.execute_pipeline() => result,
        };

        let cleanup_start = stopped
            .borrow()
            .map(|(_, time)| time)
            .unwrap_or_else(Instant::now);

        match outcome {
            Ok(outputs) => {
                self.report["status"] = "succeeded".into();
                self.report["outputs"] = outputs;
            }
            Err(failure) => {
                let uncertain = self.inflight.is_some()
                    && matches!(failure.code, "run.cancelled" | "run.timeout" | "run.transport");
                if let Some(index) = self.inflight.or(self.local_step) {
                    self.report["steps"][index]["status"] =
                        if uncertain { "unknown" } else { "failed" }.into();
                }
                let status = if uncertain {
                    "unknown"
                } else if failure.code == "run.cancelled" {
                    "cancelled"
                } else {
                    "failed"
                };
                stop_report(&mut self.report, status, failure.code, failure.path);
            }
        }

        // 步骤 4：R2d 有界子进程与 IO 清理（总预算 5 秒）
        let cleanup_deadline = cleanup_start + CLEANUP_BUDGET;
        let children_clean = run_cleanup::cleanup_connections(
            &mut self.pending,
            &mut self.connections,
            cleanup_deadline,
            self.trace.as_ref(),
        )
        .await;
        let io_clean = self.settle_io(cleanup_deadline).await;

        if !children_clean || !io_clean {
            self.report["cleanup_unconfirmed"] = true.into();
        }
        let stopped_code = stopped.borrow().map(|(c, _)| c);
        match decide_post_cleanup(
            self.report["status"].as_str().unwrap_or(""),
            children_clean,
            io_clean,
            stopped_code,
        ) {
            PostCleanupDecision::DowngradeCleanupUnconfirmed => {
                stop_report(&mut self.report, "failed", "run.cleanup", "$");
            }
            PostCleanupDecision::DowngradeCancelledPreCommit => {
                stop_report(&mut self.report, "cancelled", "run.cancelled", "$");
            }
            PostCleanupDecision::KeepCurrent => {}
        }

        // 步骤 5：若启用了运行记录库 R3a，则在提交栅栏保护下原子发布最终记录
        if io_clean {
            if let Some(records) = self.manager.records.clone() {
                {
                    let mut publishing = publication.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some((code, _)) = *stopped.borrow() {
                        if code == "run.cancelled" && self.report["status"] == "succeeded" {
                            stop_report(&mut self.report, "cancelled", "run.cancelled", "$");
                        }
                    }
                    *publishing = true;
                }
                let mut report = self.report.clone();
                let card = self.card.clone();
                let fence = self.commit.clone();
                let commit = fence.clone();
                let writer = records.clone();
                let trace_clone = self.trace.clone();
                self.io = Some(tokio::task::spawn_blocking(move || {
                    let result = match writer.publish(&card, &mut report, &commit, trace_clone.as_ref()) {
                        Ok(()) => Ok(()),
                        Err(PublishFailure::CancelledBeforeCommit) => Err("run.cancelled"),
                        Err(PublishFailure::Storage(_)) => Err("run.storage"),
                    };
                    (report, result)
                }));
                let until = self
                    .manager
                    .eof
                    .borrow()
                    .map(|at| at + CLEANUP_BUDGET)
                    .unwrap_or_else(|| Instant::now() + CLEANUP_BUDGET);
                let monitor = stopped.borrow().is_none();
                let saved = tokio::select! {
                    biased;
                    _ = stopped.changed(), if monitor => None,
                    _ = sleep_until(until) => None,
                    result = self.finish_io() => Some(result),
                };
                if !matches!(saved, Some(Ok(()))) {
                    fence.cancel();
                    let unfinished = saved.is_none()
                        && tokio::time::timeout_at(until, self.finish_io())
                            .await
                            .is_err();
                    if unfinished && fence.committed() {
                        if let Some(id) = self.report["request_id"].as_str()
                            && let Some(committed) = records.reports().get(id)
                        {
                            self.report = committed.clone();
                        }
                        if let Some(job) = self.io.take() {
                            self.manager.state.lock().unwrap_or_else(|e| e.into_inner()).unfinished_io.push(job);
                        }
                    } else if unfinished || fence.committing() {
                        self.settle_io(Instant::now()).await;
                        self.report["cleanup_unconfirmed"] = true.into();
                        stop_report(&mut self.report, "unknown", "run.storage", "$");
                        if let Some(obj) = self.report.as_object_mut() {
                            obj.remove("record_path");
                        }
                    } else if !fence.committed() {
                        let is_cancel = matches!(&saved, Some(Err(f)) if f.code == "run.cancelled");
                        if is_cancel {
                            stop_report(&mut self.report, "cancelled", "run.cancelled", "$");
                        } else if self.report["error"]["code"] != "run.storage" {
                            stop_report(&mut self.report, "failed", "run.storage", "$");
                        }
                        if let Some(obj) = self.report.as_object_mut() {
                            obj.remove("record_path");
                        }
                    }
                }
            }
        }

        watcher.abort();
        {
            let mut book = self.manager.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(id) = self.report["request_id"].as_str() {
                book.accepted.insert(id.into(), self.report.clone());
            }
            book.active = None;
        }
        self.report
    }

    async fn execute_pipeline(&mut self) -> Result<Value, Failure> {
        // 先在 R3a 运行记录库预订运行目录和初始占位（如果开启了持久化）
        if let Some(records) = self.manager.records.clone() {
            self.report["artifacts"] = json!([]);
            let report = self.report.clone();
            let card = self.card.clone();
            let cancel = self.cancel.clone();
            let trace_clone = self.trace.clone();
            self.io = Some(tokio::task::spawn_blocking(move || {
                let result = if cancel.load(Ordering::Acquire) {
                    Err("run.cancelled")
                } else {
                    records
                        .reserve(&card, &report, trace_clone.as_ref())
                        .map_err(|_| "run.storage")
                };
                (report, result)
            }));
            self.finish_io().await?;
        }

        // 步骤 2：R2b 预检与进程监管
        let capabilities = run_preflight::run_preflight(
            &self.card,
            &self.inputs,
            &self.manager.bindings,
            &self.cancel,
            &mut self.connections,
            self.trace.as_ref(),
        )
        .await?;

        // 步骤 3：R2c 按步执行器
        let manager = self.manager.clone();
        let mut on_progress = |rep: &Value| {
            if let Some(id) = rep["request_id"].as_str() {
                manager
                    .state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .accepted
                    .insert(id.into(), rep.clone());
            }
        };
        run_executor::execute_steps(
            &self.card,
            &self.inputs,
            &self.manager.bindings,
            self.manager.records.clone(),
            &capabilities,
            &self.connections,
            &mut self.report,
            &mut self.pending,
            &mut self.inflight,
            &mut self.local_step,
            &mut self.io,
            &self.cancel,
            &mut on_progress,
            self.trace.as_ref(),
        )
        .await
    }
}
