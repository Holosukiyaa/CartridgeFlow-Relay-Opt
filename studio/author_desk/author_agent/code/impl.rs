//! C3c 设计台透视与代理控制 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 职责：
//! 1. 解析卡带三档自由度契约（slots.json: locked / slot / vibe）与源码函数透视（Recipe X-Ray）；
//! 2. 强校验并安全写入有界插槽（如 templates/*.json、feeds.json）；
//! 3. 维护设计台 GUI 与外部 Agent MCP 共享的实时桥接状态（author-agent-bridge.json，零锁冲突）；
//! 4. 构造低学习成本的 6 个设计台 MCP 工具契约与 AI 微调指引包。

use rmcp::model::{Tool, ToolAnnotations};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const BRIDGE_FILE_NAME: &str = "author-agent-bridge.json";
const MAX_RECENT_ACTIONS: usize = 20;
const AGENT_ONLINE_TTL_SECS: u64 = 180;

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentActionLog {
    pub epoch: u64,
    pub tool: String,
    pub ok: bool,
    pub summary: String,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentConnectionMeta {
    #[serde(default)]
    pub client_name: String,
    #[serde(default)]
    pub last_seen_epoch: u64,
    #[serde(default)]
    pub last_tool: String,
    #[serde(default)]
    pub last_summary: String,
    #[serde(default)]
    pub recent_actions: Vec<AgentActionLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthorBridgeState {
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub active_card_id: String,
    #[serde(default)]
    pub agent: AgentConnectionMeta,
    #[serde(default)]
    pub draft: Option<Value>,
    #[serde(default)]
    pub last_validation: Option<Value>,
    #[serde(default)]
    pub last_export: Option<Value>,
    #[serde(default)]
    pub highlighted_step_id: Option<String>,
    #[serde(default)]
    pub highlighted_slot_id: Option<String>,
    #[serde(default)]
    pub latest_trial_id: Option<String>,
    #[serde(default)]
    pub latest_trial_step_id: Option<String>,
}

pub fn bridge_file_path(runs_root: &Path) -> PathBuf {
    let name = runs_root
        .file_name()
        .map(|n| format!("{}-agent-bridge.json", n.to_string_lossy()))
        .unwrap_or_else(|| BRIDGE_FILE_NAME.to_owned());
    runs_root.parent().unwrap_or(runs_root).join(name)
}

pub fn load_bridge_state(runs_root: &Path) -> AuthorBridgeState {
    let path = bridge_file_path(runs_root);
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<AuthorBridgeState>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_bridge_state(runs_root: &Path, state: &AuthorBridgeState) -> Result<(), String> {
    let target = bridge_file_path(runs_root);
    let parent = target.parent().unwrap_or(runs_root);
    fs::create_dir_all(parent).map_err(|e| format!("创建桥接目录失败：{e}"))?;
    let tmp = parent.join(format!(
        ".{BRIDGE_FILE_NAME}.{}.{}.tmp",
        std::process::id(),
        now_epoch_secs()
    ));
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| format!("序列化桥接状态失败：{e}"))?;
    fs::write(&tmp, &bytes).map_err(|e| format!("写入桥接临时文件失败：{e}"))?;
    if fs::rename(&tmp, &target).is_err() {
        let _ = fs::remove_file(&tmp);
        fs::write(&target, &bytes).map_err(|e| format!("更新桥接状态失败：{e}"))?;
    }
    Ok(())
}

pub fn record_agent_action(
    state: &mut AuthorBridgeState,
    client_name: &str,
    tool: &str,
    ok: bool,
    summary: impl Into<String>,
    target: Option<String>,
) {
    let now = now_epoch_secs();
    let summary_str = summary.into();
    state.revision = state.revision.saturating_add(1);
    if !client_name.trim().is_empty() {
        state.agent.client_name = client_name.trim().to_owned();
    } else if state.agent.client_name.is_empty() {
        state.agent.client_name = "MCP Agent".to_owned();
    }
    state.agent.last_seen_epoch = now;
    state.agent.last_tool = tool.to_owned();
    state.agent.last_summary = summary_str.clone();
    state.agent.recent_actions.insert(
        0,
        AgentActionLog {
            epoch: now,
            tool: tool.to_owned(),
            ok,
            summary: summary_str,
            target,
        },
    );
    state.agent.recent_actions.truncate(MAX_RECENT_ACTIONS);
}

pub fn is_agent_connected(state: &AuthorBridgeState) -> bool {
    let now = now_epoch_secs();
    state.agent.last_seen_epoch > 0 && now.saturating_sub(state.agent.last_seen_epoch) <= AGENT_ONLINE_TTL_SECS
}

/// 校验简单的安全标识（小写字母/数字/短横线/下划线），防止目录穿越。
pub fn is_safe_item_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 48 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// 读取卡带目录下的 slots.json（如果不存在则返回 None）。
pub fn load_slots_manifest(cards_root: &Path) -> Option<Value> {
    let path = cards_root.join("slots.json");
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    (val["schema"] == "relay.slots/1").then_some(val)
}

/// 读取卡带目录下的 presets.json（策略级预设清单；不存在或格式不符则返回 None）。
pub fn load_presets_manifest(cards_root: &Path) -> Option<Value> {
    let path = cards_root.join("presets.json");
    let raw = fs::read_to_string(path).ok()?;
    let val: Value = serde_json::from_str(&raw).ok()?;
    (val["schema"] == "relay.presets/1" && val["presets"].is_array()).then_some(val)
}

fn sha256_json_digest(val: &Value) -> String {
    use std::fmt::Write as _;
    let mut h = Sha256::new();
    let bytes = serde_json::to_vec(val).unwrap_or_default();
    h.update(&bytes);
    let mut out = String::from("sha256:");
    for b in h.finalize() {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn atomic_write_card_json(path: &Path, val: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let tmp = path.with_extension(format!("tmp.{}.{}", std::process::id(), now_epoch_secs()));
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| format!("序列化 JSON 失败：{e}"))?;
    fs::write(&tmp, &bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
        fs::write(path, &bytes).map_err(|e| format!("写入目标文件失败：{e}"))?;
    }
    Ok(())
}

/// 为单个步骤解析或自动合成 `internal_flow`（自上而下节点内部数据流 + 1:1 源码锚点映射）。
pub fn build_internal_flow_for_step(
    step: &Value,
    meta: Option<&Value>,
    resolved_anchors: &[Value],
    freedom: &str,
    label: &str,
    summary: &str,
    tool_name: &str,
    code_entry: &Value,
) -> Value {
    let find_anchor = |anchor_id: &str| -> Value {
        if anchor_id.is_empty() {
            return Value::Null;
        }
        resolved_anchors
            .iter()
            .find(|a| a["id"].as_str() == Some(anchor_id) || a["symbol"].as_str() == Some(anchor_id))
            .cloned()
            .unwrap_or(Value::Null)
    };

    if let Some(raw_flow) = meta.and_then(|m| m.get("internal_flow")).filter(|v| v.is_object()) {
        let mut nodes_out = Vec::new();
        for (idx, n) in raw_flow["nodes"].as_array().into_iter().flatten().enumerate() {
            let mut obj = n.as_object().cloned().unwrap_or_default();
            let nid = obj
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("sub_{}", idx + 1));
            obj.insert("id".to_owned(), Value::String(nid));
            let anchor_id = obj.get("anchor_id").and_then(Value::as_str).unwrap_or("");
            let resolved = find_anchor(anchor_id);
            if !resolved.is_null() {
                obj.insert("code_anchor".to_owned(), resolved);
            } else if !obj.contains_key("code_anchor") {
                obj.insert(
                    "code_anchor".to_owned(),
                    json!({
                        "id": anchor_id,
                        "label": obj.get("label").and_then(Value::as_str).unwrap_or(tool_name),
                        "file": code_entry["file"],
                        "symbol": code_entry["symbol"],
                        "start_line": code_entry["start_line"],
                        "end_line": code_entry["end_line"],
                    }),
                );
            }
            nodes_out.push(Value::Object(obj));
        }
        return json!({
            "synthesized": false,
            "input_label": raw_flow["input_label"].as_str().unwrap_or("上游输入与当前预设"),
            "output_label": raw_flow["output_label"].as_str().unwrap_or(label),
            "bypassable": raw_flow["bypassable"].as_bool().unwrap_or(false),
            "stop_after_allowed": raw_flow["stop_after_allowed"].as_bool().unwrap_or(true),
            "modes": raw_flow.get("modes").filter(|v| v.is_array()).cloned().unwrap_or_else(|| json!([])),
            "nodes": nodes_out,
        });
    }

    // 兼容旧卡带：自动从 args + code_entry.anchors 合成清晰的自上而下内部数据流
    let mut in_parts = Vec::new();
    if let Some(args) = step["args"].as_object() {
        for (k, v) in args {
            if let Some(up) = v.get("step").and_then(Value::as_str) {
                in_parts.push(format!("上游 {up}"));
            } else if let Some(inp) = v.get("input").and_then(Value::as_str) {
                in_parts.push(format!("参数 {inp}"));
            } else {
                in_parts.push(k.clone());
            }
        }
    }
    let input_label = if in_parts.is_empty() {
        "当前预设参数".to_owned()
    } else {
        in_parts.join(" + ")
    };

    let default_kind = match freedom {
        "vibe" => "ai",
        "slot" => "slot",
        _ => "rule",
    };

    let nodes: Vec<Value> = if !resolved_anchors.is_empty() {
        resolved_anchors
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let aid = a["id"].as_str().unwrap_or("").to_owned();
                let lbl = a["label"].as_str().unwrap_or(tool_name);
                let note = a["note"].as_str().unwrap_or(summary);
                json!({
                    "id": if aid.is_empty() { format!("sub_{}", i + 1) } else { aid.clone() },
                    "label": lbl,
                    "kind": default_kind,
                    "summary": note,
                    "edge_out_label": if i + 1 == resolved_anchors.len() { "节点产出" } else { "中间数据" },
                    "anchor_id": aid,
                    "code_anchor": a,
                })
            })
            .collect()
    } else {
        vec![json!({
            "id": "main_exec",
            "label": label,
            "kind": default_kind,
            "freedom": freedom,
            "summary": summary,
            "edge_out_label": "节点产出",
            "anchor_id": "",
            "code_anchor": {
                "id": "main_exec",
                "label": tool_name,
                "file": code_entry["file"],
                "symbol": code_entry["symbol"],
                "start_line": code_entry["start_line"],
                "end_line": code_entry["end_line"],
            }
        })]
    };

    json!({
        "synthesized": true,
        "input_label": input_label,
        "output_label": format!("{label}产出"),
        "bypassable": false,
        "stop_after_allowed": true,
        "modes": [],
        "nodes": nodes,
    })
}

