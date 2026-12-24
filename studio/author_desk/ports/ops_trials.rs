//! C3 透视、预设、外部 Agent 桥接与试跑实验室路由。

use super::*;

impl AuthorDesk {
    pub(super) fn is_trial_op(op: &str) -> bool {
        matches!(op, "author_xray" | "author_presets_list" | "author_preset_compile" | "author_preset_upsert" | "author_preset_delete" | "author_read_code_file" | "author_agent_status" | "author_slot_upsert" | "author_sync_draft" | "author_step_trial" | "author_trial_list" | "author_trial_read" | "author_trial_annotate" | "author_trial_promote")
    }

    pub(super) async fn handle_trial_op(&self, raw: &Value) -> Result<Value, ApiError> {
        match raw["op"].as_str() {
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
                let reason = raw["reason"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("作者设计台转正锁定");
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
            _ => Err(api_error("operation.denied")),
        }
    }
}
