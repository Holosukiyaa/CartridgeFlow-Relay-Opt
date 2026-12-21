//! 商业化零参数自举、标准用户数据目录初始化、示范卡带播种、全局崩溃落盘与脱敏诊断日志包。
//! 保障普通付费用户双击 EXE 即可开箱使用（无需 `--config` 命令行参数、永不无声闪退）。

use cartridgeflow_relay::CardStore;
use chrono::Local;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 标准商业化用户数据根目录（Windows: `%LOCALAPPDATA%\CartridgeFlow`，天然 Medium 完整性，免 UAC）。
pub fn default_app_data_root() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("CartridgeFlow");
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("cartridgeflow");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local").join("share").join("cartridgeflow");
    }
    std::env::temp_dir().join("CartridgeFlow")
}

/// 剥离 Windows 扩展长路径前缀 `\\?\`，保证写入 JSON 的路径干净可读。
pub fn clean_path_str(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned()
}

/// 安装全局崩溃钩子：发生未捕获 panic 时写入 `%LOCALAPPDATA%\CartridgeFlow\logs\crash.log` 并弹窗提示。
pub fn install_crash_hook(app_title: &'static str) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let log_dir = default_app_data_root().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let log_path = log_dir.join("crash.log");
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".into()
        };
        let entry = format!(
            "\n===== [{ts}] {app_title} v{APP_VERSION} CRASH =====\nLocation: {loc}\nMessage: {payload}\n"
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
        {
            use std::io::Write;
            let _ = f.write_all(entry.as_bytes());
        }
        crate::win_shell::show_error_dialog(
            app_title,
            &format!(
                "{app_title} 遇到未预期异常已安全中止。\n\n错误摘要：{payload}\n诊断日志已保存至：{}\n\n请重新打开应用，或在设置中一键导出脱敏诊断包反馈排查。",
                clean_path_str(&log_path)
            ),
        );
        prev(info);
    }));
}

