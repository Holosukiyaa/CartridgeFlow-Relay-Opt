//! C3 外挂料仓、媒体仓与文档仓路由。

use super::*;

impl AuthorDesk {
    pub(super) fn is_vault_op(op: &str) -> bool {
        matches!(op, "author_vault_open" | "author_docs_vault_read" | "author_resolve_local_media" | "author_open_local_file" | "author_media_vault_list" | "author_media_vault_save" | "author_media_vault_mutate" | "author_relay_read" | "author_relay_scan_downloads" | "author_relay_submit_item" | "author_datastore_query" | "author_datastore_mutate" | "author_datastore_fetch_now")
    }

    pub(super) async fn handle_vault_op(&self, raw: &Value) -> Result<Value, ApiError> {
        match raw["op"].as_str() {
            Some("author_vault_open") => {
                let card_id = raw["card_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                let vault_id = raw["vault_id"].as_str().ok_or_else(|| api_error("input.invalid"))?;
                match actual::open_vault_without_server(
                    self.host.cards_root(),
                    self.host.runs_root(),
                    card_id,
                    vault_id,
                ) {
                    Ok(Some(val)) => Ok(val),
                    Ok(None) => match self.ensure_local_server() {
                        Ok(guard) => match guard.as_ref() {
                            Some(srv) => match srv.open_vault_url(card_id, vault_id) {
                                Ok(val) => Ok(val),
                                Err(msg) => Ok(json!({"ok": false, "error": {"code": "vault.not_found", "message": msg}})),
                            },
                            None => Ok(json!({"ok": false, "error": {"code": "vault.unavailable", "message": "本地资源服务未就绪"}})),
                        },
                        Err(msg) => Ok(json!({"ok": false, "error": {"code": "vault.unavailable", "message": msg}})),
                    },
                    Err(msg) => Ok(json!({"ok": false, "error": {"code": "vault.not_found", "message": msg}})),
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
            _ => Err(api_error("operation.denied")),
        }
    }
}
