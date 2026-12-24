//! R2d 取消与有界清理 · 连接入口：为预检连接实现清理接口并记录清理轨迹。

#[path = "../code/impl.rs"]
mod actual;

use crate::{run_preflight::Connection, telemetry::TraceCollector};
use rmcp::{
    RoleClient,
    model::ClientConfig,
    service::{RequestHandle, RunningService},
};
use serde_json::json;
use tokio::{process::Child, time::Instant};

pub use actual::{
    CLEANUP_BUDGET, EOF_SHUTDOWN_BUDGET, PostCleanupDecision, decide_post_cleanup, eof_time,
};

const CODE_PATH: &str = "runtime/run_engine/cleanup/code/impl.rs";

impl actual::ManagedConnection for Connection {
    fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }
    fn service_ref(&self) -> Option<&RunningService<RoleClient, ClientConfig>> {
        self.service.as_ref()
    }
    fn service_mut(&mut self) -> Option<&mut RunningService<RoleClient, ClientConfig>> {
        self.service.as_mut()
    }
    fn kill_process_tree(&mut self) {
        self.kill_process_tree();
    }
}

pub async fn cleanup_connections(
    pending: &mut Option<RequestHandle<RoleClient>>,
    connections: &mut [Connection],
    deadline: Instant,
    trace: Option<&TraceCollector>,
) -> bool {
    let conn_count = connections.len();
    if let Some(t) = trace {
        t.enter("R2d", CODE_PATH, json!({"connections": conn_count}));
    }
    let confirmed = actual::cleanup_connections_core(pending, connections, deadline).await;
    if let Some(t) = trace {
        if confirmed {
            t.exit("R2d", CODE_PATH, json!({"confirmed": true, "reaped": conn_count}));
        } else {
            t.fail("R2d", CODE_PATH, "R2d", "run.cleanup", "未能在 5 秒预算内确认所有直接子进程退出");
        }
    }
    confirmed
}