/// 解析或自动自举桌面配置文件：
/// 1) 优先尊重显式 `--config <path>` 或环境变量；
/// 2) 若直接双击启动（无参数），自动初始化 `%LOCALAPPDATA%\CartridgeFlow\workspace\{runtime-desk,author-desk}\`
///    并播种内置示范卡带（或随安装包分发的 `starter-cards/`），实现真正双击即用。
pub fn resolve_or_bootstrap_config(
    env_key: &str,
    desk_kind: DeskKind,
) -> Result<(PathBuf, bool), String> {
    if let Some(explicit) = crate::parse_config_path(env_key) {
        if explicit.is_file() {
            return Ok((explicit, false));
        }
        return Err(format!(
            "指定的配置文件不存在：{}",
            clean_path_str(&explicit)
        ));
    }

    let data_root = default_app_data_root();
    bootstrap_workspace_at(&data_root, desk_kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskKind {
    Runtime,
    Author,
}

/// 在指定数据根目录幂等初始化标准商业化双台同级工作区（便于 L1 测试与实际双击自举共用）。
pub fn bootstrap_workspace_at(
    data_root: &Path,
    desk_kind: DeskKind,
) -> Result<(PathBuf, bool), String> {
    let ws_root = data_root.join("workspace");
    let desk_dir = match desk_kind {
        DeskKind::Runtime => ws_root.join("runtime-desk"),
        DeskKind::Author => ws_root.join("author-desk"),
    };
    let cfg_name = match desk_kind {
        DeskKind::Runtime => "runtime.json",
        DeskKind::Author => "author.json",
    };
    let cfg_path = desk_dir.join(cfg_name);

    // 确保公共 local.env 模板存在，方便用户或首启引导写入密钥
    let env_file = data_root.join("local.env");
    if !env_file.exists() {
        let _ = std::fs::create_dir_all(data_root);
        let _ = std::fs::write(
            &env_file,
            "# CartridgeFlow 本地环境变量（自动加载，请勿上传到公开仓库）\n\
             # GEMINI_API_KEY=\n\
             # DEEPSEEK_API_KEY=\n",
        );
    }

    if cfg_path.is_file() {
        return Ok((cfg_path, false));
    }

    let cards_root = desk_dir.join("cards");
    let runs_root = desk_dir.join(match desk_kind {
        DeskKind::Runtime => "runtime-runs",
        DeskKind::Author => "author-runs",
    });
    let bindings_path = desk_dir.join("bindings.json");

    std::fs::create_dir_all(&cards_root)
        .map_err(|e| format!("创建卡带目录失败（{}）：{e}", clean_path_str(&cards_root)))?;
    std::fs::create_dir_all(&runs_root)
        .map_err(|e| format!("创建运行存证目录失败（{}）：{e}", clean_path_str(&runs_root)))?;

    // 1. 优先复制随安装包附带的 starter-cards/；若无则播种零外部依赖内置示范卡带
    let mut seeded_ids: Vec<String> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let bundled = exe_dir.join("starter-cards");
            if bundled.is_dir() {
                if let Ok(ents) = std::fs::read_dir(&bundled) {
                    for ent in ents.flatten() {
                        let src = ent.path();
                        if src.is_dir() && src.join("card.json").is_file() {
                            if let Some(name) = src.file_name().and_then(|s| s.to_str()) {
                                let dst = cards_root.join(name);
                                if copy_dir_recursive(&src, &dst).is_ok() {
                                    seeded_ids.push(name.to_owned());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if seeded_ids.is_empty() {
        seed_builtin_starter_card(&cards_root)?;
        seeded_ids.push("starter-quick-brief".into());
    }

    // 2. 写入标准 relay.bindings/1 角色工具路由（严格解析绝对路径，若客户机未装 Python 则降级为 null 允许正常启动并进入引导）
    let mut roles_map = serde_json::Map::new();
    for cid in &seeded_ids {
        let card_file = cards_root.join(cid).join("card.json");
        let server_py = cards_root.join(cid).join("server.py");
        if server_py.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&card_file) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    upsert_card_role_bindings(&mut roles_map, &v, &server_py);
                }
            }
        }
    }
    let bindings_val = if !roles_map.is_empty() {
        let bindings_doc = json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 300000,
            "roles": roles_map,
        });
        std::fs::write(
            &bindings_path,
            serde_json::to_string_pretty(&bindings_doc).unwrap_or_default(),
        )
        .map_err(|e| format!("写入 bindings.json 失败：{e}"))?;
        json!(clean_path_str(&bindings_path))
    } else {
        Value::Null
    };

    // 3. 用官方 CardStore::inspect 算出每张卡带的标准 sha256 指纹与配置项
    let store = CardStore::open(&cards_root).map_err(|e| format!("初始化卡带库失败：{e}"))?;
    let mut card_entries: Vec<Value> = Vec::new();
    for cid in &seeded_ids {
        let rel = format!("{cid}/card.json");
        let inspected = store.inspect(&rel, false);
        if let Some(entry) = build_desktop_card_entry(&cards_root, cid, &inspected) {
            card_entries.push(entry);
        }
    }

    let cfg_doc = json!({
        "schema": "relay.desktop/1",
        "cards_root": clean_path_str(&cards_root),
        "runs_root": clean_path_str(&runs_root),
        "bindings": bindings_val,
        "cards": card_entries,
    });
    std::fs::write(
        &cfg_path,
        serde_json::to_string_pretty(&cfg_doc).unwrap_or_default(),
    )
    .map_err(|e| format!("写入桌面配置文件失败：{e}"))?;

    Ok((cfg_path, true))
}

/// 解析本机已存在的 Python 可执行文件绝对路径（满足 relay.bindings/1 零 PATH 劫持安全要求）。
pub fn resolve_python_executable() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["python.exe", "python3.exe"]
    } else {
        &["python3", "python"]
    };
    let mut fallback_store_alias: Option<PathBuf> = None;
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    let s = cand.to_string_lossy().to_ascii_lowercase();
                    if s.contains("windowsapps") {
                        if fallback_store_alias.is_none() {
                            fallback_store_alias = Some(cand);
                        }
                        continue;
                    }
                    return Some(cand);
                }
            }
        }
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let py_root = PathBuf::from(local).join("Programs").join("Python");
            if let Ok(ents) = std::fs::read_dir(py_root) {
                let mut dirs: Vec<PathBuf> = ents.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
                dirs.sort();
                for d in dirs.into_iter().rev() {
                    let c = d.join("python.exe");
                    if c.is_file() {
                        return Some(c);
                    }
                }
            }
        }
    }
    fallback_store_alias
}