/// 将 (card, xray_steps, preset) 静态编译为确定性的有效执行计划（校验提前止步与旁路合法性，绝不破坏卡带静态确定性）。
pub fn compile_preset_plan(
    card: &Value,
    steps_xray: &Map<String, Value>,
    preset: &Value,
) -> Result<Value, String> {
    let steps = card["steps"]
        .as_array()
        .ok_or_else(|| "卡带缺少 steps 数组".to_owned())?;
    let mut ordered_ids = Vec::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rev_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in steps {
        let Some(sid) = s["id"].as_str() else {
            continue;
        };
        ordered_ids.push(sid.to_owned());
        let mut deps = Vec::new();
        if let Some(args) = s["args"].as_object() {
            for val in args.values() {
                if let Some(dep) = val.get("step").and_then(Value::as_str) {
                    if !deps.iter().any(|d| d == dep) {
                        deps.push(dep.to_owned());
                    }
                    rev_map.entry(dep.to_owned()).or_default().push(sid.to_owned());
                }
            }
        }
        deps_map.insert(sid.to_owned(), deps);
    }

    let stop_after = preset
        .get("stop_after")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let stop_idx = if let Some(sa) = stop_after {
        let Some(pos) = ordered_ids.iter().position(|id| id == sa) else {
            return Err(format!("预设 stop_after 指向不存在的步骤 `{sa}`"));
        };
        if steps_xray
            .get(sa)
            .and_then(|x| x["internal_flow"]["stop_after_allowed"].as_bool())
            == Some(false)
        {
            return Err(format!("步骤 `{sa}` 未允许作为提前止步终点"));
        }
        Some(pos)
    } else {
        None
    };

    let preset_steps = preset.get("steps").and_then(Value::as_object);
    let mut skipped_map: BTreeMap<String, String> = BTreeMap::new();

    // 1. 先标记 stop_after 之后的步骤为提前止步跳过
    if let Some(sidx) = stop_idx {
        for sid in ordered_ids.iter().skip(sidx + 1) {
            skipped_map.insert(sid.clone(), "stop_after".to_owned());
        }
    }

    // 2. 再检查显式 enabled=false 的旁路跳过，校验是否被未跳过的下游强依赖
    for sid in &ordered_ids {
        if skipped_map.contains_key(sid) {
            continue;
        }
        let step_cfg = preset_steps.and_then(|m| m.get(sid)).and_then(Value::as_object);
        let enabled = step_cfg
            .and_then(|o| o.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if !enabled {
            let bypassable = steps_xray
                .get(sid)
                .and_then(|x| x["internal_flow"]["bypassable"].as_bool())
                .unwrap_or(false);
            let active_dependents: Vec<String> = rev_map
                .get(sid)
                .into_iter()
                .flatten()
                .filter(|child| {
                    if skipped_map.contains_key(*child) {
                        return false;
                    }
                    preset_steps
                        .and_then(|m| m.get(*child))
                        .and_then(|v| v.get("enabled"))
                        .and_then(Value::as_bool)
                        .unwrap_or(true)
                })
                .cloned()
                .collect();
            if !active_dependents.is_empty() && !bypassable {
                return Err(format!(
                    "步骤 `{sid}` 被下游 `{}` 依赖且未声明可旁路（bypassable=true），不能单独跳过；可改用「提前止步」跳过它及后续步骤。",
                    active_dependents.join(", ")
                ));
            }
            skipped_map.insert(sid.clone(), "bypass".to_owned());
        }
    }

    // 3. 构造每步的有效执行计划与差异计数
    let mut step_plans = Vec::new();
    let mut active_steps = Vec::new();
    let mut skipped_steps = Vec::new();
    let mut gates_enabled = Vec::new();
    let mut override_count = 0usize;
    let mut bypass_edges = Vec::new();

    if let Some(inps) = preset.get("inputs").and_then(Value::as_object) {
        if !inps.is_empty() {
            override_count += inps.len();
        }
    }

    for sid in &ordered_ids {
        let step_cfg = preset_steps.and_then(|m| m.get(sid)).and_then(Value::as_object);
        let skip_reason = skipped_map.get(sid).cloned();
        let action = if skip_reason.is_some() {
            skipped_steps.push(sid.clone());
            "skipped_by_preset"
        } else {
            active_steps.push(sid.clone());
            "execute"
        };

        if skip_reason.as_deref() == Some("bypass") {
            let parents = deps_map.get(sid).cloned().unwrap_or_default();
            let children: Vec<String> = rev_map
                .get(sid)
                .into_iter()
                .flatten()
                .filter(|c| !skipped_map.contains_key(*c))
                .cloned()
                .collect();
            for p in &parents {
                for ch in &children {
                    bypass_edges.push(json!({"from": p, "to": ch, "via_skipped": sid}));
                }
            }
        }

        let mode = step_cfg.and_then(|o| o.get("mode")).and_then(Value::as_str).map(str::to_owned);
        let disabled_substeps: Vec<String> = step_cfg
            .and_then(|o| o.get("disabled_substeps"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        let guidance = step_cfg.and_then(|o| o.get("guidance")).and_then(Value::as_str).map(str::to_owned);
        let rules = step_cfg.and_then(|o| o.get("rules")).cloned().unwrap_or_else(|| json!({}));
        let params = step_cfg.and_then(|o| o.get("params")).cloned().unwrap_or_else(|| json!({}));
        let gate = step_cfg.and_then(|o| o.get("gate")).cloned().unwrap_or(Value::Null);

        if mode.is_some() {
            override_count += 1;
        }
        if !disabled_substeps.is_empty() {
            override_count += disabled_substeps.len();
        }
        if guidance.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
            override_count += 1;
        }
        if rules.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
            override_count += 1;
        }
        if params.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
            override_count += 1;
        }
        if gate.get("enabled").and_then(Value::as_bool) == Some(true) && action == "execute" {
            gates_enabled.push(sid.clone());
        }

        // 解析当前 mode 对应的展示标签
        let mode_label = mode.as_deref().and_then(|mid| {
            steps_xray
                .get(sid)
                .and_then(|x| x["internal_flow"]["modes"].as_array())
                .and_then(|arr| arr.iter().find(|m| m["id"].as_str() == Some(mid)))
                .and_then(|m| m["label"].as_str())
                .map(str::to_owned)
        });

        step_plans.push(json!({
            "step_id": sid,
            "action": action,
            "skip_reason": skip_reason,
            "mode": mode,
            "mode_label": mode_label,
            "disabled_substeps": disabled_substeps,
            "guidance": guidance,
            "rules": rules,
            "params": params,
            "gate": gate,
        }));
    }

    if active_steps.is_empty() {
        return Err("预设至少需要保留 1 个可执行步骤".to_owned());
    }

    Ok(json!({
        "preset_id": preset["id"].as_str().unwrap_or("default"),
        "preset_name": preset["name"].as_str().unwrap_or("默认流程"),
        "preset_digest": sha256_json_digest(preset),
        "stop_after": stop_after,
        "active_steps": active_steps,
        "skipped_steps": skipped_steps,
        "skipped_map": skipped_map,
        "bypass_edges": bypass_edges,
        "gates_enabled": gates_enabled,
        "override_count": override_count,
        "steps": step_plans,
    }))
}

