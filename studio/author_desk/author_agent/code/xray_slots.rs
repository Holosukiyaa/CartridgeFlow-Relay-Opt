//! C3c 卡带内部数据流合成、源码片段透视、安全代码浏览、整卡 X-Ray 与有界插槽写入。

use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::bridge_presets::{
    build_effective_presets_doc, is_safe_item_slug, load_slots_manifest,
};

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

pub(super) fn list_slot_items(cards_root: &Path, slot: &Value) -> Vec<Value> {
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
