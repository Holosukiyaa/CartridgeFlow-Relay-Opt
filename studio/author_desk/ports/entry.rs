//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家、C3a 卡带编排与导出、
//! C3c 设计台透视与代理控制、C3d 节点试跑实验室以及 C3e 代理驱动与会话宿主，
//! 提供卡带结构审阅、三档自由度源码透视、可视化草稿编排、AI 原生可插拔引擎会话、外部 Agent 实时桥接与一键导出便携目录卡带包。

#[path = "../code/impl.rs"]
mod actual;
mod ops_agent;
mod ops_trials;
mod ops_vaults;

use crate::{
    agent_host::{
        AgentDriverManifest, AgentHost, AgentUiEvent, BuiltinLlmOverride, CfCardContext,
        PermissionProfile, PromptAttachment, SaveCheckpointRequest, SendPromptRequest,
    },
    author_agent,
    author_studio::{self, DraftPackageSpec},
    author_trial::{self, BboxNorm, TrialRequest, TrialSweepSpec},
    desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

pub use actual::{WINDOW_LABEL, is_allowed_author_path};

#[derive(Clone)]
pub struct AuthorDesk {
    host: DesktopHost,
    agent_host: AgentHost,
    config_path: PathBuf,
    extra_cards: Arc<Mutex<BTreeMap<String, Value>>>,
    deleted_cards: Arc<Mutex<BTreeSet<String>>>,
    dynamic_bindings: Arc<Mutex<Option<PathBuf>>>,
    local_server: Arc<Mutex<Option<actual::AuthorLocalServer>>>,
}

impl AuthorDesk {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let host = DesktopHost::open(config_path, DesktopRole::Author)?;
        let abs = config_path.canonicalize().unwrap_or_else(|_| config_path.to_path_buf());
        let agent_host = AgentHost::open(
            abs.clone(),
            host.cards_root().to_path_buf(),
            host.runs_root().to_path_buf(),
        );
        Ok(Self {
            host,
            agent_host,
            config_path: abs,
            extra_cards: Arc::new(Mutex::new(BTreeMap::new())),
            deleted_cards: Arc::new(Mutex::new(BTreeSet::new())),
            dynamic_bindings: Arc::new(Mutex::new(None)),
            local_server: Arc::new(Mutex::new(None)),
        })
    }

    fn effective_bindings_path(&self) -> Option<PathBuf> {
        if let Some(p) = self.dynamic_bindings.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            if p.is_file() {
                return Some(p);
            }
        }
        self.host.bindings_path()
    }

    fn resolve_card_dir(&self, card_id: &str) -> PathBuf {
        let sub = self.host.cards_root().join(card_id);
        if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
            return sub;
        }
        self.host.cards_root().to_path_buf()
    }

    fn ensure_local_server(&self) -> Result<std::sync::MutexGuard<'_, Option<actual::AuthorLocalServer>>, String> {
        let mut guard = self.local_server.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let srv = actual::AuthorLocalServer::start(
                self.host.cards_root().to_path_buf(),
                self.host.runs_root().to_path_buf(),
            )?;
            *guard = Some(srv);
        }
        Ok(guard)
    }

    fn enrich_trial_media(&self, detail: &mut Value) {
        let Ok(guard) = self.ensure_local_server() else {
            return;
        };
        let Some(ref srv) = *guard else {
            return;
        };
        let mut search_dirs = vec![
            self.host.cards_root().to_path_buf(),
            self.host.runs_root().to_path_buf(),
            actual::relay_store_root(self.host.runs_root()),
        ];
        if let Some(parent) = self.host.runs_root().parent() {
            search_dirs.push(parent.join("vaults"));
        }
        if let Some(cid) = detail["card_id"].as_str().filter(|s| !s.is_empty()) {
            search_dirs.push(self.resolve_card_dir(cid));
            if let Ok(rdir) = actual::relay_card_dir(self.host.runs_root(), cid) {
                search_dirs.push(rdir.join("assets"));
            }
        }
        let links = srv.register_trial_media(detail, &search_dirs);
        if !links.is_empty() {
            detail["media_links"] = Value::Array(links);
        }
    }

    fn exports_parent_dir(&self) -> PathBuf {
        let runs_root = self.host.runs_root();
        let name = runs_root
            .file_name()
            .map(|n| format!("{}-exports", n.to_string_lossy()))
            .unwrap_or_else(|| "relay-exports".to_owned());
        runs_root.parent().unwrap_or(runs_root).join(name)
    }

    async fn resolve_card_context(
        &self,
        raw: &Value,
        fallback_card_id: Option<&str>,
    ) -> Result<CfCardContext, ApiError> {
        let active_step_id = raw["active_step_id"]
            .as_str()
            .or_else(|| raw["step_id"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let branch_name = raw["branch_name"]
            .as_str()
            .or_else(|| raw["branch_id"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);

        if raw["card"].is_object() && raw["card"]["id"].is_string() {
            return Ok(self.agent_host.build_card_context(
                raw["card"].clone(),
                active_step_id,
                branch_name,
            ));
        }

        let card_id = raw["card_id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or(fallback_card_id)
            .ok_or_else(|| api_error("input.invalid"))?;
        if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id) {
            return Ok(self.agent_host.build_card_context(
                extra["card"].clone(),
                active_step_id,
                branch_name,
            ));
        }
        let inspected = self
            .host
            .request(json!({"op": "inspect", "card_id": card_id}))
            .await?;
        Ok(self.agent_host.build_card_context(
            inspected["card"].clone(),
            active_step_id,
            branch_name,
        ))
    }

    pub async fn handle_request(&self, window_label: &str, raw: Value) -> Result<Value, ApiError> {
        if !actual::window_label_matches(window_label) {
            return Err(api_error("operation.denied"));
        }
        match raw["op"].as_str() {
            Some("catalog") => {
                let mut res = self.host.request(raw).await?;
                let deleted = self
                    .deleted_cards
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let extras: Vec<Value> = self
                    .extra_cards
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .values()
                    .filter_map(|v| v.get("card_entry").cloned())
                    .collect();
                if let Some(arr) = res["cards"].as_array_mut() {
                    arr.retain(|c| c["id"].as_str().is_none_or(|cid| !deleted.contains(cid)));
                    for ex in extras {
                        let cid = ex["id"].as_str().unwrap_or("");
                        if !cid.is_empty()
                            && !deleted.contains(cid)
                            && !arr.iter().any(|c| c["id"].as_str() == Some(cid))
                        {
                            arr.push(ex);
                        }
                    }
                }
                res["has_bindings"] = json!(self.effective_bindings_path().is_some());
                Ok(res)
            }
            Some("inspect") => {
                if let Some(cid) = raw["card_id"].as_str() {
                    if self
                        .deleted_cards
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .contains(cid)
                    {
                        return Err(api_error("card.not_found"));
                    }
                    if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(cid).cloned() {
                        return Ok(json!({
                            "card": extra["card"],
                            "validation": extra["validation"],
                            "digest": extra["digest"],
                            "path": extra["path"],
                        }));
                    }
                }
                match self.host.request(raw.clone()).await {
                    Ok(v) => Ok(v),
                    Err(err) if err.code == "card.changed" => {
                        if let Some(cid) = raw["card_id"].as_str() {
                            let card_path = self.resolve_card_dir(cid).join("card.json");
                            if let Ok(live) = author_studio::inspect_live_card_file(&card_path) {
                                if let Some(dg) = live["digest"].as_str() {
                                    let _ = actual::sync_card_digest_in_config(&self.config_path, cid, dg);
                                }
                                let mut map = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some(existing) = map.get_mut(cid) {
                                    existing["card"] = live["card"].clone();
                                    existing["validation"] = live["validation"].clone();
                                    existing["digest"] = live["digest"].clone();
                                    existing["path"] = live["path"].clone();
                                } else {
                                    map.insert(cid.to_owned(), live.clone());
                                }
                                return Ok(live);
                            }
                        }
                        Err(err)
                    }
                    Err(err) => Err(err),
                }
            }
            Some("author_validate_draft") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                Ok(author_studio::validate_draft(&spec, None))
            }
            Some("author_export_package") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                let card_id = spec.card["id"].as_str().unwrap_or("");
                let cards_root = self.resolve_card_dir(card_id);
                let exports_dir = self.exports_parent_dir();
                tokio::task::spawn_blocking(move || {
                    author_studio::export_portable_package(&spec, &cards_root, &exports_dir, None)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                .map_err(|_| api_error("input.invalid"))
            }
            Some("author_deploy_to_runtime") => {
                let spec: DraftPackageSpec =
                    serde_json::from_value(raw["draft"].clone()).map_err(|_| api_error("input.invalid"))?;
                let card_id = spec.card["id"].as_str().unwrap_or("");
                let source_card_dir = self.resolve_card_dir(card_id);
                let author_cfg = self.config_path.clone();
                let author_bindings = self.effective_bindings_path();
                let explicit_rt = raw["runtime_config"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from);
                match tokio::task::spawn_blocking(move || {
                    author_studio::deploy_draft_to_runtime(
                        &spec,
                        &source_card_dir,
                        &author_cfg,
                        author_bindings.as_deref(),
                        explicit_rt.as_deref(),
                        None,
                    )
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                {
                    Ok(val) => Ok(val),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "deploy.failed", "message": msg}})),
                }
            }
            Some("author_card_scaffold") => {
                let title = raw["title"].as_str().unwrap_or("").to_owned();
                let goal = raw["goal"].as_str().unwrap_or("").to_owned();
                let card_id_opt = raw["card_id"].as_str().map(str::to_owned);
                let author_cfg = self.config_path.clone();
                let cards_root = self.host.cards_root().to_path_buf();
                let existing_b = self.effective_bindings_path();
                match tokio::task::spawn_blocking(move || {
                    author_studio::scaffold_starter_card(
                        &author_cfg,
                        &cards_root,
                        existing_b.as_deref(),
                        card_id_opt.as_deref(),
                        &title,
                        &goal,
                    )
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                {
                    Ok(res) => {
                        if let Some(cid) = res["card_id"].as_str() {
                            self.deleted_cards
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .remove(cid);
                            self.extra_cards
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .insert(cid.to_owned(), res.clone());
                        }
                        if let Some(bp) = res["bindings_path"].as_str() {
                            *self.dynamic_bindings.lock().unwrap_or_else(|e| e.into_inner()) = Some(PathBuf::from(bp));
                        }
                        Ok(res)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "scaffold.failed", "message": msg}})),
                }
            }
            Some("author_card_delete") => {
                let card_id = raw["card_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| api_error("input.invalid"))?
                    .to_owned();
                let removed_sessions = match self.agent_host.delete_sessions_for_card(&card_id).await {
                    Ok(n) => n,
                    Err(msg) => {
                        return Ok(json!({"ok": false, "error": {"code": "card.delete_failed", "message": msg}}));
                    }
                };
                let author_cfg = self.config_path.clone();
                let cards_root = self.host.cards_root().to_path_buf();
                let existing_b = self.effective_bindings_path();
                let cid_for_task = card_id.clone();
                match tokio::task::spawn_blocking(move || {
                    author_studio::delete_card_from_workspace(
                        &author_cfg,
                        &cards_root,
                        existing_b.as_deref(),
                        &cid_for_task,
                    )
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                {
                    Ok(mut res) => {
                        self.extra_cards
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .remove(&card_id);
                        self.deleted_cards
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(card_id);
                        res["removed_sessions"] = json!(removed_sessions);
                        Ok(res)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "card.delete_failed", "message": msg}})),
                }
            }
            other => {
                if let Some(op) = other {
                    if Self::is_vault_op(op) {
                        return self.handle_vault_op(&raw).await;
                    }
                    if Self::is_trial_op(op) {
                        return self.handle_trial_op(&raw).await;
                    }
                    if Self::is_agent_op(op) {
                        return self.handle_agent_op(&raw).await;
                    }
                }
                self.host.request(raw).await
            }
        }
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.host.subscribe_events()
    }

    pub fn subscribe_agent_events(&self) -> broadcast::Receiver<AgentUiEvent> {
        self.agent_host.subscribe()
    }

    pub fn start_scheduler(&self) {
        self.host.start_scheduler();
    }

    pub async fn shutdown(&self) -> bool {
        if let Some(ref srv) = *self.local_server.lock().unwrap_or_else(|e| e.into_inner()) {
            srv.shutdown();
        }
        self.agent_host.shutdown_all().await;
        self.host.shutdown().await
    }
}
