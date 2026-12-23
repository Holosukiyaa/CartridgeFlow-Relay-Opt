//! C3e 代理驱动与会话宿主 · 内置驱动档案、本机探测与自定义驱动读写。

use super::types::{
    AgentDriverManifest, DRIVER_SCHEMA, DriverKind, DriverProbeStatus, McpInjectionMode,
    SystemPromptMode, atomic_write_json, session_store_root,
};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

/// 预置驱动档案：仅保留 1 套极简内置默认兜底（cf-builtin）+ 主流外部 CLI/SDK 适配器。
pub fn builtin_drivers() -> Vec<AgentDriverManifest> {
    vec![
        AgentDriverManifest {
            schema: DRIVER_SCHEMA.into(),
            id: "cf-builtin".into(),
            name: "CF 默认极简引擎".into(),
            vendor: "CartridgeFlow".into(),
            description: "唯一内置零门槛兜底引擎：无需安装任何外部 CLI，支持本机契约快指与自定义 OpenAI/Anthropic 中转接口；不满意可随时一键换用外部 Agent SDK/CLI。".into(),
            kind: DriverKind::Builtin,
            executable: String::new(),
            fallback_paths: Vec::new(),
            acp_args: Vec::new(),
            stream_args: Vec::new(),
            pty_args: Vec::new(),
            resume_flag: None,
            system_prompt_flag: None,
            mcp_injection: McpInjectionMode::Internal,
            system_prompt_mode: SystemPromptMode::Native,
            supports_resume: true,
            supports_fork: true,
            supports_image: false,
            supports_terminal: false,
            safe_tune_extra_args: Vec::new(),
            card_dev_extra_args: Vec::new(),
            usage_args: Vec::new(),
            login_args: Vec::new(),
            logout_args: Vec::new(),
            auth_status_args: Vec::new(),
            list_sessions_args: Vec::new(),
        },
        AgentDriverManifest {
            schema: DRIVER_SCHEMA.into(),
            id: "antigravity".into(),
            name: "Antigravity (agy)".into(),
            vendor: "Google Antigravity".into(),
            description: "第一标杆驱动：通过原生 ACP v1 协议直驱默认 Agent 视图（支持思考流、图片直传、session/resume 断点续接与 session/fork 分支分叉），同时支持 --settings 零污染启动原生 CLI 终端。".into(),
            kind: DriverKind::Acp,
            executable: "agy".into(),
            fallback_paths: vec![
                r"%LOCALAPPDATA%\agy\bin\agy.exe".into(),
                r"%USERPROFILE%\.local\bin\agy".into(),
            ],
            acp_args: vec!["acp".into(), "--stdio".into()],
            stream_args: vec![
                "-p".into(),
                "--input-format".into(),
                "stream-json".into(),
                "--output-format".into(),
                "stream-json".into(),
            ],
            pty_args: Vec::new(),
            resume_flag: Some("--resume".into()),
            system_prompt_flag: None,
            mcp_injection: McpInjectionMode::AcpNative,
            system_prompt_mode: SystemPromptMode::AcpMetaAppend,
            supports_resume: true,
            supports_fork: true,
            supports_image: true,
            supports_terminal: true,
            safe_tune_extra_args: vec!["--sandbox".into()],
            card_dev_extra_args: Vec::new(),
            usage_args: vec!["usage".into(), "--json".into()],
            login_args: vec!["acp".into(), "--login".into()],
            logout_args: Vec::new(), // 原生走 ACP `logout` RPC
            auth_status_args: Vec::new(),
            list_sessions_args: vec!["conversations".into(), "list".into()],
        },
        AgentDriverManifest {
            schema: DRIVER_SCHEMA.into(),
            id: "claude-code".into(),
            name: "Claude Code (claude)".into(),
            vendor: "Anthropic".into(),
            description: "通过 --output-format stream-json 驱动 Agent 视图，--mcp-config 零污染注入 author-mcp，支持 --resume 断点续接与外弹原生 CLI 终端。".into(),
            kind: DriverKind::StreamJson,
            executable: "claude".into(),
            fallback_paths: vec![
                r"%USERPROFILE%\.local\bin\claude.exe".into(),
                r"%USERPROFILE%\.local\bin\claude".into(),
            ],
            acp_args: Vec::new(),
            stream_args: vec![
                "-p".into(),
                "--verbose".into(),
                "--output-format".into(),
                "stream-json".into(),
            ],
            pty_args: Vec::new(),
            resume_flag: Some("--resume".into()),
            system_prompt_flag: Some("--append-system-prompt".into()),
            mcp_injection: McpInjectionMode::McpConfigFile,
            system_prompt_mode: SystemPromptMode::CliFlag,
            supports_resume: true,
            supports_fork: false,
            supports_image: false,
            supports_terminal: true,
            safe_tune_extra_args: vec!["--permission-mode".into(), "plan".into()],
            card_dev_extra_args: vec!["--permission-mode".into(), "acceptEdits".into()],
            usage_args: Vec::new(),
            login_args: vec!["auth".into(), "login".into()],
            logout_args: vec!["auth".into(), "logout".into()],
            auth_status_args: vec!["auth".into(), "status".into()],
            list_sessions_args: Vec::new(),
        },
        AgentDriverManifest {
            schema: DRIVER_SCHEMA.into(),
            id: "codex".into(),
            name: "OpenAI Codex (codex)".into(),
            vendor: "OpenAI".into(),
            description: "通过 codex exec --json 驱动 Agent 视图，使用 -c 内联参数零污染挂载 author-mcp，支持 resume 续接与原生 CLI 终端。".into(),
            kind: DriverKind::StreamJson,
            executable: "codex".into(),
            fallback_paths: vec![
                r"%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe".into(),
                r"%USERPROFILE%\.local\bin\codex".into(),
            ],
            acp_args: Vec::new(),
            stream_args: vec!["exec".into(), "--json".into()],
            pty_args: Vec::new(),
            resume_flag: Some("resume".into()),
            system_prompt_flag: None,
            mcp_injection: McpInjectionMode::CliOverride,
            system_prompt_mode: SystemPromptMode::BootstrapTurn,
            supports_resume: true,
            supports_fork: true,
            supports_image: false,
            supports_terminal: true,
            safe_tune_extra_args: vec!["-s".into(), "read-only".into()],
            card_dev_extra_args: vec!["-s".into(), "workspace-write".into()],
            usage_args: Vec::new(),
            login_args: vec!["login".into()],
            logout_args: vec!["logout".into()],
            auth_status_args: vec!["login".into(), "status".into()],
            list_sessions_args: Vec::new(),
        },
        AgentDriverManifest {
            schema: DRIVER_SCHEMA.into(),
            id: "gemini-cli".into(),
            name: "Gemini CLI (gemini)".into(),
            vendor: "Google".into(),
            description: "支持原生 CLI 终端启动与自定义扩展驱动，可按需配置 MCP 与会话续接。".into(),
            kind: DriverKind::PtyOnly,
            executable: "gemini".into(),
            fallback_paths: vec![
                r"%LOCALAPPDATA%\nodejs\gemini.cmd".into(),
                r"%APPDATA%\npm\gemini.cmd".into(),
            ],
            acp_args: Vec::new(),
            stream_args: Vec::new(),
            pty_args: Vec::new(),
            resume_flag: Some("--resume".into()),
            system_prompt_flag: None,
            mcp_injection: McpInjectionMode::SettingsFile,
            system_prompt_mode: SystemPromptMode::BootstrapTurn,
            supports_resume: true,
            supports_fork: false,
            supports_image: false,
            supports_terminal: true,
            safe_tune_extra_args: Vec::new(),
            card_dev_extra_args: Vec::new(),
            usage_args: Vec::new(),
            login_args: Vec::new(),
            logout_args: Vec::new(),
            auth_status_args: Vec::new(),
            list_sessions_args: Vec::new(),
        },
    ]
}

