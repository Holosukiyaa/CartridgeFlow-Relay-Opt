//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家、C3a 卡带编排与导出、
//! 以及 C3c 设计台透视与代理控制，开放卡带结构审阅、三档自由度源码透视、可视化草稿编排、
//! 外部 Agent 实时桥接与一键导出便携目录卡带包。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    author_agent,
    author_studio::{self, DraftPackageSpec},
    author_trial::{self, BboxNorm, TrialRequest, TrialSweepSpec},
    desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error},
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_author_path};

#[derive(Clone)]
pub struct AuthorDesk {
    host: DesktopHost,
    config_path: PathBuf,
}

impl AuthorDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Author)?;
        let abs = config_path.canonicalize().unwrap_or_else(|_| config_path.to_path_buf());
        Ok(Self {
            host,
            config_path: abs,
        })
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
            Some("author_xray") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let inspected = self
                    .host
                    .request(json!({"op": "inspect", "card_id": card_id}))
                    .await?;
                Ok(author_agent::inspect_card_xray(
                    self.host.cards_root(),
                    &inspected["card"],
                ))
            }
            Some("author_agent_status") => {
                let active_card = if let Some(cid) = raw["card_id"].as_str().filter(|s| !s.is_empty()) {
                    self.host
                        .request(json!({"op": "inspect", "card_id": cid}))
                        .await
                        .ok()
                        .map(|v| v["card"].clone())
                } else {
                    None
                };
                Ok(author_agent::read_bridge_status(
                    &self.config_path,
                    self.host.runs_root(),
                    self.host.cards_root(),
                    active_card.as_ref(),
                ))
            }
            Some("author_slot_upsert") => {
                let slot_id = raw["slot_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let item_id = raw["item_id"].as_str();
                let content = raw["content"].clone();
                author_agent::upsert_slot_from_desk(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    slot_id,
                    item_id,
                    content,
                )
                .map_err(|_| api_error("input.invalid"))
            }
            Some("author_sync_draft") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let draft = raw["draft"].clone();
                author_agent::sync_draft_from_desk(self.host.runs_root(), card_id, draft)
                    .map_err(|_| api_error("input.invalid"))
            }
            Some("author_step_trial") => {
                let Some(bindings_path) = self.host.bindings_path() else {
                    return Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.no_bindings", "message": "当前 author.json 未配置 bindings.json，无法启动真实节点试跑。"}
                    }));
                };
                let step_id = raw["step_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let card = raw["card"].clone();
                if !card.is_object() {
                    return Err(api_error("input.invalid"));
                }
                let card_id = card["id"].as_str().unwrap_or("").to_owned();
                let default_inputs = raw["default_inputs"].as_object().cloned().unwrap_or_default();
                let overrides = raw["overrides"].as_object().cloned().unwrap_or_default();
                let upstream_overrides = raw["upstream_overrides"].as_object().cloned().unwrap_or_default();
                let downstream = raw["downstream"].as_bool().unwrap_or(false);
                let auto_upstream = raw["auto_upstream"].as_bool().unwrap_or(true);
                let sweep = raw.get("sweep").and_then(Value::as_object).and_then(|obj| {
                    let param = obj.get("param")?.as_str()?.trim().to_owned();
                    let values = obj.get("values")?.as_array()?.clone();
                    if param.is_empty() || values.len() < 2 {
                        return None;
                    }
                    Some(TrialSweepSpec { param, values })
                });
                let req = TrialRequest {
                    card_id,
                    step_id: step_id.clone(),
                    overrides,
                    upstream_overrides,
                    downstream,
                    auto_upstream,
                    sweep,
                };
                match author_trial::run_step_trial(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    &bindings_path,
                    &card,
                    &default_inputs,
                    req,
                )
                .await
                {
                    Ok(exec) => {
                        let tid = exec.record.trial_id.clone();
                        author_agent::notify_bridge_trial_event(
                            self.host.runs_root(),
                            Some(&tid),
                            Some(&step_id),
                        );
                        let (detail, _) = author_trial::read_trial_detail(
                            self.host.runs_root(),
                            &tid,
                            true,
                            true,
                            true,
                        )
                        .map_err(|_| api_error("run.unavailable"))?;
                        Ok(detail)
                    }
                    Err(msg) => Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.failed", "message": msg}
                    })),
                }
            }
            Some("author_trial_list") => {
                let step_filter = raw["step_id"].as_str().filter(|s| !s.is_empty());
                let limit = raw["limit"].as_u64().unwrap_or(20).clamp(1, 50) as usize;
                Ok(author_trial::list_trials_summary(self.host.runs_root(), step_filter, limit))
            }
            Some("author_trial_read") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let include_logs = raw["include_logs"].as_bool().unwrap_or(true);
                let include_output = raw["include_output"].as_bool().unwrap_or(true);
                let include_images = raw["include_images"].as_bool().unwrap_or(true);
                match author_trial::read_trial_detail(
                    self.host.runs_root(),
                    trial_id,
                    include_logs,
                    include_output,
                    include_images,
                ) {
                    Ok((detail, _)) => Ok(detail),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "trial.not_found", "message": msg}})),
                }
            }
            Some("author_trial_annotate") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let image_index = raw["image_index"].as_u64().unwrap_or(0) as usize;
                let bbox = &raw["bbox"];
                let bbox_norm = BboxNorm {
                    x: bbox["x"].as_f64().unwrap_or(0.0),
                    y: bbox["y"].as_f64().unwrap_or(0.0),
                    w: bbox["w"].as_f64().unwrap_or(0.0),
                    h: bbox["h"].as_f64().unwrap_or(0.0),
                };
                let note = raw["note"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let author = raw["author"].as_str().unwrap_or("author");
                match author_trial::add_trial_annotation(
                    self.host.runs_root(),
                    trial_id,
                    image_index,
                    bbox_norm,
                    note,
                    author,
                ) {
                    Ok(ann) => {
                        author_agent::notify_bridge_trial_event(
                            self.host.runs_root(),
                            Some(trial_id),
                            Some(&ann.step_id),
                        );
                        Ok(json!({"ok": true, "annotation": ann}))
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "feedback.invalid", "message": msg}})),
                }
            }
            Some("author_trial_promote") => {
                let trial_id = raw["trial_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let step_id = raw["step_id"].as_str().filter(|s| !s.is_empty());
                let reason = raw["reason"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let approved_by = raw["approved_by"].as_str().unwrap_or("author");
                match author_trial::promote_trial_to_locked(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    trial_id,
                    step_id,
                    reason,
                    approved_by,
                ) {
                    Ok(res) => {
                        let sid = res["promoted"]["step_id"].as_str();
                        author_agent::notify_bridge_trial_event(self.host.runs_root(), Some(trial_id), sid);
                        Ok(res)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "trial.promote_failed", "message": msg}})),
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

    pub async fn shutdown(&self) -> bool {
        self.host.shutdown().await
    }
}
