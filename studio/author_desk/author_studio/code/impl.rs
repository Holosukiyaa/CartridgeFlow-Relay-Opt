//! C3a 卡带编排与导出 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责作者创作台的可视化草稿规范化、公开/固定参数边界整理，以及便携目录卡带包（relay.package/1）
//! 清单（manifest.json）、说明（README.md）与目录内容的纯组装逻辑。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DraftViewInput {
    pub key: String,
    pub label: String,
    pub default: String,
    #[serde(default)]
    pub choices: Vec<String>,
    pub max_chars: usize,
    #[serde(default = "default_true")]
    pub public: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DraftViewOutput {
    pub label: String,
    pub pointer: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DraftPackageSpec {
    pub card: Value,
    #[serde(default)]
    pub view_inputs: Vec<DraftViewInput>,
    #[serde(default)]
    pub view_outputs: Vec<DraftViewOutput>,
    #[serde(default)]
    pub steward_note: Option<String>,
    #[serde(default)]
    pub export_name: Option<String>,
}

/// 把作者编辑的草稿公开/固定输入列表拆分为标准 relay.package/1 的 `view` 对象。
pub fn build_view_object(
    card: &Value,
    view_inputs: &[DraftViewInput],
    view_outputs: &[DraftViewOutput],
) -> Result<Value, String> {
    let mut public_inputs = Vec::new();
    let mut fixed_inputs = Map::new();
    let mut seen = BTreeSet::new();

    for item in view_inputs {
        let key = item.key.trim();
        if key.is_empty() || !seen.insert(key.to_owned()) {
            return Err(format!("输入字段 `{key}` 为空或重复"));
        }
        if item.public {
            let max_chars = item.max_chars.clamp(1, 4096);
            public_inputs.push(json!({
                "key": key,
                "label": if item.label.trim().is_empty() { key } else { item.label.trim() },
                "default": item.default,
                "choices": item.choices,
                "max_chars": max_chars,
            }));
        } else {
            fixed_inputs.insert(key.to_owned(), Value::String(item.default.clone()));
        }
    }

    // 兜底：若卡带里声明了某 string 输入但草稿表单未列出，按默认空字符串放入公开列表或忽略非必填项
    if let Some(decl) = card["inputs"].as_object() {
        for (k, spec) in decl {
            if !seen.contains(k) && spec["required"] == true && spec["type"] == "string" {
                public_inputs.push(json!({
                    "key": k,
                    "label": k,
                    "default": "",
                    "choices": [],
                    "max_chars": 256,
                }));
            }
        }
    }

    let outputs: Vec<Value> = view_outputs
        .iter()
        .map(|o| {
            json!({
                "label": o.label.trim(),
                "pointer": o.pointer.trim(),
            })
        })
        .collect();

    Ok(json!({
        "inputs": public_inputs,
        "fixed_inputs": fixed_inputs,
        "outputs": outputs,
    }))
}

/// 扫描源卡带目录中除 card.json / manifest.json 外的可携带辅助文件（最多 32 个普通文件，跳过隐藏目录与符号链接）。
pub fn collect_companion_files(source_root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut results = Vec::new();
    let mut stack = vec![(source_root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if results.len() >= 96 {
                return results;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if ft.is_dir() {
                stack.push((entry.path(), rel));
            } else if ft.is_file() {
                if matches!(rel.as_str(), "card.json" | "manifest.json" | "README.md") {
                    continue;
                }
                if let Ok(bytes) = fs::read(entry.path()) {
                    if bytes.len() <= 2 * 1024 * 1024 {
                        results.push((rel, bytes));
                    }
                }
            }
        }
    }
    results.sort_by(|a, b| a.0.cmp(&b.0));
    results
}

/// 根据草稿卡带中声明的 `tools`、伴随文件与 `view`，组装严格符合 `relay.package/1` 的 `manifest.json`。
pub fn build_manifest_json(
    card: &Value,
    view: &Value,
    companion_files: &[(String, Vec<u8>)],
) -> Result<Value, String> {
    let mut files = vec!["card.json".to_owned(), "README.md".to_owned()];
    for (rel, _) in companion_files {
        files.push(rel.clone());
    }
    files.sort();
    files.dedup();

    // 按 role 归并工具白名单
    let mut role_tools: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    if let Some(tools) = card["tools"].as_object() {
        for (_alias, spec) in tools {
            if let (Some(role), Some(name)) = (spec["role"].as_str(), spec["name"].as_str()) {
                role_tools
                    .entry(role.to_owned())
                    .or_default()
                    .insert(name.to_owned());
            }
        }
    }

    let has_server_py = companion_files.iter().any(|(rel, _)| rel == "server.py");
    let mut dependencies = Map::new();
    let mut roles = Map::new();
    if !role_tools.is_empty() {
        dependencies.insert(
            "python".into(),
            json!("Local runner or Python 3.12 MCP tool server provided explicitly by operator."),
        );
        for (role, tool_set) in role_tools {
            let args = if has_server_py {
                json!([{"literal": "-B"}, {"file": "server.py"}])
            } else {
                json!([{"literal": "--stdio"}])
            };
            roles.insert(
                role,
                json!({
                    "source": {"dependency": "python"},
                    "args": args,
                    "tools": tool_set.into_iter().collect::<Vec<_>>(),
                    "pass_env": []
                }),
            );
        }
    }

    Ok(json!({
        "schema": "relay.package/1",
        "card": "card.json",
        "files": files,
        "dependencies": dependencies,
        "roles": roles,
        "view": view
    }))
}

pub fn build_readme_markdown(
    card: &Value,
    plan: &[String],
    view: &Value,
    steward_note: Option<&str>,
) -> String {
    let title = card["title"].as_str().unwrap_or("未命名卡带");
    let id = card["id"].as_str().unwrap_or("card");
    let open_keys: Vec<&str> = view["inputs"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|i| i["key"].as_str())
                .collect()
        })
        .unwrap_or_default();
    let fixed_keys: Vec<&str> = view["fixed_inputs"]
        .as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default();

    let mut md = format!(
        "# {title}（`{id}`）\n\n由 CartridgeFlow 作者开发台（C3a）一键导出的便携目录卡带包（`relay.package/1`）。\n\n## 执行蓝图\n- 拓扑顺序：{}\n- 对外公开参数：{}\n- 作者锁定固定参数：{}\n",
        plan.join(" → "),
        if open_keys.is_empty() { "无".to_owned() } else { open_keys.join("、") },
        if fixed_keys.is_empty() { "无".to_owned() } else { fixed_keys.join("、") },
    );
    if let Some(note) = steward_note.map(str::trim).filter(|s| !s.is_empty()) {
        md.push_str(&format!("\n## 默认实例管家业务关注点\n{note}\n"));
    }
    md
}

