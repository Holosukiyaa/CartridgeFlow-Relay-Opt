//! C3c 作者设计台外部 Agent stdio MCP 服务端。

use super::*;

struct AuthorMcpServer {
    ws: Arc<AuthorWorkspace>,
    client_name: Arc<Mutex<String>>,
    trial_lock: Arc<tokio::sync::Mutex<()>>,
}

impl AuthorMcpServer {
    fn resolve_card_dir(&self, card_id: &str) -> PathBuf {
        self.ws.resolve_card_dir(card_id)
    }

    fn client(&self) -> String {
        self.client_name
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "MCP Agent".to_owned())
    }

    fn ok_result(payload: Value) -> CallToolResponse {
        CallToolResult::structured(payload).into()
    }

    fn ok_result_with_images(
        payload: Value,
        images: &[author_trial::LoadedPreviewImage],
        is_error: bool,
    ) -> CallToolResponse {
        let mut res = if is_error {
            CallToolResult::structured_error(payload)
        } else {
            CallToolResult::structured(payload)
        };
        for img in images {
            res.content.push(ContentBlock::image(
                img.base64_data.clone(),
                img.meta.media_type.clone(),
            ));
        }
        res.into()
    }

    fn err_result(code: &str, message: impl Into<String>, next_hint: &str) -> CallToolResponse {
        CallToolResult::structured_error(json!({
            "ok": false,
            "error": {"code": code, "message": message.into()},
            "next_hint": next_hint
        }))
        .into()
    }

    fn handle_overview(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let card_id = args.get("card_id").and_then(Value::as_str);
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let entry = match self.ws.resolve_card_entry(card_id) {
            Ok(e) => e,
            Err(e) => return Self::err_result("card.not_found", e, "Omit card_id to inspect the active card."),
        };
        let inspected = match self.ws.inspect_card(entry) {
            Ok(v) => v,
            Err(e) => return Self::err_result("card.invalid", e, "Fix card.json before continuing."),
        };
        let draft = match self.ws.load_or_init_draft(&state, entry["id"].as_str()) {
            Ok(d) => d,
            Err(e) => return Self::err_result("draft.init_failed", e, "Retry cf_desk_overview."),
        };
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        let xray = actual::build_card_xray(&card_dir, &draft.card);
        let steps_brief: Vec<Value> = inspected["validation"]["plan"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|sid| {
                let s = &xray["steps"][sid];
                json!({
                    "step_id": sid,
                    "freedom": s["freedom"],
                    "label": s["label"],
                    "summary": s["summary"],
                    "tool": s["tool_name"],
                    "slot_ids": s["slot_ids"],
                })
            })
            .collect();
        let slots_brief: Vec<Value> = xray["slots"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|sl| {
                let item_ids: Vec<&str> = sl["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|i| i["id"].as_str())
                    .collect();
                json!({
                    "slot_id": sl["id"],
                    "title": sl["title"],
                    "kind": sl["kind"],
                    "input_key": sl["input_key"],
                    "existing_items": item_ids,
                    "description": sl["description"],
                })
            })
            .collect();

        let active_id = entry["id"].as_str().unwrap_or("").to_owned();
        state.active_card_id = active_id.clone();
        if state.draft.is_none() {
            state.draft = serde_json::to_value(&draft).ok();
        }
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "cf_desk_overview",
            true,
            format!("读取卡带 {active_id} 总览与插槽清单"),
            Some(active_id),
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);

        let view_inputs_json: Vec<Value> = draft
            .view_inputs
            .iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect();
        let ux_lint = actual::audit_card_ux_contract(&card_dir, &draft.card, &view_inputs_json);
        let overview_hint = if ux_lint["issue_count"].as_u64().unwrap_or(0) > 0 {
            format!(
                "{} Call cf_slot_read(slot_id) or cf_step_xray(step_id) to inspect details.",
                ux_lint["fix_hint"].as_str().unwrap_or("")
            )
        } else {
            "Call cf_slot_read(slot_id) to inspect sample JSON & schema before writing a slot item, or cf_step_xray(step_id) to inspect step source code.".to_owned()
        };

        Self::ok_result(json!({
            "ok": true,
            "active_card": {
                "id": draft.card["id"],
                "title": draft.card["title"],
                "plan": inspected["validation"]["plan"],
                "digest": inspected["validation"]["digest"],
            },
            "steps": steps_brief,
            "slots": slots_brief,
            "draft_inputs": draft.view_inputs,
            "draft_export_name": draft.export_name,
            "ux_lint": ux_lint,
            "next_hint": overview_hint
        }))
    }

    fn handle_step_xray(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let Some(step_id) = args.get("step_id").and_then(Value::as_str) else {
            return Self::err_result("input.invalid", "Missing required parameter: step_id", "Call cf_desk_overview to list step_ids.");
        };
        let card_id = args.get("card_id").and_then(Value::as_str);
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let draft = match self.ws.load_or_init_draft(&state, card_id) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        let xray = actual::build_card_xray(&card_dir, &draft.card);
        let Some(step_info) = xray["steps"].get(step_id) else {
            return Self::err_result(
                "step.not_found",
                format!("Step `{step_id}` not found"),
                "Call cf_desk_overview to inspect valid step_id values.",
            );
        };
        state.highlighted_step_id = Some(step_id.to_owned());
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "cf_step_xray",
            true,
            format!("透视步骤 {step_id} 内部源码与契约"),
            Some(step_id.to_owned()),
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
        Self::ok_result(json!({
            "ok": true,
            "step": step_info,
            "next_hint": "If this step links to a slot_id, call cf_slot_read(slot_id) to view its schema and sample JSON."
        }))
    }

    fn handle_slot_read(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let Some(slot_id) = args.get("slot_id").and_then(Value::as_str) else {
            return Self::err_result("input.invalid", "Missing required parameter: slot_id", "Call cf_desk_overview to list slot_ids.");
        };
        let item_filter = args.get("item_id").and_then(Value::as_str);
        let card_id = args.get("card_id").and_then(Value::as_str);
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let draft = match self.ws.load_or_init_draft(&state, card_id) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        let xray = actual::build_card_xray(&card_dir, &draft.card);
        let Some(slot) = xray["slots"]
            .as_array()
            .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(slot_id)))
        else {
            return Self::err_result(
                "slot.not_found",
                format!("Slot `{slot_id}` not found"),
                "Call cf_desk_overview to inspect available slot_ids.",
            );
        };
        let items: Vec<Value> = slot["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| item_filter.map(|f| i["id"].as_str() == Some(f)).unwrap_or(true))
            .cloned()
            .collect();

        state.highlighted_slot_id = Some(slot_id.to_owned());
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "cf_slot_read",
            true,
            format!("读取插槽 {slot_id} 契约与样例（{} 项）", items.len()),
            Some(slot_id.to_owned()),
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
        Self::ok_result(json!({
            "ok": true,
            "slot": {
                "id": slot["id"],
                "title": slot["title"],
                "kind": slot["kind"],
                "dir": slot["dir"],
                "file": slot["file"],
                "input_key": slot["input_key"],
                "description": slot["description"],
                "required_keys": slot["required_keys"],
                "rgb_keys": slot["rgb_keys"],
                "enum_values": slot["enum_values"],
                "field_hints": slot["field_hints"],
                "vibe_guidance": slot["vibe_guidance"],
                "items": items
            },
            "next_hint": "Call cf_slot_upsert(slot_id, item_id, content, set_as_default) with a JSON object satisfying required_keys, rgb_keys, and enum_values."
        }))
    }

    fn handle_slot_upsert(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let Some(slot_id) = args.get("slot_id").and_then(Value::as_str) else {
            return Self::err_result("input.invalid", "Missing required parameter: slot_id", "Call cf_desk_overview first.");
        };
        let Some(content) = args.get("content").cloned() else {
            return Self::err_result("input.invalid", "Missing required parameter: content", "Call cf_slot_read to inspect required JSON fields.");
        };
        let item_id = args.get("item_id").and_then(Value::as_str);
        let set_as_default = args
            .get("set_as_default")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let active_cid = self.ws.resolve_active_card_id(&state, args.get("card_id").and_then(Value::as_str));
        let card_dir = self.resolve_card_dir(&active_cid);
        let written = match actual::validate_and_write_slot_item(&card_dir, slot_id, item_id, content) {
            Ok(v) => v,
            Err(err) => {
                actual::record_agent_action(&mut state, &self.client(), "cf_slot_upsert", false, format!("写入插槽 {slot_id} 被拒：{err}"), Some(slot_id.to_owned()));
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                return Self::err_result("slot.invalid", err, "Fix the field error and call cf_slot_upsert again.");
            }
        };

        // 同步更新共享草稿中对应 input_key 的 choices 与可选 default，实时反映到设计台 UI
        let final_id = written["item_id"].as_str().unwrap_or("").to_owned();
        if let Ok(mut draft) = self.ws.load_or_init_draft(&state, None) {
            if let Some(input_key) = written["input_key"].as_str() {
                if let Some(inp) = draft.view_inputs.iter_mut().find(|i| i.key == input_key) {
                    if !final_id.is_empty() && !inp.choices.iter().any(|c| c == &final_id) {
                        inp.choices.push(final_id.clone());
                    }
                    if set_as_default && !final_id.is_empty() {
                        inp.default = final_id.clone();
                    }
                }
            }
            state.active_card_id = draft.card["id"].as_str().unwrap_or("").to_owned();
            state.draft = serde_json::to_value(&draft).ok();
        }
        state.highlighted_slot_id = Some(slot_id.to_owned());
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "cf_slot_upsert",
            true,
            format!(
                "写入插槽 {slot_id}/{final_id}{}",
                if set_as_default { " 并设为默认" } else { "" }
            ),
            Some(final_id.clone()),
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);

        Self::ok_result(json!({
            "ok": true,
            "written": written,
            "set_as_default": set_as_default,
            "revision": state.revision,
            "next_hint": "Call cf_draft_update to adjust input public/fixed boundaries or metadata, or call cf_validate_and_export(export=true) to verify and package."
        }))
    }

    fn handle_draft_update(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let mut draft = match self.ws.load_or_init_draft(&state, None) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };

        let mut changes = Vec::new();
        if let Some(title) = args.get("title").and_then(Value::as_str) {
            draft.card["title"] = Value::String(title.trim().to_owned());
            changes.push(format!("标题={}", title.trim()));
        }
        if let Some(export_name) = args.get("export_name").and_then(Value::as_str) {
            draft.export_name = Some(export_name.trim().to_owned());
            changes.push(format!("导出名={}", export_name.trim()));
        }
        if let Some(note) = args.get("steward_note").and_then(Value::as_str) {
            draft.steward_note = if note.trim().is_empty() {
                None
            } else {
                Some(note.trim().to_owned())
            };
            changes.push("更新管家关注点".to_owned());
        }
        if let Some(updates) = args.get("input_updates").and_then(Value::as_array) {
            for upd in updates {
                let Some(key) = upd["key"].as_str() else {
                    continue;
                };
                if let Some(inp) = draft.view_inputs.iter_mut().find(|i| i.key == key) {
                    if let Some(pub_flag) = upd.get("public").and_then(Value::as_bool) {
                        inp.public = pub_flag;
                        changes.push(format!("{key}:{}", if pub_flag { "公开" } else { "锁定" }));
                    }
                    if let Some(def_val) = upd.get("default").and_then(Value::as_str) {
                        inp.default = def_val.to_owned();
                        changes.push(format!("{key}={def_val}"));
                    }
                    if let Some(lbl) = upd.get("label").and_then(Value::as_str) {
                        inp.label = lbl.to_owned();
                    }
                    if let Some(choices) = upd.get("choices").and_then(Value::as_array) {
                        inp.choices = choices
                            .iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect();
                    }
                } else {
                    return Self::err_result(
                        "input.unknown_key",
                        format!("Input key `{key}` does not exist in current draft"),
                        "Check draft_inputs from cf_desk_overview for valid keys.",
                    );
                }
            }
        }
        if let Some(add) = args.get("add_step").and_then(Value::as_object) {
            let new_id = add.get("id").and_then(Value::as_str).unwrap_or("").trim();
            let tool = add.get("tool").and_then(Value::as_str).unwrap_or("").trim();
            if !safe_fs::is_valid_request_id(new_id) || tool.is_empty() {
                return Self::err_result("step.invalid", "add_step requires valid id and tool alias", "Provide ASCII step id and existing tool alias.");
            }
            let mut step_args = serde_json::Map::new();
            if let Some(dep) = add.get("dep_step").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                step_args.insert("prev".to_owned(), json!({"step": dep}));
            }
            if let Some(steps) = draft.card["steps"].as_array_mut() {
                steps.push(json!({"id": new_id, "tool": tool, "args": step_args}));
            }
            state.highlighted_step_id = Some(new_id.to_owned());
            changes.push(format!("新增步骤 {new_id}"));
        }
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        if let Some(preset_val) = args.get("preset_upsert").filter(|v| v.is_object()) {
            let set_default = args.get("preset_set_default").and_then(Value::as_bool).unwrap_or(false);
            let pid = preset_val["id"].as_str().unwrap_or("preset").to_owned();
            if let Err(err) = actual::upsert_preset_item(&card_dir, &draft.card, preset_val.clone(), set_default) {
                return Self::err_result("preset.invalid", err, "Fix preset fields or stop_after/bypass validity and retry.");
            }
            changes.push(format!("更新预设 {pid}"));
        }
        if let Some(del_pid) = args.get("preset_delete").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            if let Err(err) = actual::delete_preset_item(&card_dir, &draft.card, del_pid.trim()) {
                return Self::err_result("preset.invalid", err, "Check available preset IDs from cf_desk_overview.");
            }
            changes.push(format!("删除预设 {}", del_pid.trim()));
        }

        let validation = author_studio::validate_draft(&draft, None);
        let active_id = draft.card["id"].as_str().unwrap_or("").to_owned();
        state.active_card_id = active_id.clone();
        state.draft = serde_json::to_value(&draft).ok();
        state.last_validation = Some(validation.clone());
        let summary = if changes.is_empty() {
            "同步草稿".to_owned()
        } else {
            format!("修改草稿（{}）", changes.join("，"))
        };
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "cf_draft_update",
            validation["valid"] == true,
            summary,
            Some(active_id),
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);

        Self::ok_result(json!({
            "ok": true,
            "revision": state.revision,
            "validation": validation,
            "draft_inputs": draft.view_inputs,
            "draft_export_name": draft.export_name,
            "next_hint": "Call cf_validate_and_export(export=true) to produce a C2a-verified portable cartridge package."
        }))
    }

    fn handle_validate_and_export(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let do_export = args.get("export").and_then(Value::as_bool).unwrap_or(false);
        let export_name = args.get("export_name").and_then(Value::as_str);

        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let mut draft = match self.ws.load_or_init_draft(&state, None) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };
        if let Some(name) = export_name.filter(|s| !s.trim().is_empty()) {
            draft.export_name = Some(name.trim().to_owned());
        }

        let validation = author_studio::validate_draft(&draft, None);
        state.last_validation = Some(validation.clone());
        if validation["valid"] != true {
            actual::record_agent_action(
                &mut state,
                &self.client(),
                "cf_validate_and_export",
                false,
                format!("C1 校验拦截：{}", validation["error"]["code"].as_str().unwrap_or("invalid")),
                None,
            );
            let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
            return Self::err_result(
                validation["error"]["code"].as_str().unwrap_or("draft.invalid"),
                validation["error"]["message"].as_str().unwrap_or("Draft failed validation"),
                "Fix the validation issue via cf_draft_update and retry.",
            );
        }

        let view_inputs_json: Vec<Value> = draft
            .view_inputs
            .iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect();
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        let ux_lint = actual::audit_card_ux_contract(&card_dir, &draft.card, &view_inputs_json);
        let ux_fix = ux_lint["fix_hint"].as_str().unwrap_or("");

        if !do_export {
            state.draft = serde_json::to_value(&draft).ok();
            actual::record_agent_action(
                &mut state,
                &self.client(),
                "cf_validate_and_export",
                true,
                "C1 规则与公开视图校验通过",
                None,
            );
            let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
            let next_hint = if !ux_fix.is_empty() {
                format!("{ux_fix} Fix ux_lint issues before exporting.")
            } else {
                "Call cf_validate_and_export(export=true) to write and C2a-verify the portable package.".to_owned()
            };
            return Self::ok_result(json!({
                "ok": true,
                "exported": false,
                "validation": validation,
                "ux_lint": ux_lint,
                "next_hint": next_hint
            }));
        }

        match author_studio::export_portable_package(&draft, &card_dir, &self.ws.exports_root, None) {
            Ok(exported) => {
                state.draft = serde_json::to_value(&draft).ok();
                state.last_export = Some(exported.clone());
                actual::record_agent_action(
                    &mut state,
                    &self.client(),
                    "cf_validate_and_export",
                    true,
                    format!(
                        "导出便携包 {}（C2a 复验通过）",
                        exported["folder_name"].as_str().unwrap_or("")
                    ),
                    exported["folder_name"].as_str().map(str::to_owned),
                );
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                let next_hint = if !ux_fix.is_empty() {
                    format!("{ux_fix} Also report exported folder & package_digest to the user.")
                } else {
                    "Done! Report the exported folder, package_digest, and included files to the user.".to_owned()
                };
                Self::ok_result(json!({
                    "ok": true,
                    "exported": true,
                    "export_dir": exported["export_dir"],
                    "folder_name": exported["folder_name"],
                    "package_digest": exported["package_digest"],
                    "card_digest": exported["card_digest"],
                    "c2a_verified": exported["c2a_verified"],
                    "files": exported["files"],
                    "plan": exported["plan"],
                    "ux_lint": ux_lint,
                    "next_hint": next_hint
                }))
            }
            Err(err) => {
                actual::record_agent_action(
                    &mut state,
                    &self.client(),
                    "cf_validate_and_export",
                    false,
                    format!("导出失败：{err}"),
                    None,
                );
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                Self::err_result("export.failed", err, "Review draft inputs and retry.")
            }
        }
    }

    async fn handle_step_trial(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let _guard = self.trial_lock.lock().await;
        let Some(step_id) = args.get("step_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::err_result(
                "input.invalid",
                "Missing required parameter: step_id",
                "Call cf_desk_overview to list valid step_id values.",
            );
        };
        let Some(bindings_path) = &self.ws.bindings_path else {
            return Self::err_result(
                "trial.no_bindings",
                "Current author.json does not configure `bindings`; cannot launch real step tools.",
                "Add a valid relay.bindings/1 path to author.json `bindings` field and retry.",
            );
        };
        let card_id = args.get("card_id").and_then(Value::as_str);
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let draft = match self.ws.load_or_init_draft(&state, card_id) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };

        let mut default_inputs = serde_json::Map::new();
        for inp in &draft.view_inputs {
            default_inputs.insert(inp.key.clone(), Value::String(inp.default.clone()));
        }
        let preset_id_arg = args.get("preset_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let explicit_stop_after = args.get("stop_after").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
        let card_dir = self.resolve_card_dir(draft.card["id"].as_str().unwrap_or(""));
        let preset_bundle = match actual::resolve_preset_execution_bundle(&card_dir, &draft.card, preset_id_arg, None) {
            Ok(b) => b,
            Err(err) => return Self::err_result("preset.invalid", err, "Check available preset_id values in presets_doc."),
        };
        if let Some(ref bundle) = preset_bundle {
            if let Some(pinps) = bundle["inputs"].as_object() {
                for (k, v) in pinps {
                    default_inputs.insert(k.clone(), v.clone());
                }
            }
        }
        let overrides = args
            .get("overrides")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let upstream_overrides = args
            .get("upstream_overrides")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let downstream = args.get("downstream").and_then(Value::as_bool).unwrap_or(false);
        let auto_upstream = args.get("auto_upstream").and_then(Value::as_bool).unwrap_or(false);
        let sweep = args.get("sweep").and_then(Value::as_object).and_then(|obj| {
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
        let skipped_steps: std::collections::BTreeMap<String, String> = preset_bundle
            .as_ref()
            .and_then(|b| b["skipped_map"].as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let step_strategies: std::collections::BTreeMap<String, Value> = preset_bundle
            .as_ref()
            .and_then(|b| b["step_strategies"].as_object())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();

        let active_card_id = draft.card["id"].as_str().unwrap_or("").to_owned();
        let req = TrialRequest {
            card_id: active_card_id.clone(),
            step_id: step_id.to_owned(),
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

        match author_trial::run_step_trial(&card_dir, &self.ws.runs_root, bindings_path, &draft.card, &default_inputs, req).await {
            Ok(exec) => {
                let rec = &exec.record;
                let step_outputs: Vec<(String, Value)> = rec
                    .steps
                    .iter()
                    .filter_map(|s| s.output.clone().map(|o| (s.step_id.clone(), o)))
                    .collect();
                let trace_ux = actual::audit_trial_trace_ux(&step_outputs);
                let view_inputs_json: Vec<Value> = draft
                    .view_inputs
                    .iter()
                    .filter_map(|v| serde_json::to_value(v).ok())
                    .collect();
                let card_ux = actual::audit_card_ux_contract(&card_dir, &draft.card, &view_inputs_json);
                let mut combined_issues: Vec<Value> = Vec::new();
                if let Some(arr) = trace_ux["issues"].as_array() {
                    combined_issues.extend(arr.iter().cloned());
                }
                if let Some(arr) = card_ux["issues"].as_array() {
                    combined_issues.extend(arr.iter().cloned());
                }
                let ux_lint = json!({
                    "ok": combined_issues.is_empty(),
                    "issue_count": combined_issues.len(),
                    "issues": combined_issues,
                });

                let base_hint = if rec.ok {
                    if rec.images.is_empty() {
                        format!(
                            "Trial {} succeeded ({}ms). Call cf_trial_promote(trial_id=\"{}\", reason=...) when human-approved, or pass downstream=true to test downstream steps.",
                            rec.trial_id, rec.elapsed_ms, rec.trial_id
                        )
                    } else {
                        format!(
                            "Trial {} produced {} preview image(s) attached directly to this response. Ask the human to review or annotate in Author Desk, then call cf_trial_feedback(trial_id=\"{}\") or cf_trial_promote(trial_id=\"{}\", reason=...).",
                            rec.trial_id,
                            rec.images.len(),
                            rec.trial_id,
                            rec.trial_id
                        )
                    }
                } else {
                    format!(
                        "Trial {} failed with unsanitized error & stderr tail above. Fix the slot/code directly (no prepare needed!) and re-run cf_step_trial(\"{}\"), or call cf_trial_read(trial_id=\"{}\", include_logs=true) for full stderr.",
                        rec.trial_id, step_id, rec.trial_id
                    )
                };
                let hint = if rec.ok && ux_lint["issue_count"].as_u64().unwrap_or(0) > 0 {
                    format!(
                        "[UX 门禁提醒：发现 {} 项可读性待修，请先按 ux_lint.issues 补齐中文注释/消除截断再向用户交差] {}",
                        ux_lint["issue_count"].as_u64().unwrap_or(0),
                        base_hint
                    )
                } else {
                    base_hint
                };
                let mut payload = author_trial::build_compact_trial_payload(rec, &hint);
                if let Some(obj) = payload.as_object_mut() {
                    obj.insert("ux_lint".to_owned(), ux_lint);
                }

                state.highlighted_step_id = Some(step_id.to_owned());
                state.latest_trial_id = Some(rec.trial_id.clone());
                state.latest_trial_step_id = Some(step_id.to_owned());
                actual::record_agent_action(
                    &mut state,
                    &self.client(),
                    "cf_step_trial",
                    rec.ok,
                    format!(
                        "真实试跑 {} -> {}（{}ms，{} 张预览图）",
                        step_id,
                        rec.trial_id,
                        rec.elapsed_ms,
                        rec.images.len()
                    ),
                    Some(rec.trial_id.clone()),
                );
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                Self::ok_result_with_images(payload, &exec.preview_images, !rec.ok)
            }
            Err(err) => {
                actual::record_agent_action(
                    &mut state,
                    &self.client(),
                    "cf_step_trial",
                    false,
                    format!("试跑 {step_id} 未启动：{err}"),
                    Some(step_id.to_owned()),
                );
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                Self::err_result(
                    "trial.failed",
                    err,
                    "Run upstream step first or pass auto_upstream=true / upstream_overrides, then retry cf_step_trial.",
                )
            }
        }
    }

    fn handle_trial_read(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let trial_id = args.get("trial_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        if let Some(tid) = trial_id {
            let include_logs = args.get("include_logs").and_then(Value::as_bool).unwrap_or(false);
            let include_output = args.get("include_output").and_then(Value::as_bool).unwrap_or(false);
            let include_images = args.get("include_images").and_then(Value::as_bool).unwrap_or(false);
            match author_trial::read_trial_detail(
                &self.ws.runs_root,
                tid,
                include_logs,
                include_output,
                include_images,
            ) {
                Ok((mut payload, imgs)) => {
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert(
                            "next_hint".to_owned(),
                            Value::String(format!(
                                "Use cf_trial_feedback(trial_id=\"{tid}\") to read human visual annotations, or cf_trial_promote(trial_id=\"{tid}\", reason=...) to lock this result."
                            )),
                        );
                    }
                    Self::ok_result_with_images(payload, &imgs, false)
                }
                Err(err) => Self::err_result("trial.not_found", err, "Call cf_trial_read() without trial_id to list recent trials."),
            }
        } else {
            let step_filter = args.get("step_id").and_then(Value::as_str);
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(15).clamp(1, 50) as usize;
            let mut list = author_trial::list_trials_summary(&self.ws.runs_root, step_filter, limit);
            if let Some(obj) = list.as_object_mut() {
                obj.insert(
                    "next_hint".to_owned(),
                    Value::String("Call cf_trial_read(trial_id=\"trial-0001\", include_logs=true) for details, or cf_step_trial(step_id=...) to run a new live trial.".to_owned()),
                );
            }
            Self::ok_result(list)
        }
    }

    fn handle_trial_feedback(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        if let Some(rid) = args.get("resolve_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            match author_trial::resolve_trial_annotation(&self.ws.runs_root, rid) {
                Ok(ann) => {
                    actual::record_agent_action(
                        &mut state,
                        &self.client(),
                        "cf_trial_feedback",
                        true,
                        format!("标记批注 {} 已处理（{}）", ann.id, ann.trial_id),
                        Some(ann.trial_id.clone()),
                    );
                    let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                    return Self::ok_result(json!({
                        "ok": true,
                        "resolved": ann,
                        "next_hint": "Re-run cf_step_trial to produce an updated preview image for the human to verify."
                    }));
                }
                Err(err) => {
                    return Self::err_result("feedback.not_found", err, "Call cf_trial_feedback() without resolve_id to list annotations.");
                }
            }
        }
        let trial_id = args.get("trial_id").and_then(Value::as_str);
        let step_id = args.get("step_id").and_then(Value::as_str);
        let unresolved_only = args.get("unresolved_only").and_then(Value::as_bool).unwrap_or(true);
        let mut fb = author_trial::read_trial_feedback(&self.ws.runs_root, trial_id, step_id, unresolved_only);
        let cnt = fb["count"].as_u64().unwrap_or(0);
        if let Some(obj) = fb.as_object_mut() {
            obj.insert(
                "next_hint".to_owned(),
                Value::String(if cnt > 0 {
                    "Address the human's bbox notes by editing slots/code, then re-run cf_step_trial and mark resolved via cf_trial_feedback(resolve_id=...).".to_owned()
                } else {
                    "No unresolved visual annotations yet. Ask the human to inspect or box-annotate the latest trial image in Author Desk.".to_owned()
                }),
            );
        }
        Self::ok_result(fb)
    }

    fn handle_trial_promote(&self, args: &serde_json::Map<String, Value>) -> CallToolResponse {
        let Some(trial_id) = args.get("trial_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::err_result("input.invalid", "Missing required parameter: trial_id", "Call cf_trial_read() to list trial IDs.");
        };
        let Some(reason) = args.get("reason").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::err_result("input.invalid", "Missing required parameter: reason", "Provide a clear reason recorded into CHANGELOG.md.");
        };
        let step_id = args.get("step_id").and_then(Value::as_str);
        let approved_by = args.get("approved_by").and_then(Value::as_str).unwrap_or("author");
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let promote_cid = self.ws.resolve_trial_card_id(&state, trial_id, args.get("card_id").and_then(Value::as_str));
        let card_dir = self.resolve_card_dir(&promote_cid);
        match author_trial::promote_trial_to_locked(&card_dir, &self.ws.runs_root, trial_id, step_id, reason, approved_by) {
            Ok(mut res) => {
                let locked_step = res["promoted"]["step_id"].as_str().unwrap_or("").to_owned();
                let ver = res["promoted"]["version"].as_u64().unwrap_or(1);
                actual::record_agent_action(
                    &mut state,
                    &self.client(),
                    "cf_trial_promote",
                    true,
                    format!("转正锁定 {locked_step} v{ver}（来自 {trial_id}）"),
                    Some(trial_id.to_owned()),
                );
                let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
                if let Some(obj) = res.as_object_mut() {
                    obj.insert(
                        "next_hint".to_owned(),
                        Value::String("Promoted to locked baseline & recorded in CHANGELOG.md! Downstream cf_step_trial calls will now inherit this locked output automatically; call cf_validate_and_export(export=true) when ready to ship.".to_owned()),
                    );
                }
                Self::ok_result(res)
            }
            Err(err) => Self::err_result("trial.promote_failed", err, "Ensure trial_id succeeded and retry cf_trial_promote."),
        }
    }
}

