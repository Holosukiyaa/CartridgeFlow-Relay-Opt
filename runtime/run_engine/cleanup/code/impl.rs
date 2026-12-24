//! R2d 取消与有界清理 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责 5 秒子进程有界清理（50ms MCP 取消通知 -> 关管 100ms 宽限 -> start_kill -> wait -> service.close）、
//! EOF 时刻观测以及清理后的终态仲裁（修复原版 F1 竞态：已成功的业务执行绝不被清理期间才触发的业务超时覆盖）。

use rmcp::{
    RoleClient,
    model::ClientConfig,
    service::{RequestHandle, RunningService},
};
use std::time::Duration;
use tokio::{
    process::Child,
    sync::watch,
    time::{Instant, timeout_at},
};

pub const CLEANUP_BUDGET: Duration = Duration::from_secs(5);
pub const EOF_SHUTDOWN_BUDGET: Duration = Duration::from_secs(6);

pub trait ManagedConnection {
    fn child_mut(&mut self) -> &mut Child;
    fn service_ref(&self) -> Option<&RunningService<RoleClient, ClientConfig>>;
    fn service_mut(&mut self) -> Option<&mut RunningService<RoleClient, ClientConfig>>;
    fn kill_process_tree(&mut self);
}

pub async fn eof_time(mut receiver: watch::Receiver<Option<Instant>>) -> Instant {
    loop {
        if let Some(time) = *receiver.borrow_and_update() {
            return time;
        }
        if receiver.changed().await.is_err() {
            return Instant::now();
        }
    }
}

pub async fn cleanup_connections_core<C: ManagedConnection>(
    pending: &mut Option<RequestHandle<RoleClient>>,
    connections: &mut [C],
    deadline: Instant,
) -> bool {
    if let Some(pending_req) = pending.take() {
        // 先尝试发送标准 MCP 取消通知，但最多给 50ms，绝不让阻塞管道吃光清理预算。
        let notify_deadline = deadline.min(Instant::now() + Duration::from_millis(50));
        let _ = timeout_at(notify_deadline, pending_req.cancel(None)).await;
    }
    for conn in connections.iter() {
        if let Some(service) = conn.service_ref() {
            service.cancellation_token().cancel();
        }
    }
    // 给健康子进程最多 100ms 共享 EOF 宽限退出。
    let grace = deadline.min(Instant::now() + Duration::from_millis(100));
    let mut confirmed = true;
    for conn in connections.iter_mut() {
        if matches!(timeout_at(grace, conn.child_mut().wait()).await, Ok(Err(_))) {
            confirmed = false;
        }
    }
    // 宽限期后强杀整棵子孙进程树（含 Chrome/Playwright/Node/FFmpeg 等孙进程），并对仍存活直接子进程兜底 start_kill。
    for conn in connections.iter_mut() {
        match conn.child_mut().try_wait() {
            Ok(Some(_)) => {
                conn.kill_process_tree();
            }
            Ok(None) => {
                conn.kill_process_tree();
                if matches!(conn.child_mut().try_wait(), Ok(None))
                    && conn.child_mut().start_kill().is_err()
                {
                    confirmed = false;
                }
            }
            Err(_) => {
                conn.kill_process_tree();
                confirmed = false;
            }
        }
    }
    // 在绝对截止时间内等待所有直接子进程退出并关闭协议服务句柄。
    for conn in connections.iter_mut() {
        if !matches!(timeout_at(deadline, conn.child_mut().wait()).await, Ok(Ok(_))) {
            confirmed = false;
        }
        if let Some(service) = conn.service_mut() {
            let _ = timeout_at(deadline, service.close()).await;
        }
    }
    confirmed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostCleanupDecision {
    /// 维持当前执行结果（包括业务已成功而清理阶段才过期业务超时的情况 — 修复 F1）。
    KeepCurrent,
    /// 子进程或后台 IO 未在预算内确认退出，将成功态降级为 failed / run.cleanup。
    DowngradeCleanupUnconfirmed,
    /// 外部显式取消或 EOF 在落盘发布前到达，将尚未发布的成功态诚实改判为 cancelled / run.cancelled。
    DowngradeCancelledPreCommit,
}

pub fn decide_post_cleanup(
    current_status: &str,
    children_clean: bool,
    io_clean: bool,
    stopped_reason: Option<&'static str>,
) -> PostCleanupDecision {
    if (!children_clean || !io_clean) && current_status == "succeeded" {
        return PostCleanupDecision::DowngradeCleanupUnconfirmed;
    }
    // 只有真正的显式取消 / EOF 才在发布前降级已完成的执行；
    // 若 execute() 已在业务超时前顺利拿到输出，清理阶段才响起的业务超时计时器不得覆盖成功结果。
    if current_status == "succeeded" && stopped_reason == Some("run.cancelled") {
        return PostCleanupDecision::DowngradeCancelledPreCommit;
    }
    PostCleanupDecision::KeepCurrent
}