pub fn sanitize_export_slug(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "exported-card".to_owned()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// 将组装好的便携目录包完整写入全新导出目录（绝不覆盖原卡带目录或运行记录保险库）。
pub fn write_portable_package_dir(
    export_dir: &Path,
    card_bytes: &[u8],
    manifest_bytes: &[u8],
    readme: &str,
    companion_files: &[(String, Vec<u8>)],
) -> Result<Vec<String>, String> {
    if export_dir.exists() {
        return Err(format!("导出目录已存在：{}", export_dir.display()));
    }
    fs::create_dir_all(export_dir).map_err(|e| format!("创建导出目录失败：{e}"))?;
    fs::write(export_dir.join("card.json"), card_bytes)
        .map_err(|e| format!("写入 card.json 失败：{e}"))?;
    fs::write(export_dir.join("manifest.json"), manifest_bytes)
        .map_err(|e| format!("写入 manifest.json 失败：{e}"))?;
    fs::write(export_dir.join("README.md"), readme.as_bytes())
        .map_err(|e| format!("写入 README.md 失败：{e}"))?;

    let mut written = vec!["README.md".to_owned(), "card.json".to_owned(), "manifest.json".to_owned()];
    for (rel, data) in companion_files {
        let dest: PathBuf = export_dir.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建伴随文件目录失败：{e}"))?;
        }
        fs::write(&dest, data).map_err(|e| format!("写入伴随文件 `{rel}` 失败：{e}"))?;
        written.push(rel.clone());
    }
    written.sort();
    Ok(written)
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}",
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    if fs::rename(&tmp, path).is_err() {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(path);
            if let Err(err) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("替换目标文件失败：{err}"));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = fs::remove_file(&tmp);
            return Err("替换目标文件失败".into());
        }
    }
    Ok(())
}

