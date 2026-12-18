//! C3c 设计台透视与代理控制 · 连接入口：
//! 1. 为 C3 作者开发台提供节点内部实现透视（X-Ray）、有界插槽写入与 Agent 实时桥接状态；
//! 2. 为 B1 命令行提供零锁冲突的 stdio MCP 2025-11-25 服务端（cartridgeflow-relay author-mcp --config <author.json>），
//!    让外部 AI Agent 用 6 个低学习成本工具直接审阅、微调插槽与导出便携卡带包，并实时同步到设计台界面。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    author_studio::{self, DraftPackageSpec, DraftViewInput, DraftViewOutput},
    author_trial::{self, TrialRequest, TrialSweepSpec},
    card_rules::CardStore,
    safe_fs,
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        InitializeResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion,
        ServerCapabilities,
    },
    service::{QuitReason, RequestContext, ServerInitializeError},
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub use actual::{AuthorBridgeState, audit_card_ux_contract, audit_trial_trace_ux, is_agent_connected};

/// 计算当前可执行文件旁边的核心 CLI 路径（用于给用户生成一键复制的 MCP 配置 JSON）。
fn discover_cli_command_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["cartridgeflow-relay.exe", "cartridgeflow-relay"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return cand.to_string_lossy().into_owned();
                }
            }
        }
    }
    "cartridgeflow-relay".to_owned()
}

/// 读取某张卡带的完整透视报告（三档自由度 + 源码片段 + 真视觉解剖 + 单节点代码与接口规范入口 + 有界插槽与真实样例）。
pub fn inspect_card_xray(cards_root: &Path, card: &Value) -> Value {
    actual::build_card_xray(cards_root, card)
}

/// 安全只读读取卡带目录内的单个源码文件（供单节点专业代码入口与企业接口对齐查看）。
pub fn read_card_code_file(
    cards_root: &Path,
    rel_file: &str,
    symbol: Option<&str>,
    line_hint: Option<usize>,
) -> Result<Value, String> {
    actual::read_card_code_file(cards_root, rel_file, symbol, line_hint)
}

/// 读取或合成卡带的策略级预设文档（含每个预设静态编译后的有效计划）。
pub fn list_card_presets(cards_root: &Path, card: &Value) -> Value {
    let xray = actual::build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();
    let doc = actual::build_effective_presets_doc(cards_root, card, &steps_xray);
    json!({ "ok": true, "presets_doc": doc })
}

/// 静态预演编译单个策略级预设（校验提前止步与旁路合法性，返回画布与微流程联动所需的有效计划）。
pub fn compile_card_preset(cards_root: &Path, card: &Value, preset: &Value) -> Result<Value, String> {
    let xray = actual::build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();
    let plan = actual::compile_preset_plan(card, &steps_xray, preset)?;
    Ok(json!({ "ok": true, "effective_plan": plan }))
}

/// 新增或更新单个策略级预设并原子落盘 `presets.json`，同时轻触桥接版本通知设计台/外部 Agent。
pub fn upsert_card_preset(
    cards_root: &Path,
    runs_root: &Path,
    card: &Value,
    preset: Value,
    set_default: bool,
) -> Result<Value, String> {
    let doc = actual::upsert_preset_item(cards_root, card, preset, set_default)?;
    let mut state = actual::load_bridge_state(runs_root);
    state.revision = state.revision.saturating_add(1);
    let _ = actual::save_bridge_state(runs_root, &state);
    Ok(json!({ "ok": true, "presets_doc": doc, "revision": state.revision }))
}

/// 删除单个策略级预设（至少保留 1 个预设）。
pub fn delete_card_preset(
    cards_root: &Path,
    runs_root: &Path,
    card: &Value,
    preset_id: &str,
) -> Result<Value, String> {
    let doc = actual::delete_preset_item(cards_root, card, preset_id)?;
    let mut state = actual::load_bridge_state(runs_root);
    state.revision = state.revision.saturating_add(1);
    let _ = actual::save_bridge_state(runs_root, &state);
    Ok(json!({ "ok": true, "presets_doc": doc, "revision": state.revision }))
}

