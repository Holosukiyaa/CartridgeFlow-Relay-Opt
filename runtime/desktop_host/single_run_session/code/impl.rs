//! R4e 单次运行会话 · 核心实现（纯内部状态与并发辅助，严禁跨房 use crate::...）。
//! 专注管理单次桌面运行（Start / Read / Cancel / 关窗排空）的槽位状态机，
//! 与 R4 的长期实例调度/管家逻辑彻底解耦。

use serde_json::{Map, Value};
use std::sync::{Arc, Mutex};
use tokio::{
    sync::{Notify, watch},
    task::JoinHandle,
};

/// 交给单次运行会话的最小卡带快照（避免 R4e 反向依赖 R4 的 DesktopCard）。
#[derive(Debug, Clone)]
pub struct SessionCardSpec {
    pub id: String,
    pub path: String,
    pub digest: String,
}

/// 单次运行会话向外发射的轻量推送事件（由 R4 适配成 DesktopPushEvent）。
#[derive(Debug, Clone)]
pub struct SessionPushEvent {
    pub kind: String,
    pub card_id: String,
    pub request_id: String,
    pub step_id: Option<String>,
    pub status: String,
}

/// 单个 request_id 对应的运行槽位。
pub struct RunSlot {
    pub card_id: String,
    pub inputs: Option<Map<String, Value>>,
    pub cancel: Option<watch::Sender<bool>>,
    pub result: Mutex<Option<Value>>,
    pub owner: Mutex<Option<JoinHandle<()>>>,
    pub wakeup: Arc<Notify>,
}

impl RunSlot {
    pub fn completed(card_id: String, report: Option<Value>) -> Self {
        Self {
            card_id,
            inputs: None,
            cancel: None,
            result: Mutex::new(report),
            owner: Mutex::new(None),
            wakeup: Arc::new(Notify::new()),
        }
    }

    pub fn running(card_id: String, inputs: Map<String, Value>, cancel: watch::Sender<bool>, wakeup: Arc<Notify>) -> Self {
        Self {
            card_id,
            inputs: Some(inputs),
            cancel: Some(cancel),
            result: Mutex::new(None),
            owner: Mutex::new(None),
            wakeup,
        }
    }

    pub fn is_same_request(&self, card_id: &str, inputs: &Map<String, Value>) -> bool {
        self.card_id == card_id && self.inputs.as_ref().is_none_or(|old| old == inputs)
    }

    pub fn trigger_cancel(&self) -> bool {
        self.cancel.as_ref().is_some_and(|tx| tx.send(true).is_ok())
    }

    pub fn is_finished(&self) -> bool {
        self.cancel.is_none()
            || self.result.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }
}

pub async fn wait_cancelled(receiver: Option<watch::Receiver<bool>>) {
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