/// 读取或合成卡带的预设文档，并附带每个预设静态编译后的有效计划。
pub fn build_effective_presets_doc(
    cards_root: &Path,
    card: &Value,
    steps_xray: &Map<String, Value>,
) -> Value {
    let card_id = card["id"].as_str().unwrap_or("");
    let raw_doc = load_presets_manifest(cards_root);
    let (mut doc, synthesized) = match raw_doc {
        Some(d) => (d, false),
        None => {
            let mut default_inputs = Map::new();
            if let Some(inps) = card["inputs"].as_object() {
                for (k, v) in inps {
                    if let Some(def) = v.get("default") {
                        default_inputs.insert(k.clone(), def.clone());
                    }
                }
            }
            (
                json!({
                    "schema": "relay.presets/1",
                    "card_id": card_id,
                    "default_preset_id": "default",
                    "presets": [{
                        "id": "default",
                        "name": "默认流程",
                        "purpose": "按卡带默认参数与全链步骤执行",
                        "badge": "全链路默认",
                        "inputs": default_inputs,
                        "stop_after": Value::Null,
                        "steps": {},
                        "execution": {}
                    }]
                }),
                true,
            )
        }
    };

    let mut plans = Map::new();
    if let Some(arr) = doc["presets"].as_array() {
        for p in arr {
            if let Some(pid) = p["id"].as_str() {
                if let Ok(plan) = compile_preset_plan(card, steps_xray, p) {
                    plans.insert(pid.to_owned(), plan);
                }
            }
        }
    }
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("synthesized".to_owned(), Value::Bool(synthesized));
        obj.insert("compiled_plans".to_owned(), Value::Object(plans));
    }
    doc
}

/// 强校验并原子持久化整份 `presets.json`。
pub fn validate_and_save_presets_doc(
    cards_root: &Path,
    card: &Value,
    mut doc: Value,
) -> Result<Value, String> {
    let card_id = card["id"].as_str().unwrap_or("");
    let xray = build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();

    let obj = doc
        .as_object_mut()
        .ok_or_else(|| "presets 文档必须是 JSON 对象".to_owned())?;
    obj.insert("schema".to_owned(), Value::String("relay.presets/1".to_owned()));
    if !card_id.is_empty() {
        obj.insert("card_id".to_owned(), Value::String(card_id.to_owned()));
    }
    obj.remove("synthesized");
    obj.remove("compiled_plans");

    let arr = obj
        .get("presets")
        .and_then(Value::as_array)
        .ok_or_else(|| "presets 必须为非空数组".to_owned())?;
    if arr.is_empty() || arr.len() > 32 {
        return Err("预设数量必须在 1~32 之间".to_owned());
    }

    let mut seen = BTreeSet::new();
    let mut first_id = String::new();
    for p in arr {
        let pid = p["id"].as_str().unwrap_or("").trim();
        if !is_safe_item_slug(pid) {
            return Err(format!(
                "预设 id `{pid}` 非法：只允许 1~48 位小写英文/数字/短横线/下划线，且须以字母或数字开头"
            ));
        }
        if !seen.insert(pid.to_owned()) {
            return Err(format!("存在重复预设 id：`{pid}`"));
        }
        if first_id.is_empty() {
            first_id = pid.to_owned();
        }
        let pname = p["name"].as_str().unwrap_or("").trim();
        if pname.is_empty() || pname.chars().count() > 64 {
            return Err(format!("预设 `{pid}` 名称不能为空且不超过 64 字"));
        }
        compile_preset_plan(card, &steps_xray, p)?;
    }

    let def_id = obj
        .get("default_preset_id")
        .and_then(Value::as_str)
        .filter(|s| seen.contains(*s))
        .map(str::to_owned)
        .unwrap_or(first_id);
    obj.insert("default_preset_id".to_owned(), Value::String(def_id));

    let path = cards_root.join("presets.json");
    atomic_write_card_json(&path, &doc)?;
    Ok(build_effective_presets_doc(cards_root, card, &steps_xray))
}