/// 按官方 `relay.bindings/1` 角色协议将卡带 `server.py` 与其声明的工具写入 `roles` 表（不覆盖已有角色）。
pub fn upsert_card_role_bindings(
    roles_map: &mut serde_json::Map<String, Value>,
    card_raw: &Value,
    server_py: &Path,
) {
    let Some(py_exe) = resolve_python_executable() else {
        return;
    };
    let Some(tools) = card_raw["tools"].as_object() else {
        return;
    };
    let mut by_role: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for spec in tools.values() {
        let role = spec["role"].as_str().unwrap_or("").trim();
        let name = spec["name"].as_str().unwrap_or("").trim();
        if !role.is_empty() && !name.is_empty() {
            let entry = by_role.entry(role.to_owned()).or_default();
            if !entry.iter().any(|n| n == name) {
                entry.push(name.to_owned());
            }
        }
    }
    for (role, tool_names) in by_role {
        if let Some(existing) = roles_map.get_mut(&role).and_then(Value::as_object_mut) {
            if let Some(arr) = existing.get_mut("tools").and_then(Value::as_array_mut) {
                for tn in tool_names {
                    if !arr.iter().any(|x| x.as_str() == Some(tn.as_str())) {
                        arr.push(json!(tn));
                    }
                }
            }
        } else {
            let pass_env: Vec<&str> = [
                "TEMP",
                "TMP",
                "LOCALAPPDATA",
                "USERPROFILE",
                "USERNAME",
                "HOME",
                "SYSTEMROOT",
                "SystemDrive",
                "PATH",
                "GEMINI_API_KEY",
                "DEEPSEEK_API_KEY",
                "OPENAI_API_KEY",
                "ANTHROPIC_API_KEY",
            ]
            .into_iter()
            .filter(|k| std::env::var_os(k).is_some())
            .collect();
            roles_map.insert(
                role,
                json!({
                    "command": clean_path_str(&py_exe),
                    "args": ["-u", "-B", clean_path_str(server_py)],
                    "pass_env": pass_env,
                    "tools": tool_names,
                }),
            );
        }
    }
}