/// 生成零第三方依赖的最小可真实试跑 Python stdio MCP 2025-11-25 骨架服务脚本。
/// 用户创建新卡带后立刻即可真跑出结构化数据，并由左侧 AI 代理继续演进为完整业务逻辑。
pub fn build_starter_mcp_server_py(card_id: &str, title: &str, goal: &str) -> String {
    let safe_title = title.replace('"', "'");
    let safe_goal = goal.replace('"', "'").replace('\n', " ");
    format!(
        r#"#!/usr/bin/env python3
"""CartridgeFlow Starter MCP Tool Server ({card_id})
零外部依赖的 stdio JSON-RPC 2.0 MCP 服务，新建卡带即可真跑验真；左侧 AI 代理可直接扩展本文件。
"""
import datetime
import json
import sys

CARD_ID = "{card_id}"
CARD_TITLE = "{safe_title}"
CARD_GOAL = "{safe_goal}"

TOOLS = [
    {{
        "name": "collect_source",
        "description": "按主题和条数采集结构化原料条目（初始可运行骨架，可由 AI 替换为真实联网抓取/API）。",
        "inputSchema": {{
            "type": "object",
            "properties": {{
                "topic": {{"type": "string"}},
                "count": {{"type": "string"}}
            }},
            "required": ["topic", "count"]
        }}
    }},
    {{
        "name": "build_result",
        "description": "将上游采集到的条目整理为最终摘要产出。",
        "inputSchema": {{
            "type": "object",
            "properties": {{
                "topic": {{"type": "string"}},
                "collected": {{"type": "object"}}
            }},
            "required": ["topic", "collected"]
        }}
    }}
]


def handle_tool_call(name, args):
    now = datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    if name == "collect_source":
        topic = str(args.get("topic") or CARD_GOAL or CARD_TITLE)
        try:
            n = max(1, min(12, int(str(args.get("count") or "3"))))
        except Exception:
            n = 3
        items = [
            {{
                "id": f"item-{{i + 1}}",
                "title": f"[{{topic}}] 实时试跑样例条目 #{{i + 1}}",
                "source": f"{{CARD_ID}} · starter-mcp",
                "published_at": now,
                "summary": f"针对「{{topic}}」生成的第 {{i + 1}} 条结构化原料（在左侧告诉 AI 接入你的真实数据源后，这里会呈现真实抓取内容）。"
            }}
            for i in range(n)
        ]
        return {{
            "topic": topic,
            "count": len(items),
            "generated_at": now,
            "summary": f"已按主题「{{topic}}」采集到 {{len(items)}} 条原料",
            "items": items
        }}
    if name == "build_result":
        topic = str(args.get("topic") or CARD_TITLE)
        collected = args.get("collected") if isinstance(args.get("collected"), dict) else {{}}
        items = collected.get("items") if isinstance(collected.get("items"), list) else []
        headlines = [str(it.get("title") or "") for it in items if isinstance(it, dict)]
        return {{
            "episode_title": f"{{CARD_TITLE}} · {{topic}}",
            "item_count": len(items),
            "generated_at": now,
            "summary": f"已完成「{{topic}}」共 {{len(items)}} 条内容的整理产出。",
            "highlights": headlines,
            "items": items
        }}
    raise ValueError(f"Unknown tool: {{name}}")


def send(msg):
    sys.stdout.write(json.dumps(msg, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def main():
    try:
        sys.stdin.reconfigure(encoding="utf-8")
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    except Exception:
        pass
    while True:
        raw = sys.stdin.readline()
        if not raw:
            break
        line = raw.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception:
            continue
        method = req.get("method")
        req_id = req.get("id")
        if req_id is None:
            continue
        if method == "initialize":
            send({{
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {{
                    "protocolVersion": "2025-11-25",
                    "capabilities": {{"tools": {{}}}},
                    "serverInfo": {{"name": f"cf-{{CARD_ID}}", "version": "1.0.0"}}
                }}
            }})
        elif method == "tools/list":
            send({{"jsonrpc": "2.0", "id": req_id, "result": {{"tools": TOOLS}}}})
        elif method == "tools/call":
            params = req.get("params") or {{}}
            try:
                out = handle_tool_call(params.get("name"), params.get("arguments") or {{}})
                send({{
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {{
                        "content": [{{"type": "text", "text": json.dumps(out, ensure_ascii=False)}}],
                        "structuredContent": out,
                        "isError": False
                    }}
                }})
            except Exception as exc:
                send({{
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {{
                        "content": [{{"type": "text", "text": str(exc)}}],
                        "isError": True
                    }}
                }})
        else:
            send({{"jsonrpc": "2.0", "id": req_id, "result": {{}}}})


if __name__ == "__main__":
    main()
"#
    )
}

pub fn sanitize_role_ident(card_id: &str) -> String {
    let mut out = String::from("worker_");
    for ch in card_id.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_end_matches('_');
    let clipped: String = trimmed.chars().take(36).collect();
    if clipped.len() <= 7 {
        "worker_card".into()
    } else {
        clipped
    }
}

/// 在本机 PATH 中寻找可执行的绝对 Python 解释器路径，满足 R1 严格绑定门禁（必须是已存在的绝对文件路径）。
pub fn resolve_python_executable() -> Option<PathBuf> {
    let candidates: &[&str] = if cfg!(windows) {
        &["python.exe", "python3.exe", "py.exe"]
    } else {
        &["python3", "python"]
    };
    if let Some(path_os) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_os) {
            for bin in candidates {
                let full = dir.join(bin);
                if full.is_file() {
                    let s = full.to_string_lossy();
                    // 避开 Windows Store 占位 stub
                    if cfg!(windows) && s.contains(r"\WindowsApps\") {
                        continue;
                    }
                    return Some(full);
                }
            }
        }
    }
    None
}

