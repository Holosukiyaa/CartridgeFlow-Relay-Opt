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
            if results.len() >= 32 {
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