impl ServerHandler for AuthorMcpServer {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2025_11_25)
            .with_server_info(Implementation::new(
                "cartridgeflow-author-desk",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "CartridgeFlow Author Desk MCP (10 tools): call cf_desk_overview first; use cf_step_trial to run real live node trials (no prepare, returns MCP ImageContent + unsanitized errors + diff), cf_trial_feedback to read human bbox annotations from Author Desk, cf_trial_promote to lock approved trials with CHANGELOG.md, cf_slot_read/cf_slot_upsert for bounded slots, and cf_validate_and_export to package."
            )
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![
            ProtocolVersion::V_2025_11_25,
            ProtocolVersion::V_2025_03_26,
            ProtocolVersion::V_2024_11_05,
        ])
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        actual::record_agent_action(
            &mut state,
            &self.client(),
            "tools/list",
            true,
            "外部 Agent 已连接并获取 10 个设计台与试跑工具",
            None,
        );
        let _ = actual::save_bridge_state(&self.ws.runs_root, &state);
        let mut result = ListToolsResult::default();
        result.tools = actual::build_author_mcp_tools();
        Ok(result)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let args = request.arguments.unwrap_or_default();
        let resp = match request.name.as_ref() {
            "cf_desk_overview" => self.handle_overview(&args),
            "cf_step_xray" => self.handle_step_xray(&args),
            "cf_slot_read" => self.handle_slot_read(&args),
            "cf_slot_upsert" => self.handle_slot_upsert(&args),
            "cf_draft_update" => self.handle_draft_update(&args),
            "cf_validate_and_export" => self.handle_validate_and_export(&args),
            "cf_step_trial" => self.handle_step_trial(&args).await,
            "cf_trial_read" => self.handle_trial_read(&args),
            "cf_trial_feedback" => self.handle_trial_feedback(&args),
            "cf_trial_promote" => self.handle_trial_promote(&args),
            other => Self::err_result(
                "tool.unknown",
                format!("Unknown tool `{other}`"),
                "Call tools/list to see the 10 available tools.",
            ),
        };
        Ok(resp)
    }
}