/// 新增或更新单个预设并落盘 `presets.json`。
pub fn upsert_preset_item(
    cards_root: &Path,
    card: &Value,
    mut preset: Value,
    set_default: bool,
) -> Result<Value, String> {
    let xray = build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();
    let mut doc = build_effective_presets_doc(cards_root, card, &steps_xray);

    let pid = preset["id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "预设缺少 id".to_owned())?
        .to_owned();
    if let Some(pobj) = preset.as_object_mut() {
        pobj.insert("id".to_owned(), Value::String(pid.clone()));
    }
    compile_preset_plan(card, &steps_xray, &preset)?;

    if let Some(arr) = doc["presets"].as_array_mut() {
        if let Some(pos) = arr.iter().position(|x| x["id"].as_str() == Some(pid.as_str())) {
            arr[pos] = preset;
        } else {
            arr.push(preset);
        }
    }
    if set_default {
        doc["default_preset_id"] = Value::String(pid);
    }
    validate_and_save_presets_doc(cards_root, card, doc)
}

/// 删除单个预设（至少保留 1 个预设）。
pub fn delete_preset_item(
    cards_root: &Path,
    card: &Value,
    preset_id: &str,
) -> Result<Value, String> {
    let xray = build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();
    let mut doc = build_effective_presets_doc(cards_root, card, &steps_xray);
    let arr = doc["presets"]
        .as_array_mut()
        .ok_or_else(|| "预设列表无效".to_owned())?;
    let before = arr.len();
    arr.retain(|p| p["id"].as_str() != Some(preset_id));
    if arr.len() == before {
        return Err(format!("未找到预设 `{preset_id}`"));
    }
    if arr.is_empty() {
        return Err("至少需要保留 1 个预设，不能全部删除".to_owned());
    }
    validate_and_save_presets_doc(cards_root, card, doc)
}

/// 为试跑/运行解析预设执行包（合并预设 inputs、编译有效计划并提取每步策略上下文）。
pub fn resolve_preset_execution_bundle(
    cards_root: &Path,
    card: &Value,
    preset_id: Option<&str>,
    inline_preset: Option<&Value>,
) -> Result<Option<Value>, String> {
    let xray = build_card_xray(cards_root, card);
    let steps_xray = xray["steps"].as_object().cloned().unwrap_or_default();
    let preset_val = if let Some(inline) = inline_preset.filter(|v| v.is_object()) {
        inline.clone()
    } else if let Some(pid) = preset_id.map(str::trim).filter(|s| !s.is_empty()) {
        let doc = build_effective_presets_doc(cards_root, card, &steps_xray);
        doc["presets"]
            .as_array()
            .and_then(|arr| arr.iter().find(|p| p["id"].as_str() == Some(pid)))
            .cloned()
            .ok_or_else(|| format!("未找到预设 `{pid}`"))?
    } else {
        return Ok(None);
    };

    let plan = compile_preset_plan(card, &steps_xray, &preset_val)?;
    let mut step_strategies = Map::new();
    if let Some(arr) = plan["steps"].as_array() {
        for sp in arr {
            if let Some(sid) = sp["step_id"].as_str() {
                step_strategies.insert(
                    sid.to_owned(),
                    json!({
                        "preset_id": plan["preset_id"],
                        "preset_name": plan["preset_name"],
                        "action": sp["action"],
                        "skip_reason": sp["skip_reason"],
                        "mode": sp["mode"],
                        "mode_label": sp["mode_label"],
                        "disabled_substeps": sp["disabled_substeps"],
                        "guidance": sp["guidance"],
                        "rules": sp["rules"],
                        "params": sp["params"],
                        "gate": sp["gate"],
                    }),
                );
            }
        }
    }

    Ok(Some(json!({
        "preset_id": plan["preset_id"],
        "preset_name": plan["preset_name"],
        "preset_digest": plan["preset_digest"],
        "inputs": preset_val.get("inputs").cloned().unwrap_or_else(|| json!({})),
        "stop_after": plan["stop_after"],
        "skipped_map": plan["skipped_map"],
        "step_strategies": step_strategies,
        "effective_plan": plan,
    })))
}

/// 在伴随脚本（如 server.py）中按函数名定位实现片段（包含紧邻的 @mcp.tool 装饰器，最多 65 行）。
pub fn extract_source_snippet(cards_root: &Path, rel_file: &str, symbol: &str) -> Option<Value> {
    if rel_file.contains("..") || rel_file.starts_with('/') || rel_file.contains('\\') {
        return None;
    }
    let full = cards_root.join(rel_file);
    let content = fs::read_to_string(&full).ok()?;
    let lines: Vec<&str> = content.lines().collect();
    let needles = [
        format!("def {symbol}("),
        format!("async def {symbol}("),
        format!("function {symbol}("),
        format!("fn {symbol}("),
    ];
    let mut def_idx = None;
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if needles.iter().any(|n| trimmed.starts_with(n)) {
            def_idx = Some(idx);
            break;
        }
    }
    let def_idx = def_idx?;

    // 向上回溯紧邻的装饰器行（例如 @mcp.tool()）
    let mut start_idx = def_idx;
    while start_idx > 0 {
        let prev = lines[start_idx - 1].trim();
        if prev.starts_with('@') || prev.starts_with("# ===") {
            start_idx -= 1;
        } else {
            break;
        }
    }

    // 向下找到下一个顶层 def/@/class 或最多 60 行
    let mut end_idx = (def_idx + 1).min(lines.len());
    let max_end = (start_idx + 60).min(lines.len());
    while end_idx < max_end {
        let raw = lines[end_idx];
        let trimmed = raw.trim();
        if end_idx > def_idx + 1
            && !raw.starts_with(' ')
            && !raw.starts_with('\t')
            && (trimmed.starts_with("def ")
                || trimmed.starts_with("async def ")
                || trimmed.starts_with("@mcp.tool")
                || trimmed.starts_with("class ")
                || trimmed.starts_with("if __name__"))
        {
            break;
        }
        end_idx += 1;
    }
    while end_idx > start_idx + 1 && lines[end_idx - 1].trim().is_empty() {
        end_idx -= 1;
    }

    let snippet = lines[start_idx..end_idx].join("\n");
    let truncated = end_idx == max_end && end_idx < lines.len();
    Some(json!({
        "file": rel_file,
        "abs_path": full.to_string_lossy(),
        "symbol": symbol,
        "start_line": start_idx + 1,
        "end_line": end_idx,
        "truncated": truncated,
        "snippet": snippet
    }))
}

/// 列出卡带目录内可供专业代码视角查看的安全文本源码文件（含 1 级子目录，最多 48 个）。
pub fn list_card_code_files(cards_root: &Path) -> Vec<String> {
    const ALLOWED_EXTS: &[&str] = &[
        "py", "js", "mjs", "cjs", "ts", "json", "html", "css", "md", "yaml", "yml", "toml", "sh", "ps1", "rs",
    ];
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(cards_root) else {
        return out;
    };
    let mut top_paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    top_paths.sort();
    for p in top_paths {
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name == "__pycache__" || name == "node_modules" || name == "target" {
            continue;
        }
        if p.is_file() {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if ALLOWED_EXTS.contains(&ext.as_str()) {
                out.push(name.to_owned());
            }
        } else if p.is_dir() {
            let Ok(sub_entries) = fs::read_dir(&p) else {
                continue;
            };
            let mut sub_paths: Vec<PathBuf> = sub_entries.flatten().map(|e| e.path()).collect();
            sub_paths.sort();
            for sp in sub_paths {
                if !sp.is_file() {
                    continue;
                }
                let Some(sname) = sp.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if sname.starts_with('.') {
                    continue;
                }
                let ext = sp.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                if ALLOWED_EXTS.contains(&ext.as_str()) {
                    out.push(format!("{name}/{sname}"));
                }
                if out.len() >= 48 {
                    return out;
                }
            }
        }
        if out.len() >= 48 {
            return out;
        }
    }
    out
}

/// 安全只读读取卡带目录内的单个源码文件，供单节点专业代码入口与企业接口对齐查看（严禁越界读目录外文件）。
pub fn read_card_code_file(
    cards_root: &Path,
    rel_file: &str,
    symbol: Option<&str>,
    line_hint: Option<usize>,
) -> Result<Value, String> {
    let clean = rel_file.trim().replace('\\', "/");
    let clean = clean.trim_start_matches("./");
    if clean.is_empty() || clean.starts_with('/') || clean.contains("..") || clean.contains('\0') {
        return Err("非法代码文件路径".into());
    }
    let canon_root = cards_root
        .canonicalize()
        .map_err(|_| "卡带目录不存在".to_owned())?;
    let target = cards_root.join(clean);
    let canon_target = target
        .canonicalize()
        .map_err(|_| format!("未找到源码文件：{clean}"))?;
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return Err("拒绝越界读取卡带目录外文件".into());
    }
    let meta = fs::metadata(&canon_target).map_err(|e| format!("读取文件信息失败：{e}"))?;
    if meta.len() > 512 * 1024 {
        return Err("文件超过 512KB，暂不支持整文件代码预览".into());
    }
    let content = fs::read_to_string(&canon_target)
        .map_err(|_| "该文件不是可读的 UTF-8 文本代码文件".to_owned())?;
    let total_lines = content.lines().count();
    let ext = canon_target
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let language = match ext.as_str() {
        "py" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "json" => "json",
        "html" => "html",
        "css" => "css",
        "rs" => "rust",
        "md" => "markdown",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        _ => "text",
    };

    let sym = symbol.map(str::trim).filter(|s| !s.is_empty());
    let located = sym.and_then(|s| extract_source_snippet(cards_root, clean, s));
    let (highlight_start, highlight_end) = if let Some(ref loc) = located {
        (
            loc["start_line"].as_u64(),
            loc["end_line"].as_u64(),
        )
    } else if let Some(lh) = line_hint.filter(|n| *n >= 1) {
        let s = (lh as u64).min(total_lines.max(1) as u64);
        (Some(s), Some((s + 24).min(total_lines.max(1) as u64)))
    } else {
        (None, None)
    };

    let abs_display = canon_target
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();

    Ok(json!({
        "ok": true,
        "file": clean,
        "abs_path": abs_display,
        "language": language,
        "total_lines": total_lines,
        "bytes": meta.len(),
        "symbol": sym,
        "highlight_start": highlight_start,
        "highlight_end": highlight_end,
        "content": content,
        "card_files": list_card_code_files(cards_root),
    }))
}

fn list_slot_items(cards_root: &Path, slot: &Value) -> Vec<Value> {
    let kind = slot["kind"].as_str().unwrap_or("");
    let mut items = Vec::new();
    if kind == "directory_json" {
        let Some(dir_rel) = slot["dir"].as_str() else {
            return items;
        };
        if dir_rel.contains("..") || dir_rel.starts_with('/') || dir_rel.contains('\\') {
            return items;
        }
        let dir = cards_root.join(dir_rel);
        let Ok(entries) = fs::read_dir(&dir) else {
            return items;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        paths.sort();
        for path in paths {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let rel = format!("{dir_rel}/{stem}.json");
            let parsed = fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok());
            let display = parsed
                .as_ref()
                .and_then(|v| v["display_name"].as_str())
                .unwrap_or(stem)
                .to_owned();
            items.push(json!({
                "id": stem,
                "display_name": display,
                "path": rel,
                "content": parsed
            }));
        }
    } else if kind == "single_json" {
        if let Some(file_rel) = slot["file"].as_str() {
            if !file_rel.contains("..") && !file_rel.starts_with('/') && !file_rel.contains('\\') {
                let path = cards_root.join(file_rel);
                let parsed = fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok());
                items.push(json!({
                    "id": slot["id"].as_str().unwrap_or("file"),
                    "display_name": slot["title"].as_str().unwrap_or(file_rel),
                    "path": file_rel,
                    "content": parsed
                }));
            }
        }
    }
    items
}