/// 为试跑引擎解析指定预设或草稿内联预设的完整执行包（inputs / stop_after / skipped_map / step_strategies）。
pub fn resolve_preset_for_trial(
    cards_root: &Path,
    card: &Value,
    preset_id: Option<&str>,
    inline_preset: Option<&Value>,
) -> Result<Option<Value>, String> {
    actual::resolve_preset_execution_bundle(cards_root, card, preset_id, inline_preset)
}

/// 给设计台 GUI 返回当前 Agent 连接状态、一键接入 MCP 配置 JSON、以及最新共享草稿。
pub fn read_bridge_status(
    config_path: &Path,
    runs_root: &Path,
    cards_root: &Path,
    active_card: Option<&Value>,
) -> Value {
    let state = actual::load_bridge_state(runs_root);
    let connected = actual::is_agent_connected(&state);
    let cli_cmd = discover_cli_command_path();
    let cfg_str = config_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let mcp_config = json!({
        "mcpServers": {
            "cartridgeflow-author": {
                "command": cli_cmd,
                "args": ["author-mcp", "--config", cfg_str]
            }
        }
    });
    let xray = active_card.map(|c| actual::build_card_xray(cards_root, c));
    let unresolved_feedback = author_trial::read_trial_feedback(runs_root, None, None, true)["count"]
        .as_u64()
        .unwrap_or(0);
    json!({
        "ok": true,
        "revision": state.revision,
        "connected": connected,
        "agent": state.agent,
        "active_card_id": state.active_card_id,
        "draft": state.draft,
        "last_validation": state.last_validation,
        "last_export": state.last_export,
        "highlighted_step_id": state.highlighted_step_id,
        "highlighted_slot_id": state.highlighted_slot_id,
        "latest_trial_id": state.latest_trial_id,
        "latest_trial_step_id": state.latest_trial_step_id,
        "unresolved_feedback_count": unresolved_feedback,
        "mcp_config": mcp_config,
        "config_path": cfg_str,
        "xray": xray,
    })
}

/// 当设计台 GUI 完成试跑、批注或转正时，轻触共享桥接版本号以便外部 Agent 实时感知。
pub fn notify_bridge_trial_event(
    runs_root: &Path,
    trial_id: Option<&str>,
    step_id: Option<&str>,
) {
    let mut state = actual::load_bridge_state(runs_root);
    if let Some(tid) = trial_id {
        state.latest_trial_id = Some(tid.to_owned());
    }
    if let Some(sid) = step_id {
        state.latest_trial_step_id = Some(sid.to_owned());
        state.highlighted_step_id = Some(sid.to_owned());
    }
    state.revision = state.revision.saturating_add(1);
    let _ = actual::save_bridge_state(runs_root, &state);
}

/// 从设计台 GUI 同步当前草稿到共享桥接文件（便于外部 Agent 看到作者刚做的修改）。
pub fn sync_draft_from_desk(runs_root: &Path, card_id: &str, draft: Value) -> Result<Value, String> {
    let mut state = actual::load_bridge_state(runs_root);
    state.active_card_id = card_id.to_owned();
    state.draft = Some(draft);
    state.revision = state.revision.saturating_add(1);
    actual::save_bridge_state(runs_root, &state)?;
    Ok(json!({"ok": true, "revision": state.revision}))
}

/// 从设计台 GUI 直接写入有界插槽文件（与外部 Agent 走同一份强契约校验）。
pub fn upsert_slot_from_desk(
    cards_root: &Path,
    runs_root: &Path,
    slot_id: &str,
    item_id: Option<&str>,
    content: Value,
) -> Result<Value, String> {
    let written = actual::validate_and_write_slot_item(cards_root, slot_id, item_id, content)?;
    let mut state = actual::load_bridge_state(runs_root);
    state.highlighted_slot_id = Some(slot_id.to_owned());
    state.revision = state.revision.saturating_add(1);
    let _ = actual::save_bridge_state(runs_root, &state);
    Ok(written)
}