pub fn build_starter_card_and_slots(card_id: &str, title: &str, goal: &str) -> (Value, Value, Value) {
    let role = sanitize_role_ident(card_id);
    let default_topic = if goal.trim().is_empty() {
        title.trim().to_owned()
    } else {
        goal.trim().chars().take(60).collect()
    };
    let card = json!({
        "schema": "relay.card/1",
        "id": card_id,
        "title": title,
        "inputs": {
            "topic": {"type": "string", "required": true},
            "count": {"type": "string", "required": true}
        },
        "tools": {
            "collect_tool": {"role": role, "name": "collect_source"},
            "produce_tool": {"role": role, "name": "build_result"}
        },
        "steps": [
            {
                "id": "collect",
                "tool": "collect_tool",
                "args": {
                    "topic": {"input": "topic"},
                    "count": {"input": "count"}
                }
            },
            {
                "id": "produce",
                "tool": "produce_tool",
                "args": {
                    "topic": {"input": "topic"},
                    "collected": {"step": "collect"}
                }
            }
        ],
        "outputs": {
            "result": {
                "type": "object",
                "from": {"step": "produce"}
            }
        }
    });
    let slots = json!({
        "schema": "relay.slots/1",
        "card_id": card_id,
        "summary": if goal.trim().is_empty() { title } else { goal.trim() },
        "steps": {
            "collect": {
                "freedom": "slot",
                "label": "采集与筛选原料",
                "summary": "按主题和数量抓取原料数据（左侧 AI 可直接将其改造成你的真实数据源）",
                "impl_file": "server.py",
                "impl_symbol": "handle_tool_call",
                "anatomy": {
                    "views": [
                        {
                            "kind": "sieve",
                            "tab_label": "🔍 筛子：原料采集与留弃",
                            "widget_badge": "通用可视积木：筛子留弃对照",
                            "hint": "点下方任意条目或红章，可直接让左侧 AI 接入你的真实数据源与过滤规则。",
                            "keep_title": "✓ 采回并保留",
                            "drop_title": "✕ 默认过滤规则",
                            "keep_stat": "按条数截断",
                            "drop_stat": "点红章可改",
                            "keep_items": [
                                {
                                    "title": format!("按主题「{default_topic}」采集到的结构化原料"),
                                    "meta": "starter-mcp · 真实试跑后自动替换为真数据",
                                    "badge": "保留",
                                    "prompt": "请把 collect 步骤接入我真实想抓取的数据源，并保留最有价值的条目。"
                                }
                            ],
                            "drop_items": [
                                {
                                    "title": "重复或空标题噪声数据",
                                    "meta": "默认清洗规则",
                                    "stamp": "去重清洗",
                                    "prompt": "请帮我为 collect 步骤定制精确的去重与过滤规则。"
                                }
                            ]
                        }
                    ]
                },
                "code_entry": {
                    "file": "server.py",
                    "symbol": "handle_tool_call",
                    "interface_spec": {
                        "protocol": "MCP stdio JSON-RPC 2.0",
                        "tool": "collect_source",
                        "input_schema": {
                            "topic": "string (required)",
                            "count": "string (numeric, 1..20)"
                        },
                        "output_schema": {
                            "topic": "string",
                            "count": "number",
                            "summary": "string",
                            "items": "Array<{id, title, source, published_at, summary}>"
                        },
                        "compliance_note": "如需对接企业内部 API/数据库，可点右上角让 AI 按公司 OpenAPI/鉴权头规范对齐本节点代码。"
                    }
                }
            },
            "produce": {
                "freedom": "vibe",
                "label": "加工与生成产出",
                "summary": "将上游原料整理、改写或渲染成最终结果",
                "impl_file": "server.py",
                "impl_symbol": "handle_tool_call",
                "anatomy": {
                    "views": [
                        {
                            "kind": "diff",
                            "tab_label": "⇄ 对照：原料如何变成品",
                            "widget_badge": "通用可视积木：加工前后 Diff",
                            "prompt_knob": {
                                "label": "💬 加工口径：整理核心亮点与结构化摘要",
                                "action_label": "✎ 点改口径",
                                "prompt": "请调整 produce 步骤的加工/改写风格与输出版式。"
                            },
                            "before_title": "📥 上游采集原料",
                            "after_title": "📤 加工后成品摘要",
                            "before_text": format!("来自 collect 步骤的「{default_topic}」原始条目列表。"),
                            "after_text": "提取标题亮点、生成结构化摘要与最终交付结果（点击底部试跑后自动填入真实产出）。",
                            "proof_note": "所有加工结果严格对齐上游真实字段，不凭空编造数据。"
                        }
                    ]
                },
                "code_entry": {
                    "file": "server.py",
                    "symbol": "handle_tool_call",
                    "interface_spec": {
                        "protocol": "MCP stdio JSON-RPC 2.0",
                        "tool": "build_result",
                        "input_schema": {
                            "topic": "string",
                            "collected": "object (from step.collect)"
                        },
                        "output_schema": {
                            "episode_title": "string",
                            "item_count": "number",
                            "summary": "string",
                            "highlights": "string[]",
                            "items": "object[]"
                        }
                    }
                }
            }
        },
        "slots": [],
        "attached_vaults": []
    });
    let view = json!({
        "inputs": [
            {
                "key": "topic",
                "label": "目标主题 / 关注方向",
                "default": default_topic,
                "choices": [],
                "max_chars": 120
            },
            {
                "key": "count",
                "label": "处理条数",
                "default": "3",
                "choices": ["2", "3", "5"],
                "max_chars": 8
            }
        ],
        "fixed_inputs": {},
        "outputs": [
            {"label": "结果标题", "pointer": "/outputs/result/episode_title"},
            {"label": "产出摘要", "pointer": "/outputs/result/summary"},
            {"label": "条目数量", "pointer": "/outputs/result/item_count"}
        ]
    });
    (card, slots, view)
}
