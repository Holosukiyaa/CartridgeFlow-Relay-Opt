//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家、C3a 卡带编排与导出、
//! C3c 设计台透视与代理控制、C3d 节点试跑实验室以及 C3e 代理驱动与会话宿主，
//! 提供卡带结构审阅、三档自由度源码透视、可视化草稿编排、AI 原生可插拔引擎会话、外部 Agent 实时桥接与一键导出便携目录卡带包。

#[path = "../code/impl.rs"]
mod actual;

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
            Some("author_vault_open") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.ensure_local_server() {
                    Ok(guard) => match guard.as_ref().unwrap().open_vault_url(card_id, vault_id) {
                        Ok(val) => Ok(val),
                        Err(msg) => Ok(json!({"ok": false, "error": {"code": "vault.not_found", "message": msg}})),
                    },
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "vault.unavailable", "message": msg}})),
                }
            }
            Some("author_docs_vault_read") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let rel_path = raw["rel_path"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match actual::docs_vault_read(self.host.cards_root(), card_id, vault_id, rel_path) {
                    Ok(val) => Ok(val),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "docs_vault.read_failed", "message": msg}})),
                }
            }
            Some("author_resolve_local_media") => {
                let card_id = raw["card_id"].as_str().filter(|s| !s.trim().is_empty());
                let paths: Vec<String> = raw["paths"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                match self.ensure_local_server() {
                    Ok(guard) => Ok(guard.as_ref().unwrap().resolve_chat_media_batch(card_id, &paths)),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "media.unavailable", "message": msg}})),
                }
            }
            Some("author_open_local_file") => {
                let card_id = raw["card_id"].as_str().filter(|s| !s.trim().is_empty());
                let path = raw["path"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let reveal = raw["reveal"].as_bool().unwrap_or(false);
                match actual::open_local_file_in_os(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    card_id,
                    path,
                    reveal,
                ) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "file.open_failed", "message": msg}})),
                }
            }
            Some("author_media_vault_list") => {
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let card_id = raw["card_id"].as_str().filter(|s| !s.trim().is_empty());
                let category = raw["category"].as_str();
                let locked_only = raw["locked_only"].as_bool().unwrap_or(false);
                let q = raw["q"].as_str();
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::media_vault_list(
                    srv,
                    self.host.cards_root(),
                    self.host.runs_root(),
                    card_id,
                    vault_id,
                    category,
                    locked_only,
                    q,
                ) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "media_vault.list_failed", "message": msg}})),
                }
            }
            Some("author_media_vault_save") => {
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::media_vault_save(srv, self.host.cards_root(), self.host.runs_root(), &raw) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "media_vault.save_failed", "message": msg}})),
                }
            }
            Some("author_media_vault_mutate") => {
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::media_vault_mutate(srv, self.host.cards_root(), self.host.runs_root(), &raw) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "media_vault.mutate_failed", "message": msg}})),
                }
            }
            Some("author_relay_read") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let step_id = raw["step_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().filter(|s| !s.trim().is_empty());
                let ref_paths: Vec<String> = raw["ref_paths"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::relay_state_read(
                    srv,
                    self.host.cards_root(),
                    self.host.runs_root(),
                    card_id,
                    step_id,
                    vault_id,
                    &ref_paths,
                ) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "relay.read_failed", "message": msg}})),
                }
            }
            Some("author_relay_scan_downloads") => {
                let media_kind = raw["media_kind"].as_str();
                let limit = raw["limit"].as_u64().unwrap_or(20) as usize;
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::relay_scan_downloads(srv, media_kind, limit) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "relay.scan_failed", "message": msg}})),
                }
            }
            Some("author_relay_submit_item") => {
                let guard = self.ensure_local_server().ok();
                let srv = guard.as_ref().and_then(|g| g.as_ref());
                match actual::relay_submit_item(srv, self.host.cards_root(), self.host.runs_root(), &raw) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "relay.submit_failed", "message": msg}})),
                }
            }
            Some("author_datastore_query") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let cards_root = self.host.cards_root().to_path_buf();
                let runs_root = self.host.runs_root().to_path_buf();
                let params = raw.clone();
                match tokio::task::spawn_blocking(move || {
                    actual::query_datastore(&cards_root, &runs_root, &card_id, &vault_id, &params)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                {
                    Ok(val) => Ok(val),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "datastore.query_failed", "message": msg}})),
                }
            }
            Some("author_datastore_mutate") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let cards_root = self.host.cards_root().to_path_buf();
                let runs_root = self.host.runs_root().to_path_buf();
                let req_body = raw.clone();
                match tokio::task::spawn_blocking(move || {
                    actual::mutate_datastore(&cards_root, &runs_root, &card_id, &vault_id, &req_body)
                })
                .await
                .map_err(|_| api_error("run.unavailable"))?
                {
                    Ok(val) => {
                        self.agent_host.emit_bridge_update(0, "", None, None, None);
                        Ok(val)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "datastore.mutate_failed", "message": msg}})),
                }
            }
            Some("author_datastore_fetch_now") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let Some(bindings_path) = self.effective_bindings_path() else {
                    return Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.no_bindings", "message": "当前工作区尚未配置 bindings.json，无法拉取上游数据。"}
                    }));
                };
                let ws_hint = self.host.runs_root().parent().unwrap_or(self.host.runs_root());
                let binding = match actual::resolve_datastore_binding(
                    self.host.cards_root(),
                    ws_hint,
                    card_id,
                    vault_id,
                ) {
                    Ok(b) => b,
                    Err(msg) => {
                        return Ok(json!({"ok": false, "error": {"code": "datastore.invalid", "message": msg}}));
                    }
                };
                let Some(prod_card_id) = binding.producer_card.clone() else {
                    return Ok(json!({
                        "ok": false,
                        "error": {"code": "datastore.no_producer", "message": "该数据仓未关联上游采集卡带（producer_card）。"}
                    }));
                };
                let prod_step = binding.producer_step.clone().unwrap_or_else(|| "fetch_sources".to_owned());
                let prod_card_val = if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(&prod_card_id).cloned() {
                    extra["card"].clone()
                } else {
                    match self.host.request(json!({"op": "inspect", "card_id": &prod_card_id})).await {
                        Ok(v) => v["card"].clone(),
                        Err(_) => {
                            return Ok(json!({
                                "ok": false,
                                "error": {"code": "datastore.producer_missing", "message": format!("工作区中未找到上游采集卡带 `{prod_card_id}`。")}
                            }));
                        }
                    }
                };
                let mut default_inputs = serde_json::Map::new();
                if let Ok(cat) = self.host.request(json!({"op": "catalog"})).await {
                    if let Some(arr) = cat["cards"].as_array() {
                        if let Some(entry) = arr.iter().find(|c| c["id"].as_str() == Some(&prod_card_id)) {
                            if let Some(inps) = entry["inputs"].as_array() {
                                for inp in inps {
                                    if let Some(k) = inp["key"].as_str() {
                                        if let Some(def) = inp.get("default") {
                                            default_inputs.insert(k.to_owned(), def.clone());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let prod_card_dir = self.resolve_card_dir(&prod_card_id);
                let req = TrialRequest {
                    card_id: prod_card_id.clone(),
                    step_id: prod_step.clone(),
                    overrides: serde_json::Map::new(),
                    upstream_overrides: serde_json::Map::new(),
                    downstream: false,
                    auto_upstream: true,
                    sweep: None,
                    preset_id: None,
                    preset_name: None,
                    stop_after: None,
                    skipped_steps: BTreeMap::new(),
                    step_strategies: BTreeMap::new(),
                };
                match author_trial::run_step_trial(
                    &prod_card_dir,
                    self.host.runs_root(),
                    &bindings_path,
                    &prod_card_val,
                    &default_inputs,
                    req,
                )
                .await
                {
                    Ok(exec) => {
                        let primary_out = exec
                            .record
                            .steps
                            .iter()
                            .rev()
                            .find(|s| s.step_id == prod_step)
                            .and_then(|s| s.output.clone())
                            .unwrap_or(Value::Null);
                        let err_obj = if exec.record.ok {
                            Value::Null
                        } else {
                            json!({
                                "code": exec.record.error_code.clone().unwrap_or_else(|| "fetch.failed".to_owned()),
                                "message": exec.record.error_message.clone().unwrap_or_else(|| "上游采集执行失败".to_owned()),
                            })
                        };
                        Ok(json!({
                            "ok": exec.record.ok,
                            "trial_id": exec.record.trial_id,
                            "producer_card": prod_card_id,
                            "producer_step": prod_step,
                            "elapsed_ms": exec.record.elapsed_ms,
                            "output": primary_out,
                            "error": err_obj,
                        }))
                    }
                    Err(msg) => Ok(json!({
                        "ok": false,
                        "error": {"code": "datastore.fetch_failed", "message": msg}
                    })),
                }
            }
            Some("author_xray") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let card_val = if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id).cloned() {
                    extra["card"].clone()
                } else {
                    self.host
                        .request(json!({"op": "inspect", "card_id": card_id}))
                        .await?["card"]
                        .clone()
                };
                let card_dir = self.resolve_card_dir(card_id);
                Ok(author_agent::inspect_card_xray(&card_dir, &card_val))
            }
            Some("author_presets_list") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let card_val = if raw["card"].is_object() {
                    raw["card"].clone()
                } else if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id).cloned() {
                    extra["card"].clone()
                } else {
                    self.host
                        .request(json!({"op": "inspect", "card_id": card_id}))
                        .await?["card"]
                        .clone()
                };
                let card_dir = self.resolve_card_dir(card_id);
                Ok(author_agent::list_card_presets(&card_dir, &card_val))
            }
            Some("author_preset_compile") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let preset = raw.get("preset").filter(|v| v.is_object()).ok_or_else(|| api_error("input.invalid"))?;
                let card_val = if raw["card"].is_object() {
                    raw["card"].clone()
                } else if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id).cloned() {
                    extra["card"].clone()
                } else {
                    self.host
                        .request(json!({"op": "inspect", "card_id": card_id}))
                        .await?["card"]
                        .clone()
                };
                let card_dir = self.resolve_card_dir(card_id);
                match author_agent::compile_card_preset(&card_dir, &card_val, preset) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "preset.invalid", "message": msg}})),
                }
            }
            Some("author_preset_upsert") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let preset = raw.get("preset").filter(|v| v.is_object()).cloned().ok_or_else(|| api_error("input.invalid"))?;
                let set_default = raw["set_default"].as_bool().unwrap_or(false);
                let card_val = if raw["card"].is_object() {
                    raw["card"].clone()
                } else if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id).cloned() {
                    extra["card"].clone()
                } else {
                    self.host
                        .request(json!({"op": "inspect", "card_id": card_id}))
                        .await?["card"]
                        .clone()
                };
                let card_dir = self.resolve_card_dir(card_id);
                match author_agent::upsert_card_preset(&card_dir, self.host.runs_root(), &card_val, preset, set_default) {
                    Ok(v) => {
                        self.agent_host.emit_bridge_update(0, card_id, None, None, None);
                        Ok(v)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "preset.invalid", "message": msg}})),
                }
            }
            Some("author_preset_delete") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let preset_id = raw["preset_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let card_val = if raw["card"].is_object() {
                    raw["card"].clone()
                } else if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(card_id).cloned() {
                    extra["card"].clone()
                } else {
                    self.host
                        .request(json!({"op": "inspect", "card_id": card_id}))
                        .await?["card"]
                        .clone()
                };
                let card_dir = self.resolve_card_dir(card_id);
                match author_agent::delete_card_preset(&card_dir, self.host.runs_root(), &card_val, preset_id) {
                    Ok(v) => {
                        self.agent_host.emit_bridge_update(0, card_id, None, None, None);
                        Ok(v)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "preset.invalid", "message": msg}})),
                }
            }
            Some("author_read_code_file") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let rel_file = raw["file"].as_str().unwrap_or("server.py").to_owned();
                let symbol = raw["symbol"].as_str().map(str::to_owned);
                let line_hint = raw["line_hint"].as_u64().map(|n| n as usize);
                let card_dir = self.resolve_card_dir(card_id);
                match author_agent::read_card_code_file(
                    &card_dir,
                    &rel_file,
                    symbol.as_deref(),
                    line_hint,
                ) {
                    Ok(val) => Ok(val),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "code.unavailable", "message": msg}})),
                }
            }
            Some("author_agent_status") => {
                let active_card = if let Some(cid) = raw["card_id"].as_str().filter(|s| !s.is_empty()) {
                    if let Some(extra) = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner()).get(cid).cloned() {
                        Some(extra["card"].clone())
                    } else {
                        self.host
                            .request(json!({"op": "inspect", "card_id": cid}))
                            .await
                            .ok()
                            .map(|v| v["card"].clone())
                    }
                } else {
                    None
                };
                let xray_dir = raw["card_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|cid| self.resolve_card_dir(cid))
                    .unwrap_or_else(|| self.host.cards_root().to_path_buf());
                Ok(author_agent::read_bridge_status(
                    &self.config_path,
                    self.host.runs_root(),
                    &xray_dir,
                    active_card.as_ref(),
                ))
            }
            Some("author_slot_upsert") => {
                let slot_id = raw["slot_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let item_id = raw["item_id"].as_str();
                let content = raw["content"].clone();
                let card_dir = raw["card_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|cid| self.resolve_card_dir(cid))
                    .unwrap_or_else(|| self.host.cards_root().to_path_buf());
                let res = author_agent::upsert_slot_from_desk(
                    &card_dir,
                    self.host.runs_root(),
                    slot_id,
                    item_id,
                    content,
                )
                .map_err(|_| api_error("input.invalid"))?;
                self.agent_host.emit_bridge_update(0, "", None, None, None);
                Ok(res)
            }
            Some("author_sync_draft") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let draft = raw["draft"].clone();
                author_agent::sync_draft_from_desk(self.host.runs_root(), card_id, draft)
                    .map_err(|_| api_error("input.invalid"))
            }
            Some("author_step_trial") => {
                let Some(bindings_path) = self.effective_bindings_path() else {
                    return Ok(json!({
                        "ok": false,
                        "error": {"code": "trial.no_bindings", "message": "当前工作区尚未配置 bindings.json 真实执行工具。"}
                    }));
                };
                let step_id = raw["step_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let card = raw["card"].clone();
                if !card.is_object() {
                    return Err(api_error("input.invalid"));
                }
                let card_id = card["id"].as_str().unwrap_or("").to_owned();
                let card_dir = self.resolve_card_dir(&card_id);
                let mut default_inputs = raw["default_inputs"].as_object().cloned().unwrap_or_default();
                let preset_id_arg = raw["preset_id"].as_str().map(str::trim).filter(|s| !s.is_empty());
                let inline_preset = raw.get("preset").filter(|v| v.is_object());
                let explicit_stop_after = raw["stop_after"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let preset_bundle = match author_agent::resolve_preset_for_trial(
                    &card_dir,
                    &card,
                    preset_id_arg,
                    inline_preset,
                ) {
                    Ok(b) => b,
                    Err(msg) => {
                        return Ok(json!({
                            "ok": false,
                            "error": {"code": "preset.invalid", "message": msg}
                        }));
                    }
                };
                if let Some(ref bundle) = preset_bundle {
                    if let Some(pinps) = bundle["inputs"].as_object() {
                        for (k, v) in pinps {
                            default_inputs.insert(k.clone(), v.clone());
                        }
                    }
                }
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
                let preset_id = preset_bundle
                    .as_ref()
                    .and_then(|b| b["preset_id"].as_str())
                    .map(str::to_owned);
                let preset_name = preset_bundle
                    .as_ref()
                    .and_then(|b| b["preset_name"].as_str())
                    .map(str::to_owned);
                let stop_after = explicit_stop_after.or_else(|| {
                    preset_bundle
                        .as_ref()
                        .and_then(|b| b["stop_after"].as_str())
                        .map(str::to_owned)
                });
                let skipped_steps: BTreeMap<String, String> = preset_bundle
                    .as_ref()
                    .and_then(|b| b["skipped_map"].as_object())
                    .map(|m| {
                        m.iter()
                            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                            .collect()
                    })
                    .unwrap_or_default();
                let step_strategies: BTreeMap<String, Value> = preset_bundle
                    .as_ref()
                    .and_then(|b| b["step_strategies"].as_object())
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                let req = TrialRequest {
                    card_id: card_id.clone(),
                    step_id: step_id.clone(),
                    overrides,
                    upstream_overrides,
                    downstream,
                    auto_upstream,
                    sweep,
                    preset_id,
                    preset_name,
                    stop_after,
                    skipped_steps,
                    step_strategies,
                };
                match author_trial::run_step_trial(
                    &card_dir,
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
                        self.agent_host.emit_bridge_update(
                            0,
                            &card_id,
                            Some(step_id.clone()),
                            Some(tid.clone()),
                            Some(step_id.clone()),
                        );
                        let (mut detail, _) = author_trial::read_trial_detail(
                            self.host.runs_root(),
                            &tid,
                            true,
                            true,
                            true,
                        )
                        .map_err(|_| api_error("run.unavailable"))?;
                        self.enrich_trial_media(&mut detail);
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
                    Ok((mut detail, _)) => {
                        self.enrich_trial_media(&mut detail);
                        Ok(detail)
                    }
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
                        self.agent_host.emit_bridge_update(
                            0,
                            "",
                            Some(ann.step_id.clone()),
                            Some(trial_id.to_owned()),
                            Some(ann.step_id.clone()),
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

            // === C3e AI 原生设计台：可插拔代理驱动、会话账本与外弹特调 CLI ===
            Some("agent_drivers_list") => Ok(self.agent_host.list_drivers()),
            Some("agent_driver_save_custom") => {
                let manifest: AgentDriverManifest = serde_json::from_value(raw["driver"].clone())
                    .map_err(|_| api_error("input.invalid"))?;
                match self.agent_host.save_custom_driver(manifest) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "driver.invalid", "message": msg}})),
                }
            }
            Some("agent_driver_delete_custom") => {
                let driver_id = raw["driver_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.delete_custom_driver(driver_id) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "driver.invalid", "message": msg}})),
                }
            }
            Some("agent_session_list") => {
                let card_id = raw["card_id"].as_str().filter(|s| !s.is_empty());
                Ok(self.agent_host.list_sessions(card_id))
            }
            Some("agent_session_read") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let limit = raw["limit"].as_u64().unwrap_or(80).clamp(1, 200) as usize;
                match self.agent_host.read_session_messages(session_id, limit) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.not_found", "message": msg}})),
                }
            }
            Some("agent_session_start") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let branch_id = raw["branch_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                let handoff_from = raw["handoff_from_session_id"].as_str().filter(|s| !s.is_empty());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .start_session(ctx, driver_id, profile, branch_id, handoff_from)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.start_failed", "message": msg}})),
                }
            }
            Some("agent_session_resume") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let silent = raw["silent"].as_bool().unwrap_or(false);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self.agent_host.resume_session_with_mode(session_id, ctx, silent).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.resume_failed", "message": msg}})),
                }
            }
            Some("agent_session_fork") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let branch_id = raw["branch_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("exp-branch")
                    .to_owned();
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self.agent_host.fork_session(session_id, branch_id, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.fork_failed", "message": msg}})),
                }
            }
            Some("agent_session_restore_branch") => {
                let branch_id = raw["branch_id"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("main");
                let target_session_id = raw["target_session_id"].as_str().filter(|s| !s.trim().is_empty());
                let source_session_id = raw["source_session_id"].as_str().filter(|s| !s.trim().is_empty());
                let cutoff_message_id = raw["cutoff_message_id"].as_str().filter(|s| !s.trim().is_empty());
                let branch_summary = raw["branch_summary"].as_str().filter(|s| !s.trim().is_empty());
                let force_isolate = raw["force_isolate"].as_bool().unwrap_or(false);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .restore_branch_context(
                        branch_id,
                        target_session_id,
                        source_session_id,
                        cutoff_message_id,
                        branch_summary,
                        force_isolate,
                        ctx,
                    )
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.branch_restore_failed", "message": msg}})),
                }
            }
            Some("agent_session_switch_driver") => {
                let next_driver_id = raw["driver_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let from_session = raw["from_session_id"].as_str().filter(|s| !s.is_empty());
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .switch_driver(from_session, next_driver_id, profile, ctx)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.switch_failed", "message": msg}})),
                }
            }
            Some("agent_session_set_permission") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                match self.agent_host.update_session_permission(session_id, profile) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.not_found", "message": msg}})),
                }
            }
            Some("agent_session_stop") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                self.agent_host.stop_session(session_id).await;
                Ok(json!({"ok": true, "session_id": session_id}))
            }
            Some("agent_session_delete") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.delete_session(session_id).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "session.delete_failed", "message": msg}})),
                }
            }
            Some("agent_prompt_send") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let text = raw["text"].as_str().ok_or_else(|| api_error("input.invalid"))?.to_owned();
                let picked_context = raw.get("picked_context").filter(|v| !v.is_null()).cloned();
                let annotation_ids: Vec<String> = raw["annotation_ids"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                let attachments: Vec<PromptAttachment> = raw
                    .get("attachments")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let builtin_llm: Option<BuiltinLlmOverride> = raw
                    .get("builtin_llm")
                    .filter(|v| v.is_object())
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let draft_snapshot = raw.get("draft_snapshot").filter(|v| v.is_object()).cloned();
                let preset_snapshot = raw.get("preset_snapshot").filter(|v| v.is_object()).cloned();
                let latest_trial_id = raw["latest_trial_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let ctx = self.resolve_card_context(&raw, None).await?;
                let req = SendPromptRequest {
                    session_id,
                    text,
                    picked_context,
                    annotation_ids,
                    attachments,
                    builtin_llm,
                    draft_snapshot,
                    preset_snapshot,
                    latest_trial_id,
                };
                match self.agent_host.send_prompt(req, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.prompt_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_list") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self.agent_host.list_checkpoints(card_id) {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.list_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_save") => {
                let session_id = raw["session_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let kind = raw["kind"].as_str().unwrap_or("edit").to_owned();
                let title = raw["title"].as_str().unwrap_or("流程状态快照").to_owned();
                let detail = raw["detail"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let draft_snapshot = raw.get("draft_snapshot").filter(|v| v.is_object()).cloned();
                let preset_snapshot = raw.get("preset_snapshot").filter(|v| v.is_object()).cloned();
                let latest_trial_id = raw["latest_trial_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let ctx = self.resolve_card_context(&raw, None).await?;
                let req = SaveCheckpointRequest {
                    session_id,
                    kind,
                    title,
                    detail,
                    draft_snapshot,
                    preset_snapshot,
                    latest_trial_id,
                };
                match self.agent_host.save_checkpoint(req, ctx).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.save_failed", "message": msg}})),
                }
            }
            Some("agent_checkpoint_restore") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let checkpoint_id = raw["checkpoint_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let ctx = self.resolve_card_context(&raw, Some(card_id)).await?;
                match self
                    .agent_host
                    .restore_checkpoint(card_id, checkpoint_id, ctx)
                    .await
                {
                    Ok(v) => {
                        let card_path = self.resolve_card_dir(card_id).join("card.json");
                        if let Ok(live) = author_studio::inspect_live_card_file(&card_path) {
                            if let Some(dg) = live["digest"].as_str() {
                                let _ = actual::sync_card_digest_in_config(&self.config_path, card_id, dg);
                            }
                            let mut map = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(existing) = map.get_mut(card_id) {
                                existing["card"] = live["card"].clone();
                                existing["validation"] = live["validation"].clone();
                                existing["digest"] = live["digest"].clone();
                                existing["path"] = live["path"].clone();
                            } else {
                                map.insert(card_id.to_owned(), live);
                            }
                        } else if let Some(restored_card) = v.get("card").filter(|c| c.is_object()) {
                            let mut map = self.extra_cards.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(entry) = map.get_mut(card_id) {
                                entry["card"] = restored_card.clone();
                            }
                        }
                        Ok(v)
                    }
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "checkpoint.restore_failed", "message": msg}})),
                }
            }
            Some("agent_prompt_cancel") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let accepted = self.agent_host.cancel_prompt(session_id).await;
                Ok(json!({"ok": true, "accepted": accepted}))
            }
            Some("agent_permission_reply") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let request_id = raw["request_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let option_id = raw["option_id"].as_str();
                let resolved = self
                    .agent_host
                    .reply_permission(session_id, request_id, option_id)
                    .await;
                Ok(json!({"ok": true, "resolved": resolved}))
            }
            Some("agent_terminal_launch") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("antigravity");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let spawn_window = raw["spawn_window"].as_bool().unwrap_or(true);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .launch_terminal(session_id, driver_id, profile, ctx, spawn_window)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "terminal.launch_failed", "message": msg}})),
                }
            }
            Some("agent_commands_list") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                match self.agent_host.list_commands_and_meta(session_id, driver_id).await {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.commands_failed", "message": msg}})),
                }
            }
            Some("agent_slash_exec") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("cf-builtin");
                let session_id = raw["session_id"].as_str().filter(|s| !s.is_empty());
                let command = raw["command"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let spawn_window = raw["spawn_window"].as_bool().unwrap_or(true);
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .exec_slash_command(session_id, driver_id, command, ctx, spawn_window)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.slash_failed", "message": msg}})),
                }
            }
            Some("agent_session_set_config") => {
                let session_id = raw["session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let kind = raw["kind"].as_str().unwrap_or("model");
                let config_id = raw["config_id"].as_str().filter(|s| !s.is_empty());
                let value = raw["value"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match self
                    .agent_host
                    .set_session_config(session_id, kind, config_id, value)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.config_failed", "message": msg}})),
                }
            }
            Some("agent_session_attach_native") => {
                let driver_id = raw["driver_id"].as_str().unwrap_or("antigravity");
                let native_id = raw["native_session_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let profile = PermissionProfile::from_str_opt(raw["permission_profile"].as_str());
                let title = raw["title"].as_str().filter(|s| !s.is_empty());
                let ctx = self.resolve_card_context(&raw, None).await?;
                match self
                    .agent_host
                    .attach_native_session(ctx, driver_id, native_id, profile, title)
                    .await
                {
                    Ok(v) => Ok(v),
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "agent.attach_failed", "message": msg}})),
                }
            }
            _ => self.host.request(raw).await,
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