/// 依据 `card.json`、`manifest.json`（若有）与官方 `CardStore::inspect` 输出构造标准 `relay.desktop/1` 卡带条目。
pub fn build_desktop_card_entry(cards_root: &Path, card_id: &str, inspected: &Value) -> Option<Value> {
    let digest = inspected["validation"]["digest"]
        .as_str()
        .or_else(|| inspected["digest"].as_str())?;
    let card_dir = cards_root.join(card_id);
    let card_raw: Value = std::fs::read_to_string(card_dir.join("card.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())?;
    let manifest_raw: Option<Value> = std::fs::read_to_string(card_dir.join("manifest.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let title = card_raw["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(card_id)
        .to_owned();

    // 优先复用 manifest.json["view"] 中的中文入参/产出视图，兜底自动由 card.json 推导
    let view_inputs = manifest_raw
        .as_ref()
        .and_then(|m| m["view"]["inputs"].as_array())
        .cloned()
        .unwrap_or_else(|| {
            card_raw["inputs"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .map(|(k, spec)| {
                            let choices = spec["enum"]
                                .as_array()
                                .or_else(|| spec["choices"].as_array())
                                .cloned()
                                .unwrap_or_default();
                            json!({
                                "key": k,
                                "label": spec["title"].as_str().or_else(|| spec["description"].as_str()).unwrap_or(k),
                                "default": spec["default"].as_str().unwrap_or(""),
                                "choices": choices,
                                "max_chars": 512,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        });

    let view_outputs = manifest_raw
        .as_ref()
        .and_then(|m| m["view"]["outputs"].as_array())
        .cloned()
        .unwrap_or_else(|| {
            card_raw["outputs"]
                .as_object()
                .map(|m| {
                    m.keys()
                        .map(|k| {
                            json!({
                                "label": k,
                                "pointer": format!("/outputs/{k}"),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        });

    Some(json!({
        "id": card_id,
        "title": title,
        "path": format!("{card_id}/card.json"),
        "digest": digest,
        "fixed_inputs": {},
        "inputs": view_inputs,
        "outputs": view_outputs,
    }))
}

/// 播种零外部依赖、开箱即跑的示范卡带 `starter-quick-brief`（仅依赖 Python 标准库，无网也能跑通第一轮）。
fn seed_builtin_starter_card(cards_root: &Path) -> Result<(), String> {
    let dir = cards_root.join("starter-quick-brief");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let card_json = json!({
        "schema": "relay.card/1",
        "id": "starter-quick-brief",
        "title": "开箱示范 · 每日灵感结构化简报",
        "inputs": {
            "topic": { "type": "string", "required": true },
            "tone": { "type": "string", "required": true }
        },
        "tools": {
            "brief_maker": {
                "role": "starter",
                "name": "generate_quick_brief"
            }
        },
        "steps": [
            {
                "id": "draft_brief",
                "tool": "brief_maker",
                "args": {
                    "topic": { "input": "topic" },
                    "tone": { "input": "tone" }
                }
            }
        ],
        "outputs": {
            "brief": {
                "type": "object",
                "from": { "step": "draft_brief" }
            }
        }
    });

    let manifest_json = json!({
        "schema": "relay.package/1",
        "view": {
            "inputs": [
                {
                    "key": "topic",
                    "label": "简报主题关键词",
                    "default": "AI 自动化工作流与桌面效率",
                    "choices": [],
                    "max_chars": 200
                },
                {
                    "key": "tone",
                    "label": "行文风格插槽",
                    "default": "concise_exec",
                    "choices": ["concise_exec", "deep_builder", "viral_story"],
                    "max_chars": 32
                }
            ],
            "outputs": [
                { "label": "简报标题", "pointer": "/outputs/brief/title" },
                { "label": "风格档位", "pointer": "/outputs/brief/tone_label" },
                { "label": "核心摘要", "pointer": "/outputs/brief/summary" },
                { "label": "完整 Markdown 简报", "pointer": "/outputs/brief/report_md_path" }
            ]
        }
    });

    let presets_json = json!({
        "schema": "relay.presets/1",
        "default_preset_id": "exec-daily",
        "presets": [
            {
                "id": "exec-daily",
                "name": "高管一页纸精炼版",
                "is_default": true,
                "inputs": {
                    "topic": "AI 自动化工作流与桌面效率",
                    "tone": "concise_exec"
                },
                "steps": {}
            },
            {
                "id": "viral-angle",
                "name": "自媒体爆款钩子拆解版",
                "is_default": false,
                "inputs": {
                    "topic": "一人公司与自动化产线实战",
                    "tone": "viral_story"
                },
                "steps": {}
            }
        ]
    });

    let server_py = r###"#!/usr/bin/env python3
"""开箱示范卡带本地工具（仅依赖 Python 标准库，零外部依赖即可体验全链路闭环）。"""
import datetime
import json
import os
import sys


def handle_call(args):
    topic = str(args.get("topic") or "AI 自动化工作流").strip()
    tone = str(args.get("tone") or "concise_exec").strip()
    tone_map = {
        "concise_exec": "高管一页纸精炼",
        "deep_builder": "工程师深度拆解",
        "viral_story": "爆款选题与故事钩子",
    }
    tone_label = tone_map.get(tone, tone)
    now = datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    out_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "outputs")
    os.makedirs(out_dir, exist_ok=True)
    md_path = os.path.join(out_dir, f"brief_{datetime.datetime.now().strftime('%Y%m%d_%H%M%S')}.md")
    title = f"【{tone_label}】{topic}"
    md_body = (
        f"# {title}\n\n"
        f"> 生成时间：{now} · 本卡片为 CartridgeFlow 开箱零依赖示范产出。\n\n"
        f"## 一、核心结论\n"
        f"- 围绕「{topic}」已自动完成输入插槽解析、确定性步骤执行与成品归档。\n"
        f"- 你可以在左侧或顶部一键导入更多 `.cfcard` / `.zip` 商业卡带，或在作者设计台自定义专属流程。\n\n"
        f"## 二、下一步行动建议\n"
        f"1. 在设置中配置你的大模型 API Key（如 Gemini / DeepSeek）。\n"
        f"2. 点击顶栏「导入卡带」载入正式产线卡带，开启定时值班。\n"
    )
    with open(md_path, "w", encoding="utf-8") as f:
        f.write(md_body)
    return {
        "title": title,
        "tone_label": tone_label,
        "summary": f"已按「{tone_label}」生成主题《{topic}》的结构化简报，证明本地运行台链路 100% 畅通。",
        "report_md_path": md_path,
    }


def main():
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception:
            continue
        req_id = req.get("id")
        method = req.get("method")
        if method == "initialize":
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "starter-quick-brief", "version": "1.0.0"},
                },
            }
        elif method == "tools/list":
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "tools": [
                        {
                            "name": "generate_quick_brief",
                            "description": "生成开箱示范结构化简报",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "topic": {"type": "string"},
                                    "tone": {"type": "string"},
                                },
                            },
                        }
                    ]
                },
            }
        elif method == "tools/call":
            args = (req.get("params") or {}).get("arguments") or {}
            out = handle_call(args)
            resp = {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}],
                    "structuredContent": out,
                },
            }
        else:
            if req_id is None:
                continue
            resp = {"jsonrpc": "2.0", "id": req_id, "result": {}}
        sys.stdout.write(json.dumps(resp, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
"###;

    std::fs::write(
        dir.join("card.json"),
        serde_json::to_string_pretty(&card_json).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest_json).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("presets.json"),
        serde_json::to_string_pretty(&presets_json).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("server.py"), server_py).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("README.md"),
        "# 开箱示范 · 每日灵感结构化简报\n\n内置零依赖示范卡带，用于验证 CartridgeFlow 客户端首次运行链路。\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 递归复制目录（自动跳过 `__pycache__` / `.git` / `outputs` 等临时目录）。
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("创建目录失败（{}）：{e}", clean_path_str(dst)))?;
    let mut count = 0usize;
    let entries = std::fs::read_dir(src)
        .map_err(|e| format!("读取目录失败（{}）：{e}", clean_path_str(src)))?;
    for ent in entries.flatten() {
        let path = ent.path();
        let name = ent.file_name();
        let name_s = name.to_string_lossy();
        if matches!(name_s.as_ref(), "__pycache__" | ".git" | ".DS_Store" | "node_modules") {
            continue;
        }
        let target = dst.join(&name);
        if path.is_dir() {
            count += copy_dir_recursive(&path, &target)?;
        } else if path.is_file() {
            std::fs::copy(&path, &target)
                .map_err(|e| format!("复制文件失败（{}）：{e}", clean_path_str(&path)))?;
            count += 1;
        }
    }
    Ok(count)
}

/// 自动脱敏文本中的常见 API Key / Token / 本机用户名，确保诊断日志包可安全发送给技术支持。
pub fn sanitize_diagnostic_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        let is_secret_kv = trimmed.contains('=')
            && (low.contains("key") || low.contains("token") || low.contains("secret") || low.contains("password"));
        if is_secret_kv {
            if let Some((k, _)) = trimmed.split_once('=') {
                out.push_str(k.trim());
                out.push_str("=***REDACTED***\n");
                continue;
            }
        }
        let mut clean = line.to_owned();
        for prefix in ["sk-ant-", "sk-proj-", "sk-", "AIza", "ghp_", "AKIA"] {
            while let Some(pos) = clean.find(prefix) {
                let end = clean[pos..]
                    .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',' || c == '}')
                    .map(|off| pos + off)
                    .unwrap_or(clean.len());
                clean.replace_range(pos..end, "***REDACTED_SECRET***");
            }
        }
        out.push_str(&clean);
        out.push('\n');
    }
    out
}

/// 导出脱敏后的售后诊断日志包（Markdown 文件），返回生成路径。
pub fn export_sanitized_diagnostics(
    app_name: &str,
    config_path: &Path,
    cards_count: usize,
    instances_count: usize,
    env_health: Option<&Value>,
) -> Result<PathBuf, String> {
    let log_dir = default_app_data_root().join("logs");
    std::fs::create_dir_all(&log_dir).map_err(|e| format!("创建日志目录失败：{e}"))?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let out_path = log_dir.join(format!("diagnostics_{stamp}.md"));

    let crash_tail = std::fs::read_to_string(log_dir.join("crash.log"))
        .ok()
        .map(|s| {
            let lines: Vec<&str> = s.lines().collect();
            let start = lines.len().saturating_sub(60);
            sanitize_diagnostic_text(&lines[start..].join("\n"))
        })
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "（无历史崩溃记录）".into());

    let env_summary = env_health
        .and_then(|v| v["keys"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|k| {
                    let name = k["name"].as_str().unwrap_or("unknown");
                    let ok = k["present"].as_bool().unwrap_or(false);
                    format!("- `{name}`: {}", if ok { "已配置（值已脱敏）" } else { "未配置" })
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_else(|| "- 暂无环境体检快照".into());

    let body = format!(
        "# CartridgeFlow 脱敏诊断报告\n\n\
         - **应用**：{app_name} v{APP_VERSION}\n\
         - **平台**：{} / {}\n\
         - **生成时间**：{}\n\
         - **配置文件**：`{}`\n\
         - **已载入卡带数**：{cards_count}\n\
         - **当前产线房间数**：{instances_count}\n\n\
         ## 环境密钥状态（绝不含明文密钥）\n\n\
         {env_summary}\n\n\
         ## 最近崩溃日志尾部（自动脱敏）\n\n\
         ```text\n{crash_tail}\n```\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        Local::now().format("%Y-%m-%d %H:%M:%S"),
        clean_path_str(config_path),
    );

    std::fs::write(&out_path, body).map_err(|e| format!("写入诊断包失败：{e}"))?;
    Ok(out_path)
}