fn expand_env_tokens(raw: &str) -> String {
    let mut out = raw.to_owned();
    for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "HOME"] {
        if let Ok(val) = env::var(key) {
            out = out.replace(&format!("%{key}%"), &val);
            out = out.replace(&format!("${key}"), &val);
        }
    }
    out
}

pub fn resolve_executable_path(executable: &str, fallbacks: &[String]) -> Option<PathBuf> {
    let trimmed = executable.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = PathBuf::from(expand_env_tokens(trimmed));
    if direct.is_absolute() && direct.is_file() {
        return Some(direct);
    }

    let exts: Vec<String> = if cfg!(windows) {
        vec![".exe".into(), ".cmd".into(), ".bat".into(), String::new()]
    } else {
        vec![String::new()]
    };

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            for ext in &exts {
                let candidate = if ext.is_empty() || trimmed.to_ascii_lowercase().ends_with(ext) {
                    dir.join(trimmed)
                } else {
                    dir.join(format!("{trimmed}{ext}"))
                };
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    for fb in fallbacks {
        let p = PathBuf::from(expand_env_tokens(fb));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn load_custom_drivers(runs_root: &Path) -> Vec<AgentDriverManifest> {
    let dir = session_store_root(runs_root).join("drivers");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    for p in paths {
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(manifest) = serde_json::from_str::<AgentDriverManifest>(&raw) {
                if manifest.schema == DRIVER_SCHEMA && !manifest.id.trim().is_empty() {
                    out.push(manifest);
                }
            }
        }
    }
    out
}

pub fn save_custom_driver(
    runs_root: &Path,
    manifest: &AgentDriverManifest,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if manifest.schema != DRIVER_SCHEMA {
        return Err(format!("驱动 schema 必须为 {DRIVER_SCHEMA}"));
    }
    if !is_safe_id(&manifest.id) {
        return Err(format!("驱动 id `{}` 不合法（仅允许安全标识符）", manifest.id));
    }
    if manifest.id == "cf-builtin" {
        return Err("内置默认引擎 `cf-builtin` 不可被覆盖".into());
    }
    if manifest.name.trim().is_empty() || manifest.name.chars().count() > 80 {
        return Err("驱动名称不能为空且不得超过 80 字符".into());
    }
    if manifest.kind != DriverKind::Builtin && manifest.executable.trim().is_empty() {
        return Err("外部驱动必须提供可执行程序名称或绝对路径（executable）".into());
    }
    let path = session_store_root(runs_root)
        .join("drivers")
        .join(format!("{}.json", manifest.id));
    atomic_write_json(&path, manifest)?;
    Ok(path)
}

pub fn delete_custom_driver(
    runs_root: &Path,
    driver_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<bool, String> {
    if !is_safe_id(driver_id) {
        return Err("驱动 id 不合法".into());
    }
    let path = session_store_root(runs_root)
        .join("drivers")
        .join(format!("{driver_id}.json"));
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("删除自定义驱动失败：{e}"))?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn list_probed_drivers(runs_root: &Path) -> Vec<DriverProbeStatus> {
    let mut by_id: BTreeMap<String, (AgentDriverManifest, bool)> = BTreeMap::new();
    for d in builtin_drivers() {
        by_id.insert(d.id.clone(), (d, false));
    }
    for d in load_custom_drivers(runs_root) {
        by_id.insert(d.id.clone(), (d, true));
    }

    // 排序：antigravity 优先，其次 cf-builtin，其余按 ID
    let mut ordered: Vec<(AgentDriverManifest, bool)> = by_id.into_values().collect();
    ordered.sort_by_key(|(m, is_custom)| match m.id.as_str() {
        "antigravity" => (0, m.id.clone()),
        "cf-builtin" => (1, m.id.clone()),
        "claude-code" => (2, m.id.clone()),
        "codex" => (3, m.id.clone()),
        "gemini-cli" => (4, m.id.clone()),
        _ => (if *is_custom { 5 } else { 6 }, m.id.clone()),
    });

    ordered
        .into_iter()
        .map(|(manifest, is_custom)| {
            if manifest.kind == DriverKind::Builtin {
                return DriverProbeStatus {
                    supports_agent_ui: true,
                    available: true,
                    resolved_path: Some("builtin://cf-relay".into()),
                    is_custom,
                    status_hint: "内置兜底就绪（零外部 CLI 依赖）".into(),
                    manifest,
                };
            }
            let resolved = resolve_executable_path(&manifest.executable, &manifest.fallback_paths);
            let available = resolved.is_some();
            let supports_agent_ui = matches!(
                manifest.kind,
                DriverKind::Acp | DriverKind::StreamJson | DriverKind::SdkSidecar | DriverKind::Builtin
            );
            let status_hint = if let Some(ref p) = resolved {
                format!(
                    "已检测到本机程序（{}）",
                    p.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| manifest.executable.clone())
                )
            } else {
                format!("未在 PATH 中找到 `{}`，安装后点击刷新即可使用", manifest.executable)
            };
            DriverProbeStatus {
                manifest,
                available,
                resolved_path: resolved.map(|p| p.to_string_lossy().into_owned()),
                is_custom,
                supports_agent_ui,
                status_hint,
            }
        })
        .collect()
}

pub fn find_driver(runs_root: &Path, driver_id: &str) -> Option<DriverProbeStatus> {
    list_probed_drivers(runs_root)
        .into_iter()
        .find(|d| d.manifest.id == driver_id)
}