/// 生成整张卡带的透视报告（每步自由度 + 源码片段 + 有界插槽与真实样例）。
pub fn build_card_xray(cards_root: &Path, card: &Value) -> Value {
    let slots_doc = load_slots_manifest(cards_root);
    let has_server_py = cards_root.join("server.py").is_file();

    let mut slots_out = Vec::new();
    if let Some(arr) = slots_doc.as_ref().and_then(|d| d["slots"].as_array()) {
        for slot in arr {
            let items = list_slot_items(cards_root, slot);
            let sample_preview = items.first().and_then(|i| i["content"].clone().into());
            slots_out.push(json!({
                "id": slot["id"],
                "title": slot["title"],
                "freedom": slot["freedom"].as_str().unwrap_or("slot"),
                "kind": slot["kind"],
                "dir": slot.get("dir").cloned().unwrap_or(Value::Null),
                "file": slot.get("file").cloned().unwrap_or(Value::Null),
                "input_key": slot.get("input_key").cloned().unwrap_or(Value::Null),
                "description": slot["description"],
                "required_keys": slot.get("required_keys").cloned().unwrap_or_else(|| json!([])),
                "rgb_keys": slot.get("rgb_keys").cloned().unwrap_or_else(|| json!([])),
                "enum_values": slot.get("enum_values").cloned().unwrap_or_else(|| json!({})),
                "field_hints": slot.get("field_hints").cloned().unwrap_or_else(|| json!({})),
                "vibe_guidance": slot["vibe_guidance"],
                "items": items,
                "sample_preview": sample_preview,
            }));
        }
    }

    let mut steps_map = Map::new();
    let tools = card["tools"].as_object();
    for step in card["steps"].as_array().into_iter().flatten() {
        let Some(step_id) = step["id"].as_str() else {
            continue;
        };
        let tool_alias = step["tool"].as_str().unwrap_or("");
        let tool_def = tools.and_then(|m| m.get(tool_alias));
        let tool_name = tool_def.and_then(|t| t["name"].as_str()).unwrap_or(tool_alias);
        let meta = slots_doc
            .as_ref()
            .and_then(|d| d["steps"].get(step_id));

        let freedom = meta
            .and_then(|m| m["freedom"].as_str())
            .unwrap_or("locked");
        let label = meta
            .and_then(|m| m["label"].as_str())
            .unwrap_or(match freedom {
                "slot" => "有界插槽",
                "vibe" => "AI 现场生成口",
                _ => "固定配方",
            });
        let summary = meta
            .and_then(|m| m["summary"].as_str().or_else(|| m["description"].as_str()))
            .unwrap_or("按卡带工具契约执行该步骤。");
        let code_entry_meta = meta.and_then(|m| m.get("code_entry")).filter(|v| v.is_object());
        let impl_file = code_entry_meta
            .and_then(|c| c["file"].as_str())
            .or_else(|| meta.and_then(|m| m["impl_file"].as_str().or_else(|| m["source_file"].as_str())))
            .or(if has_server_py { Some("server.py") } else { None });
        let impl_symbol = code_entry_meta
            .and_then(|c| c["symbol"].as_str())
            .or_else(|| meta.and_then(|m| m["impl_symbol"].as_str().or_else(|| m["source_symbol"].as_str())))
            .unwrap_or(tool_name);
        let source = impl_file.and_then(|f| extract_source_snippet(cards_root, f, impl_symbol));
        let slot_ids = meta
            .and_then(|m| m["slot_ids"].clone().into())
            .unwrap_or_else(|| json!([]));
        let vibe_guidance = meta
            .and_then(|m| m["vibe_guidance"].as_str())
            .unwrap_or("如需微调该步骤，请结合源码片段与输入输出契约向外部 AI 提出具体改动范围。");
        let output_contract = meta
            .and_then(|m| m.get("output_contract").cloned())
            .unwrap_or(Value::Null);
        let anatomy = meta
            .and_then(|m| m.get("anatomy").cloned())
            .unwrap_or(Value::Null);
        let human_relay = meta
            .and_then(|m| m.get("human_relay").cloned())
            .filter(|v| v.is_object())
            .unwrap_or(Value::Null);

        let mut resolved_anchors = Vec::new();
        if let Some(arr) = code_entry_meta.and_then(|c| c["anchors"].as_array()) {
            for a in arr {
                let a_file = a["file"].as_str().or(impl_file).unwrap_or("");
                let a_sym = a["symbol"].as_str().unwrap_or("");
                let loc = if !a_file.is_empty() && !a_sym.is_empty() {
                    extract_source_snippet(cards_root, a_file, a_sym)
                } else {
                    None
                };
                resolved_anchors.push(json!({
                    "id": a["id"].as_str().unwrap_or(a_sym),
                    "label": a["label"].as_str().unwrap_or(if a_sym.is_empty() { a_file } else { a_sym }),
                    "file": a_file,
                    "symbol": a_sym,
                    "note": a["note"].as_str().unwrap_or(""),
                    "start_line": loc.as_ref().and_then(|l| l["start_line"].as_u64()).or_else(|| a["line_hint"].as_u64()),
                    "end_line": loc.as_ref().and_then(|l| l["end_line"].as_u64()),
                }));
            }
        }
        let code_entry = json!({
            "file": source.as_ref().and_then(|s| s["file"].as_str()).or(impl_file),
            "abs_path": source.as_ref().and_then(|s| s["abs_path"].as_str()).map(|s| s.trim_start_matches(r"\\?\")),
            "symbol": source.as_ref().and_then(|s| s["symbol"].as_str()).or(Some(impl_symbol)),
            "start_line": source.as_ref().and_then(|s| s["start_line"].as_u64()),
            "end_line": source.as_ref().and_then(|s| s["end_line"].as_u64()),
            "tool_binding": {
                "alias": tool_alias,
                "role": tool_def.and_then(|t| t["role"].as_str()).unwrap_or(""),
                "name": tool_name,
            },
            "step_args": step.get("args").cloned().unwrap_or_else(|| json!({})),
            "anchors": resolved_anchors,
            "interface_spec": code_entry_meta
                .and_then(|c| c.get("interface_spec").cloned())
                .unwrap_or(Value::Null),
        });

        let internal_flow = build_internal_flow_for_step(
            step,
            meta,
            &resolved_anchors,
            freedom,
            label,
            summary,
            tool_name,
            &code_entry,
        );

        steps_map.insert(
            step_id.to_owned(),
            json!({
                "step_id": step_id,
                "freedom": freedom,
                "label": label,
                "summary": summary,
                "tool_alias": tool_alias,
                "tool_name": tool_name,
                "slot_ids": slot_ids,
                "vibe_guidance": vibe_guidance,
                "output_contract": output_contract,
                "source": source,
                "anatomy": anatomy,
                "code_entry": code_entry,
                "internal_flow": internal_flow,
                "human_relay": human_relay,
            }),
        );
    }

    let attached_vaults = slots_doc
        .as_ref()
        .and_then(|d| d.get("attached_vaults").cloned())
        .filter(|v| v.is_array())
        .unwrap_or_else(|| json!([]));
    let input_meta = slots_doc
        .as_ref()
        .and_then(|d| d.get("input_meta").cloned())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({}));
    let presets_doc = build_effective_presets_doc(cards_root, card, &steps_map);

    json!({
        "schema": "relay.xray/1",
        "card_id": card["id"],
        "cards_root": cards_root.to_string_lossy(),
        "has_slots_manifest": slots_doc.is_some(),
        "summary": slots_doc.as_ref().and_then(|d| d["summary"].as_str()).unwrap_or(""),
        "steps": steps_map,
        "slots": slots_out,
        "input_meta": input_meta,
        "attached_vaults": attached_vaults,
        "presets_doc": presets_doc,
    })
}

/// 按 slots.json 强契约校验并写入一个有界插槽文件（返回写入路径与关联的 input_key）。
pub fn validate_and_write_slot_item(
    cards_root: &Path,
    slot_id: &str,
    item_id: Option<&str>,
    mut content: Value,
) -> Result<Value, String> {
    let slots_doc = load_slots_manifest(cards_root)
        .ok_or_else(|| "当前卡带未声明 slots.json 有界插槽契约".to_owned())?;
    let slot = slots_doc["slots"]
        .as_array()
        .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(slot_id)))
        .ok_or_else(|| format!("未找到插槽 `{slot_id}`，请先调用 cf_desk_overview 查看可用 slots"))?;

    let obj = content
        .as_object_mut()
        .ok_or_else(|| "content 必须是 JSON 对象".to_owned())?;

    let kind = slot["kind"].as_str().unwrap_or("");
    let (target_rel, final_item_id) = if kind == "directory_json" {
        let dir_rel = slot["dir"]
            .as_str()
            .filter(|d| !d.contains("..") && !d.starts_with('/') && !d.contains('\\'))
            .ok_or_else(|| "插槽目录配置非法".to_owned())?;
        let raw_id = item_id
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .or_else(|| obj.get("id").and_then(Value::as_str).map(str::to_owned))
            .ok_or_else(|| "directory_json 类型插槽必须提供 item_id（或在 content.id 中指定）".to_owned())?;
        if !is_safe_item_slug(&raw_id) {
            return Err(format!(
                "item_id `{raw_id}` 非法：只允许 1~48 位小写英文/数字/短横线/下划线，且须以字母或数字开头"
            ));
        }
        obj.insert("id".to_owned(), Value::String(raw_id.clone()));
        (format!("{dir_rel}/{raw_id}.json"), raw_id)
    } else if kind == "single_json" {
        let file_rel = slot["file"]
            .as_str()
            .filter(|f| !f.contains("..") && !f.starts_with('/') && !f.contains('\\'))
            .ok_or_else(|| "插槽文件路径配置非法".to_owned())?;
        (file_rel.to_owned(), slot_id.to_owned())
    } else {
        return Err(format!("不支持的插槽类型 `{kind}`"));
    };

    // 1. 必填键校验
    if let Some(req_keys) = slot["required_keys"].as_array() {
        let mut missing = Vec::new();
        for key in req_keys.iter().filter_map(Value::as_str) {
            if !obj.contains_key(key) {
                missing.push(key);
            }
        }
        if !missing.is_empty() {
            return Err(format!(
                "缺少必填字段：{}（请先调用 cf_slot_read 查看样例模板字段）",
                missing.join(", ")
            ));
        }
    }

    // 2. RGB [0..255, 0..255, 0..255] 三元组校验
    if let Some(rgb_keys) = slot["rgb_keys"].as_array() {
        for key in rgb_keys.iter().filter_map(Value::as_str) {
            let valid_rgb = obj
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|arr| {
                    arr.len() == 3
                        && arr
                            .iter()
                            .all(|v| v.as_u64().is_some_and(|n| n <= 255))
                });
            if !valid_rgb {
                return Err(format!(
                    "颜色字段 `{key}` 必须是 3 个 0~255 整数组成的 RGB 数组，例如 [249, 249, 247]"
                ));
            }
        }
    }

    // 3. 枚举值校验
    if let Some(enum_map) = slot["enum_values"].as_object() {
        for (key, allowed) in enum_map {
            let allowed_list: Vec<&str> = allowed
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let actual = obj.get(key).and_then(Value::as_str).unwrap_or("");
            if !allowed_list.contains(&actual) {
                return Err(format!(
                    "字段 `{key}` 的值 `{actual}` 不在允许枚举中，可选值：{}",
                    allowed_list.join(" / ")
                ));
            }
        }
    }

    let full_path = target_rel
        .split('/')
        .fold(cards_root.to_path_buf(), |acc, seg| acc.join(seg));
    if let Some(parent) = full_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建插槽目录失败：{e}"))?;
    }
    let pretty = serde_json::to_string_pretty(&content).map_err(|e| e.to_string())?;
    fs::write(&full_path, format!("{pretty}\n")).map_err(|e| format!("写入插槽文件失败：{e}"))?;

    Ok(json!({
        "ok": true,
        "slot_id": slot_id,
        "item_id": final_item_id,
        "path": target_rel,
        "abs_path": full_path.to_string_lossy().trim_start_matches(r"\\?\"),
        "input_key": slot.get("input_key").cloned().unwrap_or(Value::Null),
        "content": content,
    }))
}

