//! R5 客户运行台 · 连接入口：以 Runtime 角色封装 R4 运行实例与管家，严格屏蔽 inspect，仅开放公开表单执行与历史复验。

#[path = "../code/impl.rs"]
mod actual;

use crate::desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error};
use serde_json::Value;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

pub use actual::WINDOW_LABEL;

/// 专供无头运行服务（B6 serve-runtime）托管的嵌入式 R5 远程网页运行台静态资源。
pub fn embedded_web_asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "/" | "/runtime.html" => Some((
            "text/html; charset=utf-8",
            include_str!("../code/ui/runtime.html"),
        )),
        "/common.css" => Some((
            "text/css; charset=utf-8",
            concat!(
                include_str!("../code/ui/common.css"),
                "\n",
                include_str!("../code/ui/common_room.css"),
            ),
        )),
        "/runtime_icons.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../code/ui/runtime_icons.js"),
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
            concat!(
                include_str!("../instances_ui/code/impl.js"),
                "\n",
                include_str!("../instances_ui/code/stage.js"),
            ),
        )),
        "/runtime_instances.js" => Some((
            "application/javascript; charset=utf-8",
            include_str!("../instances_ui/ports/entry.js"),
        )),
        "/runtime.js" => Some((
            "application/javascript; charset=utf-8",
            concat!(
                include_str!("./ui_materials.js"),
                "\n",
                include_str!("./ui_modals.js"),
                "\n",
                include_str!("./ui_views.js"),
                "\n",
                include_str!("./ui_events.js"),
                "\n",
                include_str!("./ui_entry.js"),
            ),
        )),
        _ => None,
    }
}

#[derive(Clone)]
pub struct ClientDesk {
    host: DesktopHost,
    media: Arc<Mutex<Option<Arc<actual::RuntimeMediaServer>>>>,
}

impl ClientDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Runtime)?;
        Ok(Self {
            host,
            media: Arc::new(Mutex::new(None)),
        })
    }

    fn ensure_media_server(&self) -> Result<Arc<actual::RuntimeMediaServer>, String> {
        let mut guard = self.media.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }
        let started = Arc::new(actual::RuntimeMediaServer::start()?);
        *guard = Some(started.clone());
        Ok(started)
    }

    fn existing_media_server(&self) -> Option<Arc<actual::RuntimeMediaServer>> {
        self.media
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .cloned()
    }

    pub async fn handle_request(&self, window_label: &str, raw: Value) -> Result<Value, ApiError> {
        if !actual::window_label_matches(window_label) {
            return Err(api_error("operation.denied"));
        }
        match raw["op"].as_str() {
            Some("runtime_vault_list") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let cards_root = self.host.cards_root().to_path_buf();
                let cid = card_id.to_owned();
                let res = tokio::task::spawn_blocking(move || {
                    actual::runtime_vault_list(&cards_root, &cid, vault_id.as_deref())
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_vault_read") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let rel_path = raw["rel_path"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let cards_root = self.host.cards_root().to_path_buf();
                let cid = card_id.to_owned();
                let rel = rel_path.to_owned();
                let res = tokio::task::spawn_blocking(move || {
                    actual::runtime_vault_read(&cards_root, &cid, vault_id.as_deref(), &rel)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_input_preview") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let input_key = raw["input_key"].as_str().unwrap_or("").to_owned();
                let value = raw["value"].as_str().unwrap_or("").to_owned();
                let cards_root = self.host.cards_root().to_path_buf();
                let cid = card_id.to_owned();
                let res = tokio::task::spawn_blocking(move || {
                    actual::runtime_input_preview(&cards_root, &cid, &input_key, &value)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_vault_curate") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let item_id = raw["item_id"].as_i64().ok_or_else(|| api_error("input.invalid"))?;
                let flag = raw["editorial_flag"].as_str().unwrap_or("normal");
                let cards_root = self.host.cards_root().to_path_buf();
                let cid = card_id.to_owned();
                let vid = vault_id.to_owned();
                let flg = flag.to_owned();
                let res = tokio::task::spawn_blocking(move || {
                    actual::runtime_vault_curate(&cards_root, &cid, &vid, item_id, &flg)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_supply_chain") => {
                let cards_root = self.host.cards_root().to_path_buf();
                let entries = self.host.card_entries();
                let res = tokio::task::spawn_blocking(move || {
                    actual::runtime_supply_chain(&cards_root, &entries)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_env_health") => {
                let res = tokio::task::spawn_blocking(actual::runtime_env_health)
                    .await
                    .map_err(|_| api_error("run.unavailable"))?;
                Ok(res)
            }
            Some("runtime_env_save_keys") => {
                let patch = raw["keys"].clone();
                let res = tokio::task::spawn_blocking(move || actual::runtime_env_save_keys(&patch))
                    .await
                    .map_err(|_| api_error("run.unavailable"))?;
                match res {
                    Ok(v) => {
                        if v["saved_deepseek"].as_bool() == Some(true) {
                            if let Ok(eng) = self
                                .host
                                .request(serde_json::json!({"op": "steward_engine_get"}))
                                .await
                            {
                                let has_key = eng["config"]["has_api_key"].as_bool().unwrap_or(false);
                                if !has_key {
                                    let _ = self
                                        .host
                                        .request(serde_json::json!({
                                            "op": "steward_engine_save",
                                            "config": {
                                                "provider": "deepseek",
                                                "api_key": "env:DEEPSEEK_API_KEY",
                                                "search_api_key": "env:DEEPSEEK_API_KEY"
                                            }
                                        }))
                                        .await;
                                }
                            }
                        }
                        Ok(v)
                    }
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                }
            }
            Some("runtime_resolve_media") => {
                let outputs = raw["outputs"].as_array().cloned().unwrap_or_default();
                match self.ensure_media_server() {
                    Ok(media) => {
                        let cards_root = self.host.cards_root().to_path_buf();
                        let runs_root = self.host.runs_root().to_path_buf();
                        let res = tokio::task::spawn_blocking(move || {
                            media.resolve_outputs(&cards_root, &runs_root, &outputs)
                        })
                        .await
                        .map_err(|_| api_error("run.unavailable"))?;
                        Ok(res)
                    }
                    Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg, "items": []})),
                }
            }
            Some("runtime_reveal_media") => {
                let token = raw["token"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                if let Some(media) = self.existing_media_server() {
                    match media.reveal_token(token) {
                        Ok(v) => Ok(v),
                        Err(msg) => Ok(serde_json::json!({"ok": false, "error": msg})),
                    }
                } else {
                    Ok(serde_json::json!({"ok": false, "error": "本地媒体服务未启动"}))
                }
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

    pub fn cards_root(&self) -> &Path {
        self.host.cards_root()
    }

    pub fn runs_root(&self) -> &Path {
        self.host.runs_root()
    }

    pub fn deploy_release_bundle(
        &self,
        card_id: &str,
        files: &[(String, Vec<u8>)],
        view: Option<&Value>,
        note: Option<&str>,
        activate_if_idle: bool,
    ) -> Result<Value, String> {
        self.host
            .deploy_release_bundle(card_id, files, view, note, activate_if_idle)
    }

    pub async fn shutdown(&self) -> bool {
        if let Some(media) = self.media.lock().unwrap_or_else(|e| e.into_inner()).take() {
            media.stop();
        }
        self.host.shutdown().await
    }
}