/// 启动作者设计台外部 Agent 控制用 stdio MCP 服务（与打开的 GUI 窗口零文件锁冲突）。
pub fn serve_author_mcp(author_config_path: &Path) -> Result<(), String> {
    let ws = Arc::new(AuthorWorkspace::open(author_config_path)?);
    let server = AuthorMcpServer {
        ws,
        client_name: Arc::new(Mutex::new("External MCP Agent".to_owned())),
        trial_lock: Arc::new(tokio::sync::Mutex::new(())),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 Tokio 运行时失败：{e}"))?;
    runtime.block_on(async move {
        let (stdin, stdout) = rmcp::transport::stdio();
        let service = match server.serve((stdin, stdout)).await {
            Ok(service) => service,
            Err(
                ServerInitializeError::ConnectionClosed(_)
                | ServerInitializeError::ExpectedInitializeRequest(None),
            ) => return Ok(()),
            Err(e) => return Err(format!("Author MCP 初始化失败：{e}")),
        };
        match service.waiting().await {
            Ok(QuitReason::Closed | QuitReason::Cancelled) => Ok(()),
            Ok(other) => Err(format!("Author MCP 异常结束：{other:?}")),
            Err(e) => Err(format!("Author MCP 会话错误：{e}")),
        }
    })
}
