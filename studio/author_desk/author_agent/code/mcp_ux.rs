//! C3c 作者设计台 MCP 工具契约定义与创作者可读性静态/试跑轨迹门禁（ux_lint）。

use rmcp::model::{Tool, ToolAnnotations};
use serde_json::{Value, json};
use std::{fs, path::Path};

use super::{bridge_presets::load_slots_manifest, xray_slots::list_slot_items};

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
