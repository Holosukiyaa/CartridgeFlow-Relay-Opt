//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家与 C3a 卡带编排与导出，
//! 开放只读卡带结构审阅、可视化草稿编排、实时 C1 校验、便携目录卡带包导出与同窗口试跑。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    author_studio::{self, DraftPackageSpec},
    desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error},
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_author_path};

#[derive(Clone)]
pub struct AuthorDesk {
    host: DesktopHost,
}

impl AuthorDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Author)?;
        Ok(Self { host })
    }

    fn exports_parent_dir(&self) -> PathBuf {
        let runs_root = self.host.runs_root();
        let name = runs_root
            .file_name()
            .map(|n| format!("{}-exports", n.to_string_lossy()))
            .unwrap_or_else(|| "relay-exports".to_owned());
        runs_root.parent().unwrap_or(runs_root).join(name)
    }

    pub async fn handle_request(&self, window_label: &str, raw: Value) -> Result<Value, ApiError> {
        if !actual::window_label_matches(window_label) {
            return Err(api_error("operation.denied"));
        }
        match raw["op"].as_str() {
            Some("author_validate_draft") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                Ok(author_studio::validate_draft(&spec, None))
            }
            Some("author_export_package") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                let cards_root = self.host.cards_root().to_path_buf();
                let exports_dir = self.exports_parent_dir();
                tokio::task::spawn_blocking(move || {
                    author_studio::export_portable_package(&spec, &cards_root, &exports_dir, None)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                .map_err(|_| api_error("input.invalid"))
            }
            _ => self.host.request(raw).await,
        }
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
