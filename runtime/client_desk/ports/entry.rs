//! R5 客户运行台 · 连接入口：以 Runtime 角色封装 R4 运行实例与管家，严格屏蔽 inspect，仅开放公开表单执行与历史复验。

#[path = "../code/impl.rs"]
mod actual;

use crate::desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error};
use serde_json::Value;
use std::path::Path;
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_runtime_path};

/// 供无头运行服务（B6）复用的嵌入式 R5 运行台前端静态资源（与 Tauri 桌面端 100% 同源，零重复维护）。
pub fn embedded_web_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/" | "/runtime.html" => Some((
            "text/html; charset=utf-8",
            include_str!("../code/ui/runtime.html"),
        )),
        "/common.css" => Some((
            "text/css; charset=utf-8",
            include_str!("../code/ui/common.css"),
        )),
        "/runtime_single_impl.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../single_run_ui/code/impl.js"),
        )),
        "/runtime_single.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../single_run_ui/ports/entry.js"),
        )),
        "/runtime_instances_impl.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../instances_ui/code/impl.js"),
        )),
        "/runtime_instances.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../instances_ui/ports/entry.js"),
        )),
        "/runtime.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("./ui_entry.js"),
        )),
        _ => None,
    }
}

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

    pub fn cards_root(&self) -> &Path {
        self.host.cards_root()
    }

    pub fn runs_root(&self) -> &Path {
        self.host.runs_root()
    }

    pub async fn shutdown(&self) -> bool {
        self.host.shutdown().await
    }
}