/// 构造低学习成本的 6 个作者设计台 MCP 工具列表。
pub fn build_author_mcp_tools() -> Vec<Tool> {
    let tool = |name: &'static str, desc: &'static str, schema: Value, read_only: bool| {
        Tool::new(name, desc, schema.as_object().expect("object schema").clone()).with_annotations(
            ToolAnnotations::new()
                .read_only(read_only)
                .destructive(false)
                .idempotent(read_only)
                .open_world(false),
        )
    };

    vec![
        tool(
            "cf_desk_overview",
            "Start here! One-call overview of the open CartridgeFlow Author Desk: active card topology, each step's freedom tier (locked/slot/vibe), declared bounded slots & samples, and current public/fixed input boundaries.",
            json!({
                "type": "object",
                "properties": {
                    "card_id": {"type": "string", "description": "Optional card ID; defaults to the first/active card."}
                },
                "additionalProperties": false
            }),
            true,
        ),
        tool(
            "cf_step_xray",
            "Inspect a specific step's real internal implementation (source file, line numbers, code snippet), freedom tier, input/output contract, and associated slot IDs.",
            json!({
                "type": "object",
                "properties": {
                    "step_id": {"type": "string", "description": "Step ID from cf_desk_overview (e.g. render_video)."},
                    "card_id": {"type": "string", "description": "Optional card ID."}
                },
                "required": ["step_id"],
                "additionalProperties": false
            }),
            true,
        ),
        tool(
            "cf_slot_read",
            "Read a bounded slot's contract (required_keys, rgb_keys, enum_values, vibe_guidance) and full JSON content of existing sample items so you can author a new item accurately.",
            json!({
                "type": "object",
                "properties": {
                    "slot_id": {"type": "string", "description": "Slot ID from cf_desk_overview (e.g. motion_template)."},
                    "item_id": {"type": "string", "description": "Optional specific item ID to focus on."}
                },
                "required": ["slot_id"],
                "additionalProperties": false
            }),
            true,
        ),
        tool(
            "cf_slot_upsert",
            "Create or update a bounded slot JSON item (e.g. a new motion template in templates/<item_id>.json). Automatically validates against the slot schema, updates choices in the live Author Desk draft, and optionally sets it as the default value.",
            json!({
                "type": "object",
                "properties": {
                    "slot_id": {"type": "string", "description": "Target slot ID (e.g. motion_template)."},
                    "item_id": {"type": "string", "description": "Lowercase slug for directory_json slots (e.g. warm-paper-editorial)."},
                    "content": {"type": "object", "description": "Complete JSON object matching the slot's required_keys and types."},
                    "set_as_default": {"type": "boolean", "description": "If true, also sets this item_id as the default value for the slot's linked input_key in the live draft."}
                },
                "required": ["slot_id", "content"],
                "additionalProperties": false
            }),
            false,
        ),
        tool(
            "cf_draft_update",
            "Modify the live Author Desk draft: update title/export_name/steward_note, toggle public/fixed input boundaries and defaults (input_updates), or adjust step topology. Syncs live to the desktop canvas.",
            json!({
                "type": "object",
                "properties": {
                    "title": {"type": "string", "description": "Optional new display title for the card."},
                    "export_name": {"type": "string", "description": "Optional export folder slug (ASCII letters/digits/hyphens)."},
                    "steward_note": {"type": "string", "description": "Optional business focus note for the default instance steward."},
                    "input_updates": {
                        "type": "array",
                        "description": "Partial updates to input fields by key. When setting public=false, the field's default value is locked into fixed_inputs and hidden from the client runtime form.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "key": {"type": "string"},
                                "public": {"type": "boolean"},
                                "default": {"type": "string"},
                                "label": {"type": "string"},
                                "choices": {"type": "array", "items": {"type": "string"}}
                            },
                            "required": ["key"],
                            "additionalProperties": false
                        }
                    },
                    "add_step": {
                        "type": "object",
                        "description": "Optional new step to append (id, tool, optional dep_step).",
                        "properties": {
                            "id": {"type": "string"},
                            "tool": {"type": "string"},
                            "dep_step": {"type": "string"}
                        },
                        "required": ["id", "tool"],
                        "additionalProperties": false
                    },
                    "preset_upsert": {
                        "type": "object",
                        "description": "Optional strategy-level preset object ({id, name, purpose, badge, inputs, stop_after, steps, execution}) to create or update in presets.json."
                    },
                    "preset_set_default": {
                        "type": "boolean",
                        "description": "When used with preset_upsert, also marks that preset as default_preset_id."
                    },
                    "preset_delete": {
                        "type": "string",
                        "description": "Optional preset id to remove from presets.json (at least 1 preset must remain)."
                    }
                },
                "additionalProperties": false
            }),
            false,
        ),
        tool(
            "cf_validate_and_export",
            "Validate the live draft via C1 card rules + view contract; set export=true to write a portable relay.package/1 directory (named <export_name>-<timestamp>-<seq>) and automatically verify it with C2a package_inspect.",
            json!({
                "type": "object",
                "properties": {
                    "export": {"type": "boolean", "description": "When true, exports a portable package and runs C2a verification."},
                    "export_name": {"type": "string", "description": "Optional prefix slug for the exported folder name (a unique timestamp-seq suffix is appended automatically)."}
                },
                "additionalProperties": false
            }),
            false,
        ),
        tool(
            "cf_step_trial",
            "REAL LIVE NODE TRIAL (no prepare, isolated from formal R3a records): execute a single step (or downstream cascade / parameter sweep) using the exact same R1 bindings & sandbox as production. Returns preview images directly as MCP ImageContent, structured check summary, diff vs previous/locked trial, and unsanitized real error + stderr tail on failure.",
            json!({
                "type": "object",
                "properties": {
                    "step_id": {"type": "string", "description": "Target step ID from cf_desk_overview."},
                    "card_id": {"type": "string", "description": "Optional card ID."},
                    "overrides": {"type": "object", "description": "Optional card input overrides for this trial (e.g. {\"skin\": \"calico-scarf\"})."},
                    "upstream_overrides": {"type": "object", "description": "Optional explicit JSON outputs for upstream steps (keyed by upstream step_id). When omitted, automatically reuses locked version > latest trial."},
                    "downstream": {"type": "boolean", "description": "If true, runs step_id AND all reachable downstream steps in one call (respecting preset stop_after/bypass), returning all produced images."},
                    "auto_upstream": {"type": "boolean", "description": "If true, automatically runs missing upstream prerequisites that have neither locked nor latest trial output."},
                    "preset_id": {"type": "string", "description": "Optional strategy preset ID from presets.json to apply inputs, stop_after, bypass, and per-step strategy context."},
                    "stop_after": {"type": "string", "description": "Optional step_id where downstream execution stops cleanly."},
                    "sweep": {
                        "type": "object",
                        "description": "Optional batch parameter sweep (up to 6 values) reusing warm subprocesses to compare variants side-by-side.",
                        "properties": {
                            "param": {"type": "string", "description": "Input key to sweep."},
                            "values": {"type": "array", "items": {}, "minItems": 2, "maxItems": 6}
                        },
                        "required": ["param", "values"],
                        "additionalProperties": false
                    }
                },
                "required": ["step_id"],
                "additionalProperties": false
            }),
            false,
        ),
        tool(
            "cf_trial_read",
            "List recent draft trials and locked step versions, OR inspect a specific trial_id in detail (with optional full output JSON, full stderr.log, and preview images).",
            json!({
                "type": "object",
                "properties": {
                    "trial_id": {"type": "string", "description": "Specific trial ID (e.g. trial-0001). Omit to list recent trials and locked steps."},
                    "step_id": {"type": "string", "description": "Optional step_id filter when listing trials."},
                    "include_logs": {"type": "boolean", "description": "When reading a trial_id, include complete stderr.log content."},
                    "include_output": {"type": "boolean", "description": "When reading a trial_id, include complete untruncated step output JSON."},
                    "include_images": {"type": "boolean", "description": "When reading a trial_id, attach preview images as MCP ImageContent (default false when reading text logs)."},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "Max items when listing trials (default 15)."}
                },
                "additionalProperties": false
            }),
            true,
        ),
        tool(
            "cf_trial_feedback",
            "Read human bounding-box visual annotations drawn on trial preview images in the Author Desk UI (e.g. trial-0012 + bbox coordinates + 'ears too big'), or mark an annotation resolved.",
            json!({
                "type": "object",
                "properties": {
                    "trial_id": {"type": "string", "description": "Optional trial_id filter."},
                    "step_id": {"type": "string", "description": "Optional step_id filter."},
                    "unresolved_only": {"type": "boolean", "description": "Default true; set false to include resolved annotations."},
                    "resolve_id": {"type": "string", "description": "Optional annotation ID (e.g. ann-0001) to mark as resolved."}
                },
                "additionalProperties": false
            }),
            false,
        ),
        tool(
            "cf_trial_promote",
            "Promote a human-approved draft trial (trial-NNNN) into the locked baseline for its step, automatically recording version, approver, reason, and output digest in pinned.json and CHANGELOG.md.",
            json!({
                "type": "object",
                "properties": {
                    "trial_id": {"type": "string", "description": "Trial ID to promote (e.g. trial-0012)."},
                    "step_id": {"type": "string", "description": "Optional step_id inside a downstream trial; defaults to the trial's primary step_id."},
                    "reason": {"type": "string", "description": "Required explanation of why this version was approved/changed."},
                    "approved_by": {"type": "string", "description": "Approver name (e.g. human author name; defaults to 'author')."}
                },
                "required": ["trial_id", "reason"],
                "additionalProperties": false
            }),
            false,
        ),
    ]
}