// ==================== 低学习成本外部 Agent MCP 服务端 ====================

struct AuthorWorkspace {
    cards_root: PathBuf,
    runs_root: PathBuf,
    bindings_path: Option<PathBuf>,
    exports_root: PathBuf,
    cards_cfg: Vec<Value>,
}

impl AuthorWorkspace {
    fn open(config_path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(config_path)
            .map_err(|e| format!("无法读取作者配置文件 {}: {e}", config_path.display()))?;
        let cfg: Value =
            serde_json::from_str(&raw).map_err(|e| format!("作者配置文件 JSON 无效：{e}"))?;
        if cfg["schema"] != "relay.desktop/1" {
            return Err("配置文件 schema 必须为 relay.desktop/1".into());
        }
        let cards_root = PathBuf::from(
            cfg["cards_root"]
                .as_str()
                .ok_or("作者配置缺少 cards_root")?,
        );
        let runs_root = PathBuf::from(
            cfg["runs_root"]
                .as_str()
                .ok_or("作者配置缺少 runs_root")?,
        );
        let bindings_path = cfg["bindings"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let cards_cfg = cfg["cards"]
            .as_array()
            .cloned()
            .filter(|a| !a.is_empty())
            .ok_or("作者配置 cards 为空")?;
        let name = runs_root
            .file_name()
            .map(|n| format!("{}-exports", n.to_string_lossy()))
            .unwrap_or_else(|| "relay-exports".to_owned());
        let exports_root = runs_root.parent().unwrap_or(&runs_root).join(name);
        Ok(Self {
            cards_root,
            runs_root,
            bindings_path,
            exports_root,
            cards_cfg,
        })
    }

    fn resolve_card_entry(&self, card_id: Option<&str>) -> Result<&Value, String> {
        if let Some(id) = card_id.filter(|s| !s.trim().is_empty()) {
            self.cards_cfg
                .iter()
                .find(|c| c["id"].as_str() == Some(id))
                .ok_or_else(|| format!("未找到卡带 `{id}`"))
        } else {
            self.cards_cfg.first().ok_or_else(|| "卡带列表为空".to_owned())
        }
    }

    fn inspect_card(&self, entry: &Value) -> Result<Value, String> {
        let store = CardStore::open(&self.cards_root).map_err(|e| format!("打开卡带库失败：{e}"))?;
        let rel_path = entry["path"].as_str().unwrap_or("card.json");
        let res = store.inspect(rel_path, true);
        if res["validation"]["valid"] != true {
            return Err(format!("卡带静态校验未通过：{res}"));
        }
        Ok(res)
    }

    fn default_draft_for(&self, entry: &Value, card: &Value) -> DraftPackageSpec {
        let mut view_inputs = Vec::new();
        for inp in entry["inputs"].as_array().into_iter().flatten() {
            view_inputs.push(DraftViewInput {
                key: inp["key"].as_str().unwrap_or("").to_owned(),
                label: inp["label"].as_str().unwrap_or("").to_owned(),
                default: inp["default"].as_str().unwrap_or("").to_owned(),
                choices: inp["choices"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default(),
                max_chars: inp["max_chars"].as_u64().unwrap_or(64) as usize,
                public: true,
            });
        }
        if let Some(fixed) = entry["fixed_inputs"].as_object() {
            for (k, v) in fixed {
                view_inputs.push(DraftViewInput {
                    key: k.clone(),
                    label: k.clone(),
                    default: v.as_str().unwrap_or("").to_owned(),
                    choices: Vec::new(),
                    max_chars: 64,
                    public: false,
                });
            }
        }
        let view_outputs = entry["outputs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| DraftViewOutput {
                label: o["label"].as_str().unwrap_or("").to_owned(),
                pointer: o["pointer"].as_str().unwrap_or("").to_owned(),
            })
            .collect();
        DraftPackageSpec {
            card: card.clone(),
            view_inputs,
            view_outputs,
            steward_note: None,
            export_name: Some(format!("{}-custom", card["id"].as_str().unwrap_or("card"))),
        }
    }

    fn load_or_init_draft(&self, state: &AuthorBridgeState, card_id: Option<&str>) -> Result<DraftPackageSpec, String> {
        let entry = self.resolve_card_entry(card_id.or(if state.active_card_id.is_empty() {
            None
        } else {
            Some(state.active_card_id.as_str())
        }))?;
        if let Some(saved) = &state.draft {
            if saved["card"]["id"] == entry["id"] {
                if let Ok(parsed) = serde_json::from_value::<DraftPackageSpec>(saved.clone()) {
                    return Ok(parsed);
                }
            }
        }
        let inspected = self.inspect_card(entry)?;
        Ok(self.default_draft_for(entry, &inspected["card"]))
    }
}

struct AuthorMcpServer {
    ws: Arc<AuthorWorkspace>,
    client_name: Arc<Mutex<String>>,
    trial_lock: Arc<tokio::sync::Mutex<()>>,
}

impl AuthorMcpServer {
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
        let xray = actual::build_card_xray(&self.ws.cards_root, &draft.card);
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
        let ux_lint = actual::audit_card_ux_contract(&self.ws.cards_root, &draft.card, &view_inputs_json);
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
        let xray = actual::build_card_xray(&self.ws.cards_root, &draft.card);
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
        let mut state = actual::load_bridge_state(&self.ws.runs_root);
        let draft = match self.ws.load_or_init_draft(&state, None) {
            Ok(d) => d,
            Err(e) => return Self::err_result("card.not_found", e, "Call cf_desk_overview first."),
        };
        let xray = actual::build_card_xray(&self.ws.cards_root, &draft.card);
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
        let written = match actual::validate_and_write_slot_item(&self.ws.cards_root, slot_id, item_id, content) {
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
        if let Some(preset_val) = args.get("preset_upsert").filter(|v| v.is_object()) {
            let set_default = args
                .get("preset_set_default")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let pid = preset_val["id"].as_str().unwrap_or("preset").to_owned();
            if let Err(err) = actual::upsert_preset_item(
                &self.ws.cards_root,
                &draft.card,
                preset_val.clone(),
                set_default,
            ) {
                return Self::err_result("preset.invalid", err, "Fix preset fields or stop_after/bypass validity and retry.");
            }
            changes.push(format!("更新预设 {pid}"));
        }
        if let Some(del_pid) = args.get("preset_delete").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            if let Err(err) = actual::delete_preset_item(&self.ws.cards_root, &draft.card, del_pid.trim()) {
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
        let ux_lint = actual::audit_card_ux_contract(&self.ws.cards_root, &draft.card, &view_inputs_json);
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

        match author_studio::export_portable_package(&draft, &self.ws.cards_root, &self.ws.exports_root, None) {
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
        let preset_bundle = match actual::resolve_preset_execution_bundle(
            &self.ws.cards_root,
            &draft.card,
            preset_id_arg,
            None,
        ) {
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

        match author_trial::run_step_trial(
            &self.ws.cards_root,
            &self.ws.runs_root,
            bindings_path,
            &draft.card,
            &default_inputs,
            req,
        )
        .await
        {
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
                let card_ux = actual::audit_card_ux_contract(&self.ws.cards_root, &draft.card, &view_inputs_json);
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
        match author_trial::promote_trial_to_locked(
            &self.ws.cards_root,
            &self.ws.runs_root,
            trial_id,
            step_id,
            reason,
            approved_by,
        ) {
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
