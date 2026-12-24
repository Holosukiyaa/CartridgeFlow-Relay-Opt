//! C3c 设计台透视与代理控制 · 连接入口：
//! 1. 为 C3 作者开发台提供节点内部实现透视（X-Ray）、有界插槽写入与 Agent 实时桥接状态；
//! 2. 为 B1 命令行提供零锁冲突的 stdio MCP 2025-11-25 服务端（cartridgeflow-relay author-mcp --config <author.json>），
//!    让外部 AI Agent 用 6 个低学习成本工具直接审阅、微调插槽与导出便携卡带包，并实时同步到设计台界面。

#[path = "../code/impl.rs"]
mod actual;
mod mcp_server;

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

    fn resolve_card_dir(&self, card_id: &str) -> PathBuf {
        let cid = card_id.trim();
        if !cid.is_empty() && !cid.contains('/') && !cid.contains('\\') && !cid.contains("..") {
            let sub = self.cards_root.join(cid);
            if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
                return sub;
            }
        }
        self.cards_root.clone()
    }

    fn resolve_active_card_id(&self, state: &AuthorBridgeState, explicit: Option<&str>) -> String {
        explicit
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| (!state.active_card_id.is_empty()).then_some(state.active_card_id.as_str()))
            .or_else(|| {
                self.cards_cfg
                    .first()
                    .and_then(|c| c["id"].as_str())
            })
            .unwrap_or("")
            .to_owned()
    }

    fn resolve_trial_card_id(
        &self,
        state: &AuthorBridgeState,
        trial_id: &str,
        explicit: Option<&str>,
    ) -> String {
        if let Some(cid) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            return cid.to_owned();
        }
        if let Ok((detail, _)) =
            author_trial::read_trial_detail(&self.runs_root, trial_id, false, false, false)
        {
            if let Some(cid) = detail["card_id"].as_str().filter(|s| !s.trim().is_empty()) {
                return cid.to_owned();
            }
        }
        self.resolve_active_card_id(state, None)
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


pub use mcp_server::serve_author_mcp;
