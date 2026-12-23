//! C3c 设计台实时桥接状态、清单校验辅助与策略级预设编译器/持久化。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::xray_slots::build_card_xray;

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
