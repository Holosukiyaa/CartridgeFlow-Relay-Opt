//! C3d 试跑步骤拓扑规划、上游祖先链解析、体检摘要/数值差异计算与紧凑 MCP 回包拼装。

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::store::TrialRecord;

pub const MAX_INLINE_OUTPUT_CHARS: usize = 4_096;

/// 计算单步或向下级联的执行拓扑序列（以及缺失的前置依赖）。
pub fn plan_trial_steps(card: &Value, target_step: &str, downstream: bool) -> Result<(Vec<String>, Vec<String>), String> {
    let steps = card["steps"]
        .as_array()
        .ok_or("卡带缺少 steps 数组")?;
    let mut step_order = Vec::new();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut rev_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for s in steps {
        let Some(sid) = s["id"].as_str() else {
            continue;
        };
        step_order.push(sid.to_owned());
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

    if !deps_map.contains_key(target_step) {
        return Err(format!(
            "步骤 `{target_step}` 不存在于卡带中（可选步骤：{}）",
            step_order.join(", ")
        ));
    }

    let mut target_set = BTreeSet::new();
    target_set.insert(target_step.to_owned());
    if downstream {
        let mut q = VecDeque::new();
        q.push_back(target_step.to_owned());
        while let Some(cur) = q.pop_front() {
            if let Some(children) = rev_map.get(&cur) {
                for ch in children {
                    if target_set.insert(ch.clone()) {
                        q.push_back(ch.clone());
                    }
                }
            }
        }
    }

    // 保持原始拓扑顺序（假定 card 已通过 C1 拓扑校验，同时做一次 Kahn 排序保证依赖前置）
    let mut selected: Vec<String> = step_order
        .iter()
        .filter(|s| target_set.contains(*s))
        .cloned()
        .collect();
    // 简单拓扑调整：确保 selected 内部依赖先执行
    let mut ordered = Vec::new();
    let mut remaining = selected.clone();
    for _ in 0..(remaining.len() + 1) {
        let mut progressed = false;
        let mut next_rem = Vec::new();
        for sid in remaining {
            let ready = deps_map[&sid]
                .iter()
                .all(|d| !target_set.contains(d) || ordered.iter().any(|o| o == d));
            if ready {
                ordered.push(sid);
                progressed = true;
            } else {
                next_rem.push(sid);
            }
        }
        remaining = next_rem;
        if remaining.is_empty() || !progressed {
            break;
        }
    }
    ordered.extend(remaining);
    selected = ordered;

    // 收集所有外部上游依赖（属于祖先链但不在 selected 中）
    let mut external_deps = Vec::new();
    for sid in &selected {
        for dep in &deps_map[sid] {
            if !target_set.contains(dep) && !external_deps.iter().any(|x| x == dep) {
                external_deps.push(dep.clone());
            }
        }
    }
    Ok((selected, external_deps))
}

/// 递归查找满足某个缺失前置步骤的全部上游祖先链（按拓扑顺序返回）。
pub fn collect_ancestor_chain(card: &Value, needed: &[String], have: &BTreeSet<String>) -> Vec<String> {
    let steps = card["steps"].as_array().cloned().unwrap_or_default();
    let mut deps_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut step_order = Vec::new();
    for s in &steps {
        if let Some(sid) = s["id"].as_str() {
            step_order.push(sid.to_owned());
            let deps = s["args"]
                .as_object()
                .map(|m| {
                    m.values()
                        .filter_map(|v| v.get("step").and_then(Value::as_str).map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            deps_map.insert(sid.to_owned(), deps);
        }
    }
    let mut missing = BTreeSet::new();
    let mut q: VecDeque<String> = needed.iter().cloned().collect();
    while let Some(cur) = q.pop_front() {
        if have.contains(&cur) || !missing.insert(cur.clone()) {
            continue;
        }
        if let Some(ds) = deps_map.get(&cur) {
            for d in ds {
                if !have.contains(d) {
                    q.push_back(d.clone());
                }
            }
        }
    }
    step_order
        .into_iter()
        .filter(|s| missing.contains(s))
        .collect()
}

/// 从工具返回的 JSON 输出提取结构化体检/检查摘要（不写死特定业务字段，兼容常见结构）。
pub fn extract_checks_summary(output: &Value) -> Value {
    let Some(obj) = output.as_object() else {
        return json!({});
    };
    let mut summary = Map::new();
    for key in [
        "ok",
        "all_passed",
        "errors",
        "warnings",
        "error_count",
        "warning_count",
        "physics_summary",
        "summary",
        "stats",
        "checks",
        "bones",
        "frames",
        "frames_checked",
        "duration_sec",
        "style_summary",
        "clips",
    ] {
        if let Some(v) = obj.get(key) {
            summary.insert(key.to_owned(), v.clone());
        }
    }
    Value::Object(summary)
}

/// 递归对比前后两次试跑（或与锁定版本）的数值/布尔/短字符串差异（最多返回 24 项）。
pub fn compute_value_diff(before: &Value, after: &Value) -> Value {
    fn walk(prefix: &str, a: &Value, b: &Value, out: &mut Vec<Value>) {
        if out.len() >= 24 || a == b {
            return;
        }
        match (a, b) {
            (Value::Object(ma), Value::Object(mb)) => {
                let mut keys = BTreeSet::new();
                keys.extend(ma.keys().cloned());
                keys.extend(mb.keys().cloned());
                for k in keys {
                    if out.len() >= 24 {
                        break;
                    }
                    let path = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    match (ma.get(&k), mb.get(&k)) {
                        (Some(va), Some(vb)) => walk(&path, va, vb, out),
                        (Some(va), None) => out.push(json!({"path": path, "before": va, "after": null})),
                        (None, Some(vb)) => out.push(json!({"path": path, "before": null, "after": vb})),
                        (None, None) => {}
                    }
                }
            }
            (Value::Number(na), Value::Number(nb)) => {
                let delta = match (na.as_f64(), nb.as_f64()) {
                    (Some(fa), Some(fb)) => json!(((fb - fa) * 1000.0).round() / 1000.0),
                    _ => Value::Null,
                };
                out.push(json!({"path": prefix, "before": na, "after": nb, "delta": delta}));
            }
            (Value::Bool(_), Value::Bool(_)) => {
                out.push(json!({"path": prefix, "before": a, "after": b}));
            }
            (Value::String(sa), Value::String(sb)) => {
                if sa.chars().count() <= 120 && sb.chars().count() <= 120 {
                    out.push(json!({"path": prefix, "before": sa, "after": sb}));
                } else {
                    out.push(json!({
                        "path": prefix,
                        "before_len": sa.len(),
                        "after_len": sb.len(),
                        "changed": true
                    }));
                }
            }
            (Value::Array(aa), Value::Array(ab)) => {
                if aa.len() != ab.len() {
                    out.push(json!({
                        "path": format!("{prefix}.length"),
                        "before": aa.len(),
                        "after": ab.len(),
                        "delta": (ab.len() as i64) - (aa.len() as i64)
                    }));
                }
                for (i, (va, vb)) in aa.iter().zip(ab.iter()).take(8).enumerate() {
                    walk(&format!("{prefix}[{i}]"), va, vb, out);
                }
            }
            _ => {
                out.push(json!({"path": prefix, "before": a, "after": b}));
            }
        }
    }
    let mut changes = Vec::new();
    walk("", before, after, &mut changes);
    json!({
        "changed_count": changes.len(),
        "changes": changes
    })
}

/// 生成给 MCP 返回的紧凑摘要（默认短小精悍，绝不静默截断：截断了就明确标明字节数与完整拉取方式）。
pub fn build_compact_trial_payload(record: &TrialRecord, next_hint: &str) -> Value {
    let steps_compact: Vec<Value> = record
        .steps
        .iter()
        .map(|s| {
            let mut out_preview = Value::Null;
            let mut output_truncated = false;
            let mut output_bytes = 0usize;
            if let Some(o) = &s.output {
                let raw = serde_json::to_string(o).unwrap_or_default();
                output_bytes = raw.len();
                if raw.chars().count() <= MAX_INLINE_OUTPUT_CHARS {
                    out_preview = o.clone();
                } else {
                    output_truncated = true;
                    let head: String = raw.chars().take(1_200).collect();
                    out_preview = json!({
                        "_truncated": true,
                        "total_bytes": output_bytes,
                        "preview": format!("{head}..."),
                        "read_full": format!("Call cf_trial_read(trial_id=\"{}\", include_output=true)", record.trial_id)
                    });
                }
            }
            json!({
                "step_id": s.step_id,
                "tool_name": s.tool_name,
                "ok": s.ok,
                "elapsed_ms": s.elapsed_ms,
                "variant": s.variant,
                "error_code": s.error_code,
                "error_message": s.error_message,
                "checks": s.checks,
                "output_digest": s.output_digest,
                "output_truncated": output_truncated,
                "output_bytes": output_bytes,
                "output": out_preview
            })
        })
        .collect();

    json!({
        "ok": record.ok,
        "trial_id": record.trial_id,
        "card_id": record.card_id,
        "step_id": record.step_id,
        "mode": record.mode,
        "preset_id": record.preset_id,
        "preset_name": record.preset_name,
        "stop_after": record.stop_after,
        "skipped_steps": record.skipped_steps,
        "awaiting_human_step": record.awaiting_human_step,
        "elapsed_ms": record.elapsed_ms,
        "exit_code": record.exit_code,
        "error": record.error_code.as_ref().map(|c| json!({
            "code": c,
            "message": record.error_message,
            "stderr_tail": record.stderr_tail,
            "stderr_truncated": record.stderr_truncated,
            "stderr_lines_omitted": record.stderr_lines_omitted,
            "stderr_total_bytes": record.stderr_total_bytes,
            "read_full_logs": format!("Call cf_trial_read(trial_id=\"{}\", include_logs=true)", record.trial_id)
        })),
        "upstream_sources": record.upstream_sources,
        "steps": steps_compact,
        "images": record.images.iter().map(|m| json!({
            "index": m.index,
            "label": m.label,
            "step_id": m.step_id,
            "media_type": m.media_type,
            "bytes": m.bytes,
            "width": m.width,
            "height": m.height,
            "variant": m.variant,
            "abs_path": m.abs_path
        })).collect::<Vec<_>>(),
        "prev_trial_id": record.prev_trial_id,
        "locked_trial_id": record.locked_trial_id,
        "diff_vs_prev": record.diff_vs_prev,
        "diff_vs_locked": record.diff_vs_locked,
        "stderr_summary": {
            "total_bytes": record.stderr_total_bytes,
            "truncated": record.stderr_truncated,
            "lines_omitted": record.stderr_lines_omitted,
            "tail": if record.ok { String::new() } else { record.stderr_tail.clone() },
            "full_logs_hint": if record.stderr_total_bytes > 0 {
                Some(format!("Call cf_trial_read(trial_id=\"{}\", include_logs=true)", record.trial_id))
            } else {
                None
            }
        },
        "draft_only": true,
        "next_hint": next_hint
    })
}
