//! B5 运行事件与轨迹：强类型实时事件流（供桌面订阅，消除 1ms 忙轮询）+ 标准 trace.json 录制器（点亮全景图）。

use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
pub struct TraceError {
    pub room_id: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraceRecord {
    pub room_id: String,
    pub stage: String,
    pub input: Value,
    pub output: Value,
    pub error: Option<TraceError>,
    pub code_path: String,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunEvent {
    RoomEntered { room_id: String, summary: Value },
    RoomExited { room_id: String, summary: Value },
    RoomFailed { room_id: String, root_room_id: String, code: String, message: String },
    StepStatusChanged { request_id: String, step_id: String, status: String },
    StepUsage { request_id: String, step_id: String, usage: Value },
    RunSettled { request_id: String, status: String },
}

struct TraceState {
    case_name: String,
    status: String,
    started: Instant,
    events: Vec<TraceRecord>,
    root_error: Option<TraceError>,
}

static DIAG_LOG_LOCK: Mutex<()> = Mutex::new(());

/// 若本机操作者显式设置 `CF_RELAY_DIAG_LOG`，向该本机文件追加一行 JSONL 根因诊断（绝不回传 MCP 协议或客户端）。
pub fn write_operator_diag(
    case_name: &str,
    room_id: &str,
    root_room_id: &str,
    code: &str,
    code_path: &str,
    message: &str,
) {
    if let Some(log_path) = env::var_os("CF_RELAY_DIAG_LOG").filter(|v| !v.is_empty()) {
        let _guard = DIAG_LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let p = Path::new(&log_path);
        if let Some(parent) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(p) {
            let epoch_secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let line = json!({
                "epoch_secs": epoch_secs,
                "case": case_name,
                "room_id": room_id,
                "root_room_id": root_room_id,
                "code": code,
                "code_path": code_path,
                "message": message,
            });
            let _ = writeln!(file, "{line}");
        }
    }
}

/// 统一失败记录：有 TraceCollector 时写入内存轨迹与事件总线，同时（无论有无轨迹）按需写入本机操作者诊断日志。
pub fn record_failure(
    trace: Option<&TraceCollector>,
    room_id: &str,
    code_path: &str,
    root_room_id: &str,
    code: &str,
    message: impl Into<String>,
) {
    let msg = message.into();
    if let Some(t) = trace {
        t.fail(room_id, code_path, root_room_id, code, msg);
    } else {
        write_operator_diag("runtime", room_id, root_room_id, code, code_path, &msg);
    }
}

/// 线程安全的可观测轨迹收集器，同时支持实时事件广播订阅。
#[derive(Clone)]
pub struct TraceCollector {
    state: Arc<Mutex<TraceState>>,
    bus: broadcast::Sender<RunEvent>,
}

impl TraceCollector {
    pub fn new(case_name: impl Into<String>) -> Self {
        let (bus, _) = broadcast::channel(256);
        Self {
            state: Arc::new(Mutex::new(TraceState {
                case_name: case_name.into(),
                status: "running".into(),
                started: Instant::now(),
                events: Vec::new(),
                root_error: None,
            })),
            bus,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RunEvent> {
        self.bus.subscribe()
    }

    pub fn emit_event(&self, event: RunEvent) {
        let _ = self.bus.send(event);
    }

    pub fn enter(&self, room_id: &str, code_path: &str, input: Value) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
        st.events.push(TraceRecord {
            room_id: room_id.into(),
            stage: "enter".into(),
            input: input.clone(),
            output: Value::Null,
            error: None,
            code_path: code_path.into(),
            elapsed_ms,
        });
        let _ = self.bus.send(RunEvent::RoomEntered { room_id: room_id.into(), summary: input });
    }

    pub fn exit(&self, room_id: &str, code_path: &str, output: Value) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
        st.events.push(TraceRecord {
            room_id: room_id.into(),
            stage: "exit".into(),
            input: Value::Null,
            output: output.clone(),
            error: None,
            code_path: code_path.into(),
            elapsed_ms,
        });
        let _ = self.bus.send(RunEvent::RoomExited { room_id: room_id.into(), summary: output });
    }

    pub fn fail(&self, room_id: &str, code_path: &str, root_room_id: &str, code: &str, message: impl Into<String>) {
        let message = message.into();
        let case_name = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
            let err = TraceError {
                room_id: root_room_id.into(),
                code: code.into(),
                message: message.clone(),
            };
            if st.root_error.is_none() {
                st.root_error = Some(err.clone());
            }
            st.events.push(TraceRecord {
                room_id: room_id.into(),
                stage: "error".into(),
                input: Value::Null,
                output: Value::Null,
                error: Some(err),
                code_path: code_path.into(),
                elapsed_ms,
            });
            st.case_name.clone()
        };
        write_operator_diag(&case_name, room_id, root_room_id, code, code_path, &message);
        let _ = self.bus.send(RunEvent::RoomFailed {
            room_id: room_id.into(),
            root_room_id: root_room_id.into(),
            code: code.into(),
            message,
        });
    }

    pub fn set_status(&self, status: &str) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).status = status.into();
    }

    pub fn to_trace_json(&self) -> Value {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = json!({
            "case": st.case_name,
            "status": st.status,
            "events": st.events,
        });
        if let Some(err) = &st.root_error {
            out["error"] = json!(err);
        }
        out
    }

    pub fn write_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建轨迹目录失败：{e}"))?;
        }
        let body = serde_json::to_string_pretty(&self.to_trace_json())
            .map_err(|e| format!("序列化轨迹失败：{e}"))?;
        fs::write(path, format!("{body}\n")).map_err(|e| format!("写入轨迹文件失败：{e}"))
    }
}
