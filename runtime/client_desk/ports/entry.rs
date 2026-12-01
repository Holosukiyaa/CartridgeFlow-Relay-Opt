//! R5 客户运行台 · 连接入口：以 Runtime 角色封装 R4 运行实例与管家，严格屏蔽 inspect，仅开放公开表单执行与历史复验。

#[path = "../code/impl.rs"]
mod actual;

use crate::desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error};
use serde_json::Value;
use std::path::Path;
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_runtime_path};

#[derive(Clone)]
pub struct ClientDesk {
    host: DesktopHost,
}

impl ClientDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Runtime)?;
        Ok(Self { host })
    }

    pub async fn handle_request(&self, window_label: &str, raw: Value) -> Result<Value, ApiError> {
        if !actual::window_label_matches(window_label) {
            return Err(api_error("operation.denied"));
        }
        self.host.request(raw).await
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.host.subscribe_events()
    }

    pub fn start_scheduler(&self) {
        self.host.start_scheduler();
    }

    pub async fn shutdown(&self) -> bool {
        self.host.shutdown().await
    }
}