fn looks_like_raw_code_choice(val: &str) -> bool {
    let s = val.trim();
    if s.is_empty() {
        return false;
    }
    if matches!(s, "9:16" | "16:9" | "1:1" | "3:4" | "4:3") {
        return false;
    }
    if s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c == ':' || c == '%') {
        return false;
    }
    // 含中文/非 ASCII 字符说明已是自然语言，不是裸英文代号
    if !s.is_ascii() {
        return false;
    }
    s.chars().any(|c| c.is_ascii_alphabetic())
}

fn dir_contains_markdown(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown") {
                    return true;
                }
            }
        }
    }
    false
}

/// 创作者可读性静态门禁（`ux_lint`）：
/// 自动检查节点标题长度、参数枚举是否补齐 `input_meta.choice_labels` 中文注释、参数用途说明、
/// 有界插槽是否具备中文 `title`/`description`，以及卡带文档目录是否已通过 `docs_vault` 挂载到画布。
pub fn audit_card_ux_contract(cards_root: &Path, card: &Value, view_inputs: &[Value]) -> Value {
    let card_id = card["id"].as_str().unwrap_or("").trim();
    let card_sub = cards_root.join(card_id);
    let card_dir = if !card_id.is_empty()
        && (card_sub.join("slots.json").is_file() || card_sub.join("card.json").is_file())
    {
        card_sub
    } else {
        cards_root.to_path_buf()
    };
    let slots_doc = load_slots_manifest(&card_dir);
    let mut issues: Vec<Value> = Vec::new();

    let input_meta = slots_doc
        .as_ref()
        .and_then(|d| d.get("input_meta"))
        .and_then(Value::as_object);

    // 收集已通过有界视觉槽提供 display_name 的枚举 ID（避免主题卡带误报）
    let mut slot_named_choices: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    if let Some(slots_arr) = slots_doc.as_ref().and_then(|d| d["slots"].as_array()) {
        for slot in slots_arr {
            let sid = slot["id"].as_str().unwrap_or("").trim();
            let title = slot["title"].as_str().or_else(|| slot["label"].as_str()).unwrap_or("").trim();
            let desc = slot["description"].as_str().unwrap_or("").trim();
            if !sid.is_empty() && (title.is_empty() || title == sid || desc.is_empty()) {
                issues.push(json!({
                    "code": "missing_slot_human_meta",
                    "severity": "error",
                    "target": sid,
                    "message": format!("插槽「{sid}」缺少清晰的中文 title 或一句话 description，创作者在节点浮窗里看不懂用途。")
                }));
            }
            if let Some(ik) = slot["input_key"].as_str().filter(|s| !s.trim().is_empty()) {
                let items = list_slot_items(&card_dir, slot);
                let set = slot_named_choices.entry(ik.to_owned()).or_default();
                for it in items {
                    if let (Some(id), Some(dn)) = (it["id"].as_str(), it["display_name"].as_str()) {
                        if !dn.trim().is_empty() && dn.trim() != id {
                            set.insert(id.to_owned());
                        }
                    }
                }
            }
        }
    }

    // 1. 节点标题长度体检（建议 4～6 字，超过 10 字则告警）
    if let Some(steps_obj) = slots_doc.as_ref().and_then(|d| d["steps"].as_object()) {
        for (sid, smeta) in steps_obj {
            if let Some(lbl) = smeta.get("label").and_then(Value::as_str) {
                let short = lbl.split('·').next_back().unwrap_or(lbl).trim();
                if short.chars().count() > 10 {
                    issues.push(json!({
                        "code": "long_step_label",
                        "severity": "warn",
                        "target": sid,
                        "message": format!("节点「{sid}」标题「{short}」过长（{} 字，建议控制在 4～6 个中文字避免画布挤压）。", short.chars().count())
                    }));
                }
            }
        }
    }

    // 2. 参数枚举代号中文注释 + 用途说明体检
    for inp in view_inputs {
        let key = inp["key"].as_str().unwrap_or("").trim();
        if key.is_empty() {
            continue;
        }
        let meta = input_meta.and_then(|m| m.get(key)).and_then(Value::as_object);
        let choice_labels = meta
            .and_then(|m| m.get("choice_labels"))
            .and_then(Value::as_object);
        let slot_named = slot_named_choices.get(key);

        if let Some(choices) = inp.get("choices").and_then(Value::as_array) {
            let mut missing: Vec<String> = Vec::new();
            for ch in choices {
                let Some(val) = ch.as_str() else { continue };
                if !looks_like_raw_code_choice(val) {
                    continue;
                }
                let has_label = choice_labels
                    .and_then(|m| m.get(val))
                    .and_then(Value::as_str)
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
                let has_slot_name = slot_named.map(|s| s.contains(val)).unwrap_or(false);
                if !has_label && !has_slot_name {
                    missing.push(val.to_owned());
                }
            }
            if !missing.is_empty() {
                issues.push(json!({
                    "code": "missing_choice_label",
                    "severity": "error",
                    "target": key,
                    "missing_choices": missing,
                    "message": format!(
                        "参数「{key}」包含未加中文注释的英文代号（{}），请在 slots.json 的 input_meta.{key}.choice_labels 补齐中文含义。",
                        missing.join(", ")
                    )
                }));
            }
        }

        if slots_doc.is_some() {
            let has_desc = meta
                .and_then(|m| m.get("description"))
                .and_then(Value::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if !has_desc {
                issues.push(json!({
                    "code": "missing_input_description",
                    "severity": "warn",
                    "target": key,
                    "message": format!("参数「{key}」缺少一句人话用途说明，建议在 slots.json 的 input_meta.{key}.description 补齐。")
                }));
            }
        }
    }

    // 3. 文档/Skill 目录是否已挂载为画布下挂仓
    if card_dir.is_dir() {
        let vaults = slots_doc
            .as_ref()
            .and_then(|d| d["attached_vaults"].as_array())
            .cloned()
            .unwrap_or_default();
        for cand_dir in ["skill", "docs", "prompts"] {
            let sub = card_dir.join(cand_dir);
            if !sub.is_dir() || !dir_contains_markdown(&sub) {
                continue;
            }
            let covered = vaults.iter().any(|v| {
                let d = v["dir"].as_str().or_else(|| v["asset_dir"].as_str()).unwrap_or("");
                let e = v["entry"].as_str().unwrap_or("");
                d == cand_dir || d.starts_with(&format!("{cand_dir}/")) || e.starts_with(&format!("{cand_dir}/"))
            });
            if !covered {
                issues.push(json!({
                    "code": "unattached_docs_dir",
                    "severity": "warn",
                    "target": cand_dir,
                    "message": format!("卡带内存在文档目录「{cand_dir}/」但未挂到画布，建议在 slots.json -> attached_vaults 声明 kind: \"docs_vault\", dir: \"{cand_dir}\"，平台自动渲染资产清单与 Markdown 预览。")
                }));
            }
        }
    }

    let error_count = issues.iter().filter(|i| i["severity"] == "error").count();
    let warn_count = issues.iter().filter(|i| i["severity"] == "warn").count();
    let fix_hint = if issues.is_empty() {
        String::new()
    } else {
        format!(
            "UX 可读性门禁检出 {} 项待修（{} 错误 / {} 提醒）：请先按 ux_lint.issues 补齐 slots.json 的 input_meta / 插槽说明 / docs_vault 挂载后再交付。",
            issues.len(),
            error_count,
            warn_count
        )
    };
    json!({
        "ok": issues.is_empty(),
        "error_count": error_count,
        "warn_count": warn_count,
        "issue_count": issues.len(),
        "issues": issues,
        "fix_hint": fix_hint,
    })
}

fn ends_with_ellipsis(s: &str) -> bool {
    let t = s.trim();
    t.ends_with('…') || t.ends_with("...")
}

fn contains_raw_code_token(s: &str) -> bool {
    s.contains("=True")
        || s.contains("=False")
        || s.contains("来源：gold_catalog")
        || s.contains("来源：topic_bank_meta")
        || s.contains("来源：custom_premise")
}

/// 试跑输出可读性门禁：检查 `data_trace` 是否出现手动 `…` 截断或未翻译英文/布尔代号。
pub fn audit_trial_trace_ux(steps_outputs: &[(String, Value)]) -> Value {
    let mut issues: Vec<Value> = Vec::new();
    for (step_id, out) in steps_outputs {
        let Some(stages) = out
            .get("data_trace")
            .and_then(|t| t.get("stages"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        let mut saw_trunc = false;
        let mut saw_raw = false;
        for st in stages {
            if let Some(pairs) = st.get("pairs").and_then(Value::as_array) {
                for p in pairs {
                    for field in ["after_text", "after_caption", "after_badge"] {
                        if let Some(txt) = p.get(field).and_then(Value::as_str) {
                            if !saw_trunc && ends_with_ellipsis(txt) {
                                saw_trunc = true;
                                issues.push(json!({
                                    "code": "truncated_trace_field",
                                    "severity": "error",
                                    "target": step_id,
                                    "field": field,
                                    "sample": txt.chars().take(48).collect::<String>(),
                                    "message": format!("步骤「{step_id}」试跑轨迹字段 `{field}` 出现手动截断省略号（…），请输出完整正文或完整画面描述。")
                                }));
                            }
                        }
                    }
                    if let Some(bm) = p.get("before_meta").and_then(Value::as_str) {
                        if !saw_raw && contains_raw_code_token(bm) {
                            saw_raw = true;
                            issues.push(json!({
                                "code": "raw_code_in_trace",
                                "severity": "warn",
                                "target": step_id,
                                "sample": bm,
                                "message": format!("步骤「{step_id}」试跑标签 `{bm}` 含有未翻译英文代号或原始布尔值，请转为自然中文。")
                            }));
                        }
                    }
                }
            }
            for arr_key in ["kept", "dropped"] {
                if let Some(items) = st.get(arr_key).and_then(Value::as_array) {
                    for it in items {
                        for f in ["source", "reason"] {
                            if let Some(txt) = it.get(f).and_then(Value::as_str) {
                                if !saw_raw && contains_raw_code_token(txt) {
                                    saw_raw = true;
                                    issues.push(json!({
                                        "code": "raw_code_in_trace",
                                        "severity": "warn",
                                        "target": step_id,
                                        "sample": txt.chars().take(60).collect::<String>(),
                                        "message": format!("步骤「{step_id}」质检/筛选明细露出原始布尔/英文标记（如 `=True`），请改为自然中文。")
                                    }));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    json!({
        "ok": issues.is_empty(),
        "issue_count": issues.len(),
        "issues": issues,
    })
}
