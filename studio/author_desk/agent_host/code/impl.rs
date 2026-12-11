//! C3e 代理驱动与会话宿主 · 核心实现（纯内部实现，严禁引用其他房间）。
//! 职责：
//! 1. 定义开放驱动契约 `relay.agent-driver/1` 与内置预设（cf-builtin / antigravity / claude-code / codex / gemini）及自定义驱动读写；
//! 2. 管理与 R3a 物理隔离的 `<runs_root>-sessions/` 会话账本（按卡带持久化、断线恢复、分支分叉、跨引擎交接单）；
//! 3. 生成一跳 JSON 认知索引、CF 适配特调护栏与零污染会话级配置文件（绝不改写用户全局 CLI 配置）；
//! 4. 零新增 Rust 依赖实现 ACP v1 双向 JSON-RPC 客户端、NDJSON 流式驱动、极简内置兜底驱动与外弹特调 CLI 启动器。

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::{broadcast, oneshot},
    task::JoinHandle,
};

pub const DRIVER_SCHEMA: &str = "relay.agent-driver/1";
pub const SESSION_SCHEMA: &str = "relay.agent-session/1";
pub const MAX_IMAGE_ATTACH_BYTES: usize = 6 * 1024 * 1024;
const MAX_STORED_MESSAGES: usize = 200;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
static MSG_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn session_store_root(runs_root: &Path) -> PathBuf {
    let name = runs_root
        .file_name()
        .map(|n| format!("{}-sessions", n.to_string_lossy()))
        .unwrap_or_else(|| "relay-sessions".to_owned());
    runs_root.parent().unwrap_or(runs_root).join(name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverKind {
    Builtin,
    Acp,
    StreamJson,
    PtyOnly,
    SdkSidecar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpInjectionMode {
    Internal,
    AcpNative,
    SettingsFile,
    McpConfigFile,
    CliOverride,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPromptMode {
    Native,
    AcpMetaAppend,
    CliFlag,
    BootstrapTurn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionProfile {
    #[default]
    CardDev,
    SafeTune,
}

impl PermissionProfile {
    pub fn from_str_opt(raw: Option<&str>) -> Self {
        match raw.unwrap_or("card_dev") {
            "safe_tune" => Self::SafeTune,
            _ => Self::CardDev,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CardDev => "card_dev",
            Self::SafeTune => "safe_tune",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::CardDev => "卡带开发档",
            Self::SafeTune => "安全微调档",
        }
    }
}

/// 开放可插拔的 CF Agent Driver 描述符（`relay.agent-driver/1`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDriverManifest {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub kind: DriverKind,
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub fallback_paths: Vec<String>,
    #[serde(default)]
    pub acp_args: Vec<String>,
    #[serde(default)]
    pub stream_args: Vec<String>,
    #[serde(default)]
    pub pty_args: Vec<String>,
    #[serde(default)]
    pub resume_flag: Option<String>,
    #[serde(default)]
    pub system_prompt_flag: Option<String>,
    #[serde(default = "default_mcp_mode")]
    pub mcp_injection: McpInjectionMode,
    #[serde(default = "default_prompt_mode")]
    pub system_prompt_mode: SystemPromptMode,
    #[serde(default)]
    pub supports_resume: bool,
    #[serde(default)]
    pub supports_fork: bool,
    #[serde(default)]
    pub supports_image: bool,
    #[serde(default)]
    pub supports_terminal: bool,
    #[serde(default)]
    pub safe_tune_extra_args: Vec<String>,
    #[serde(default)]
    pub card_dev_extra_args: Vec<String>,
    #[serde(default)]
    pub usage_args: Vec<String>,
    #[serde(default)]
    pub login_args: Vec<String>,
    #[serde(default)]
    pub logout_args: Vec<String>,
    #[serde(default)]
    pub auth_status_args: Vec<String>,
    #[serde(default)]
    pub list_sessions_args: Vec<String>,
}

fn default_mcp_mode() -> McpInjectionMode {
    McpInjectionMode::None
}

fn default_prompt_mode() -> SystemPromptMode {
    SystemPromptMode::BootstrapTurn
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverProbeStatus {
    pub manifest: AgentDriverManifest,
    pub available: bool,
    pub resolved_path: Option<String>,
    pub is_custom: bool,
    pub supports_agent_ui: bool,
    pub status_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PromptAttachment {
    pub path: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BuiltinLlmOverride {
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub temperature: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessageEntry {
    pub id: String,
    pub epoch: u64,
    pub role: String, // "user" | "assistant" | "tool" | "system" | "permission"
    pub sender: String,
    pub driver_id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_input: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_output: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<PromptAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback_ref: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rich_card: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSessionRecord {
    pub schema: String,
    pub session_id: String,
    pub card_id: String,
    pub branch_id: String,
    pub driver_id: String,
    pub permission_profile: PermissionProfile,
    pub view_mode: String, // "agent" | "cli"
    #[serde(default)]
    pub native_session_id: Option<String>,
    pub status: String, // "idle" | "starting" | "ready" | "running" | "disconnected" | "stopped" | "error"
    pub title: String,
    #[serde(default)]
    pub last_step_id: Option<String>,
    #[serde(default)]
    pub last_trial_id: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub handoff_from_session: Option<String>,
    pub created_at_epoch: u64,
    pub updated_at_epoch: u64,
    pub message_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionsIndexFile {
    pub schema: String,
    #[serde(default)]
    pub active_by_card: BTreeMap<String, String>,
    #[serde(default)]
    pub sessions: Vec<AgentSessionRecord>,
}

impl Default for SessionsIndexFile {
    fn default() -> Self {
        Self {
            schema: "relay.agent-sessions-index/1".to_owned(),
            active_by_card: BTreeMap::new(),
            sessions: Vec::new(),
        }
    }
}

/// 推往设计台前端（`relay:agent_event`）的统一实时事件协议。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentUiEvent {
    SessionStateChanged {
        session_id: String,
        card_id: String,
        driver_id: String,
        status: String,
        native_session_id: Option<String>,
        error: Option<String>,
    },
    MessageDelta {
        session_id: String,
        message_id: String,
        channel: String, // "text" | "thinking"
        delta: String,
    },
    ToolCallUpdate {
        session_id: String,
        tool_call_id: String,
        tool_name: String,
        title: String,
        status: String,
        input: Option<Value>,
        output: Option<Value>,
        step_id: Option<String>,
        trial_id: Option<String>,
    },
    PermissionRequested {
        session_id: String,
        request_id: String,
        tool_name: String,
        title: String,
        description: String,
        options: Vec<Value>,
    },
    TurnCompleted {
        session_id: String,
        stop_reason: String,
        message: AgentMessageEntry,
    },
    SessionDisconnected {
        session_id: String,
        card_id: String,
        driver_id: String,
        native_session_id: Option<String>,
        reason: String,
        can_resume: bool,
    },
    BridgeUpdated {
        revision: u64,
        card_id: String,
        highlighted_step_id: Option<String>,
        latest_trial_id: Option<String>,
        latest_trial_step_id: Option<String>,
    },
    SessionMetaUpdated {
        session_id: String,
        meta: Value,
    },
}

/// 注入当前卡带上下文的快照包（由 ports/entry.rs 从 C3c / C3d 拼装后传入）。
#[derive(Debug, Clone)]
pub struct CfCardContext {
    pub card_id: String,
    pub card_title: String,
    pub cards_root: PathBuf,
    pub author_config_path: PathBuf,
    pub cli_exe_path: String,
    pub active_step_id: Option<String>,
    pub branch_name: String,
    pub card_json: Value,
    pub xray: Option<Value>,
    pub recent_trials: Value,
    pub unresolved_annotations: Value,
}

#[derive(Debug, Clone)]
pub struct SendPromptRequest {
    pub session_id: String,
    pub text: String,
    pub picked_context: Option<Value>,
    pub annotation_ids: Vec<String>,
    pub attachments: Vec<PromptAttachment>,
    pub builtin_llm: Option<BuiltinLlmOverride>,
}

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

fn atomic_write_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建会话目录失败：{e}"))?;
    }
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp.{}.{seq}", std::process::id()));
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| format!("序列化 JSON 失败：{e}"))?;
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败：{e}"))?;
        f.write_all(&bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
        let _ = f.sync_all();
    }
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            fs::write(path, &bytes).map_err(|e| format!("写入目标文件失败：{e}"))?;
        }
    }
    Ok(())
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

// ==================== 会话账本（Session Ledger） ====================

pub fn load_sessions_index(runs_root: &Path) -> SessionsIndexFile {
    let path = session_store_root(runs_root).join("sessions.json");
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<SessionsIndexFile>(&s).ok())
        .unwrap_or_default()
}

pub fn save_sessions_index(runs_root: &Path, index: &SessionsIndexFile) -> Result<(), String> {
    let path = session_store_root(runs_root).join("sessions.json");
    atomic_write_json(&path, index)
}

pub fn session_dir(runs_root: &Path, session_id: &str, is_safe_id: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
    if !is_safe_id(session_id) {
        return Err(format!("会话 ID `{session_id}` 不合法"));
    }
    Ok(session_store_root(runs_root).join(session_id))
}

pub fn append_session_message(
    runs_root: &Path,
    session_id: &str,
    msg: &AgentMessageEntry,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话消息目录失败：{e}"))?;
    let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("messages.jsonl"))
        .map_err(|e| format!("打开会话消息文件失败：{e}"))?;
    writeln!(f, "{line}").map_err(|e| format!("写入会话消息失败：{e}"))?;
    Ok(())
}

pub fn load_session_messages(
    runs_root: &Path,
    session_id: &str,
    limit: usize,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Vec<AgentMessageEntry> {
    let Ok(dir) = session_dir(runs_root, session_id, is_safe_id) else {
        return Vec::new();
    };
    let path = dir.join("messages.jsonl");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut items: Vec<AgentMessageEntry> = raw
        .lines()
        .filter_map(|l| serde_json::from_str::<AgentMessageEntry>(l).ok())
        .collect();
    let cap = limit.min(MAX_STORED_MESSAGES);
    if items.len() > cap {
        items = items.split_off(items.len() - cap);
    }
    items
}

pub fn next_session_id() -> String {
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("sess_{}_{seq}", now_epoch_secs())
}

pub fn next_message_id() -> String {
    let seq = MSG_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("msg_{}_{seq}", now_epoch_secs())
}

// ==================== CF 一跳 JSON 认知索引、特调护栏与零污染配置 ====================

/// 生成面向任意 AI 引擎的“一跳轻量化 JSON 认知索引”（人看精简 UI，AI 看一层 JSON 索引）。
pub fn build_cf_json_index(ctx: &CfCardContext) -> Value {
    let steps: Vec<Value> = ctx
        .card_json
        .get("steps")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|s| {
                    let sid = s["id"].as_str().unwrap_or("");
                    let xmeta = ctx.xray.as_ref().and_then(|x| x["steps"].get(sid));
                    json!({
                        "id": sid,
                        "tool": s["tool"],
                        "freedom": xmeta.and_then(|m| m["freedom"].as_str()).unwrap_or("locked"),
                        "label": xmeta.and_then(|m| m["label"].as_str()).unwrap_or(sid),
                        "impl_file": xmeta.and_then(|m| m["impl_file"].as_str()),
                        "impl_symbol": xmeta.and_then(|m| m["impl_symbol"].as_str()),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let slots: Vec<Value> = ctx
        .xray
        .as_ref()
        .and_then(|x| x["slots"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|sl| {
                    json!({
                        "id": sl["id"],
                        "title": sl["title"],
                        "kind": sl["kind"],
                        "input_key": sl["input_key"],
                        "item_count": sl["items"].as_array().map(|a| a.len()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let recent_trials: Vec<Value> = ctx
        .recent_trials
        .get("trials")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(5)
                .map(|t| {
                    json!({
                        "trial_id": t["trial_id"],
                        "step_id": t["step_id"],
                        "ok": t["ok"],
                        "elapsed_ms": t["elapsed_ms"],
                        "image_count": t["image_count"],
                        "error_code": t["error_code"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let unresolved_feedback = ctx
        .unresolved_annotations
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().take(6).cloned().collect::<Vec<_>>())
        .unwrap_or_default();

    json!({
        "schema": "relay.cf-agent-index/1",
        "card_id": ctx.card_id,
        "card_title": ctx.card_title,
        "cards_root": ctx.cards_root.to_string_lossy(),
        "active_step_id": ctx.active_step_id,
        "branch": ctx.branch_name,
        "steps": steps,
        "slots": slots,
        "recent_trials": recent_trials,
        "unresolved_annotations": unresolved_feedback,
        "mcp_server_name": "cartridgeflow-author",
        "mcp_tools": [
            "cf_desk_overview",
            "cf_step_xray",
            "cf_slot_read",
            "cf_slot_upsert",
            "cf_draft_update",
            "cf_validate_and_export",
            "cf_step_trial",
            "cf_trial_read",
            "cf_trial_feedback",
            "cf_trial_promote"
        ]
    })
}

/// 生成 CF 适配特调护栏提示词（吸收实战教训：禁污染平台底座、禁交空白占位框、必用试跑验真、结果带血缘）。
pub fn build_cf_system_adaptation(ctx: &CfCardContext, profile: PermissionProfile) -> String {
    let index_json = serde_json::to_string_pretty(&build_cf_json_index(ctx))
        .unwrap_or_else(|_| "{}".to_owned());
    let perm_rule = match profile {
        PermissionProfile::SafeTune => {
            "当前为【安全微调档（safe_tune）】：你仅允许通过 `cartridgeflow-author` 的 MCP 工具（`cf_slot_read / cf_slot_upsert / cf_draft_update / cf_step_trial / cf_validate_and_export`）调整有界插槽、公开参数边界与试跑验证；严禁直接改写卡带底层源码或 CF 平台代码。"
        }
        PermissionProfile::CardDev => {
            "当前为【卡带开发档（card_dev）】：你可以读写当前卡带目录（`cards_root`）内的卡带文件、插槽与伴随脚本，并通过 `cf_step_trial` 真实试跑验真；但**严禁**将具体业务硬编码进 CF-Relay 通用平台底座（`platform/`、`runtime/`），也禁止篡改 `R3a` 正式存证库。"
        }
    };

    format!(
        "你是嵌入在 CartridgeFlow-Relay 作者设计台（Author Desk）中的特调卡带协同代理。\n\
         \n\
         ## 必须遵守的 CF 工程铁律\n\
         1. {perm_rule}\n\
         2. **严格尊重三档自由度**：`locked` 步骤保骨架稳定，`slot` 必须遵守 `slots.json` 契约校验，`vibe` 须守住输出契约。\n\
         3. **禁止空白占位与口头交差（Figma 级即时反馈铁律）**：每次修改卡带步骤、脚本、插槽或参数后，**必须立即主动调用 `cf_step_trial` 做一次真实单步或级联试跑**，让设计台底部的「▶ 真实试跑舞台」与右侧的「🔍 真视觉解剖」自动刷新呈现真实数据/音频/视频/预览图给用户检验；绝不要只回复“我改好了，你自己去点试跑”。\n\
         4. **一句话从零造卡带闭环**：当用户用一句话提出新卡带需求时，快速规划最少必要步骤，写入真实可运行的 MCP 工具代码与 `slots.json`（含可挂载的无生命周期外挂仓 `attached_vaults` 如素材库/研收台），确保 `bindings.json` 已就绪，并立刻真跑一次向用户展示首批真实产出。\n\
         5. **结果导向与参数血缘**：向用户汇报时保持精简清晰，明确写出「本次改了什么 → 用了哪组参数/哪次 `trial_id` → 真实产出与下一步建议」，不倾倒冗余流水账。\n\
         6. **优先复用已挂载的 `cartridgeflow-author` MCP 10 工具**：通过工具操作会自动与设计台画布、实验分支快照和底部真结果舞台实时联动。\n\
         7. **同步维护单节点「真视觉解剖（anatomy）」与「专业代码/接口规范入口（code_entry）」**：搭建或修改任意步骤时，务必在 `slots.json` 的 `steps.<id>` 中声明 `anatomy.views` 的积木类型（`sieve` / `diff` / `lanes` / `layers`）、`live_bind` 与真实 `filter_rules`（**严禁在 `slots.json` 中编造假新闻/假秒数/假样例数据**，必须靠 `cf_step_trial` 跑出真实数据来填充解剖视图），并填写 `code_entry`（真实函数 `file/symbol`、子函数 `anchors` 与外部/企业接口契约 `interface_spec`）。\n\
         \n\
         ## 当前卡带一跳 JSON 认知索引\n\
         ```json\n{index_json}\n```"
    )
}

/// 生成跨引擎切换或断线恢复时的结构化交接单（Handoff Brief）。
pub fn build_handoff_brief(
    prev: &AgentSessionRecord,
    prev_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
) -> String {
    let recent_lines: Vec<String> = prev_messages
        .iter()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| {
            let body: String = m.text.chars().take(240).collect();
            format!("- [{} / {}]: {}", m.role, m.sender, body.replace('\n', " "))
        })
        .collect();
    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    format!(
        "【CF 设计台跨引擎/断点交接单】\n\
         - 原会话：{}（驱动：{}，原状态：{}，最近步骤：{}，最近试跑：{}）\n\
         - 目标卡带：{}（{}），当前分支：{}\n\
         - 最近对话摘要：\n{}\n\
         - 最新一跳索引 JSON：{}\n\
         请先消化以上状态，无需重复寒暄，直接承接用户接下来的指令。",
        prev.session_id,
        prev.driver_id,
        prev.status,
        prev.last_step_id.as_deref().unwrap_or("无"),
        prev.last_trial_id.as_deref().unwrap_or("无"),
        ctx.card_id,
        ctx.card_title,
        ctx.branch_name,
        if recent_lines.is_empty() {
            "- （原会话尚无对话记录）".to_owned()
        } else {
            recent_lines.join("\n")
        },
        idx
    )
}

/// 在 `<runs_root>-sessions/<session_id>/` 生成零污染会话级配置文件（绝不改写用户全局 CLI 设置）。
pub fn write_session_runtime_files(
    runs_root: &Path,
    session_id: &str,
    ctx: &CfCardContext,
    profile: PermissionProfile,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话临时配置目录失败：{e}"))?;

    let cfg_str = ctx
        .author_config_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let mcp_cfg = json!({
        "mcpServers": {
            "cartridgeflow-author": {
                "command": ctx.cli_exe_path,
                "args": ["author-mcp", "--config", cfg_str]
            }
        }
    });

    let mcp_path = dir.join("session-mcp.json");
    atomic_write_json(&mcp_path, &mcp_cfg)?;

    let agy_settings = json!({
        "mcpServers": {
            "cartridgeflow-author": {
                "command": ctx.cli_exe_path,
                "args": ["author-mcp", "--config", cfg_str]
            }
        }
    });
    let settings_path = dir.join("session-agy-settings.json");
    atomic_write_json(&settings_path, &agy_settings)?;

    let prompt_path = dir.join("cf-adaptation-prompt.txt");
    let adaptation = build_cf_system_adaptation(ctx, profile);
    fs::write(&prompt_path, adaptation.as_bytes())
        .map_err(|e| format!("写入特调提示词失败：{e}"))?;

    Ok((settings_path, mcp_path, prompt_path))
}

/// 构造外弹或嵌入式 CLI 终端的零污染启动命令规格。
pub fn build_terminal_launch_spec(
    driver: &DriverProbeStatus,
    session: &AgentSessionRecord,
    ctx: &CfCardContext,
    settings_path: &Path,
    mcp_path: &Path,
) -> Value {
    let exe = driver
        .resolved_path
        .clone()
        .unwrap_or_else(|| driver.manifest.executable.clone());
    let mut args: Vec<String> = Vec::new();

    match driver.manifest.id.as_str() {
        "antigravity" => {
            args.push("--settings".into());
            args.push(settings_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            if session.permission_profile == PermissionProfile::SafeTune {
                args.push("--sandbox".into());
            }
            if let Some(ref native_id) = session.native_session_id {
                args.push("--resume".into());
                args.push(native_id.clone());
            } else {
                args.push("-i".into());
                args.push(format!(
                    "请先调用 cf_desk_overview 确认当前 CartridgeFlow 卡带「{}」（{}）的三档自由度、插槽与最近试跑，并遵循 CF 工程纪律协助我迭代。",
                    ctx.card_title, ctx.card_id
                ));
            }
        }
        "claude-code" => {
            args.push("--mcp-config".into());
            args.push(mcp_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            if session.permission_profile == PermissionProfile::SafeTune {
                args.push("--permission-mode".into());
                args.push("plan".into());
            }
            if let Some(ref native_id) = session.native_session_id {
                args.push("--resume".into());
                args.push(native_id.clone());
            }
        }
        "codex" => {
            let cfg_str = ctx
                .author_config_path
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .replace('\\', "\\\\");
            let exe_esc = ctx.cli_exe_path.replace('\\', "\\\\");
            args.push("-c".into());
            args.push(format!("mcp_servers.cartridgeflow_author.command=\"{exe_esc}\""));
            args.push("-c".into());
            args.push(format!(
                "mcp_servers.cartridgeflow_author.args=[\"author-mcp\",\"--config\",\"{cfg_str}\"]"
            ));
            if let Some(ref native_id) = session.native_session_id {
                args.push("resume".into());
                args.push(native_id.clone());
            }
        }
        _ => {
            args.extend(driver.manifest.pty_args.clone());
            if let (Some(flag), Some(native_id)) = (&driver.manifest.resume_flag, &session.native_session_id) {
                args.push(flag.clone());
                args.push(native_id.clone());
            }
        }
    }

    let command_line = std::iter::once(quote_shell_arg(&exe))
        .chain(args.iter().map(|a| quote_shell_arg(a)))
        .collect::<Vec<_>>()
        .join(" ");

    json!({
        "driver_id": driver.manifest.id,
        "driver_name": driver.manifest.name,
        "executable": exe,
        "args": args,
        "cwd": ctx.cards_root.to_string_lossy(),
        "settings_path": settings_path.to_string_lossy(),
        "mcp_config_path": mcp_path.to_string_lossy(),
        "command_line": command_line,
        "resuming": session.native_session_id.is_some(),
        "native_session_id": session.native_session_id,
    })
}

fn quote_shell_arg(s: &str) -> String {
    if s.is_empty() || s.chars().any(|c| c.is_whitespace() || "\"'&|<>^$".contains(c)) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_owned()
    }
}

/// 一键弹出已装载 CF 零污染特调的原生系统终端窗口（Windows PowerShell / Linux 终端）。
pub fn spawn_external_terminal(spec: &Value) -> Result<(), String> {
    let exe = spec["executable"].as_str().ok_or("缺少可执行程序路径")?;
    let cwd = spec["cwd"].as_str().unwrap_or(".");
    let args: Vec<String> = spec["args"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();

    #[cfg(windows)]
    {
        let ps_escape = |s: &str| format!("'{}'", s.replace('\'', "''"));
        let mut invoke = format!("& {}", ps_escape(exe));
        for a in &args {
            invoke.push(' ');
            invoke.push_str(&ps_escape(a));
        }
        let script = format!("Set-Location -LiteralPath {}; {}", ps_escape(cwd), invoke);
        std::process::Command::new("cmd.exe")
            .args([
                "/C",
                "start",
                "CartridgeFlow Agent CLI",
                "powershell.exe",
                "-NoExit",
                "-Command",
                &script,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("弹出外置终端失败：{e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let cmdline = spec["command_line"].as_str().unwrap_or(exe);
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            if resolve_executable_path(term, &[]).is_some() {
                let mut c = std::process::Command::new(term);
                c.current_dir(cwd);
                if term == "gnome-terminal" {
                    c.args(["--", "bash", "-lc", &format!("{cmdline}; exec bash")]);
                } else {
                    c.args(["-e", "bash", "-lc", &format!("{cmdline}; exec bash")]);
                }
                c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                if c.spawn().is_ok() {
                    return Ok(());
                }
            }
        }
        Err("当前环境未检测到图形终端，请复制启动命令手动运行".into())
    }
}

// ==================== ACP v1 双向 JSON-RPC 客户端（零新增 crate 依赖） ====================

struct PendingPermission {
    reply_tx: oneshot::Sender<Value>,
}

/// ACP 会话期间实时采集的驱动元数据（订阅等级、可用模型/思考深度/模式、动态原生斜杠命令、上下文 Token 占用与认证能力）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcpLiveMeta {
    #[serde(default)]
    pub agent_name: Option<String>,
    #[serde(default)]
    pub agent_version: Option<String>,
    #[serde(default)]
    pub tier_name: Option<String>,
    #[serde(default)]
    pub tier_id: Option<String>,
    #[serde(default)]
    pub auth_methods: Vec<Value>,
    #[serde(default)]
    pub supports_logout: bool,
    #[serde(default)]
    pub supports_list_sessions: bool,
    #[serde(default)]
    pub available_models: Vec<Value>,
    #[serde(default)]
    pub current_model_id: Option<String>,
    #[serde(default)]
    pub available_modes: Vec<Value>,
    #[serde(default)]
    pub current_mode_id: Option<String>,
    #[serde(default)]
    pub config_options: Vec<Value>,
    #[serde(default)]
    pub available_commands: Vec<Value>,
    #[serde(default)]
    pub context_used: u64,
    #[serde(default)]
    pub context_size: u64,
}

pub struct AcpLiveSession {
    pub native_session_id: Mutex<Option<String>>,
    pub supports_image: AtomicBool,
    pub supports_fork: AtomicBool,
    pub alive: Arc<AtomicBool>,
    pub meta: Arc<Mutex<AcpLiveMeta>>,
    stdin: Arc<tokio::sync::Mutex<ChildStdin>>,
    child: Arc<tokio::sync::Mutex<Child>>,
    pending_rpc: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>,
    pending_perms: Arc<Mutex<HashMap<String, PendingPermission>>>,
    next_id: AtomicU64,
    active_turn_msg_id: Arc<Mutex<Option<String>>>,
    active_text_buf: Arc<Mutex<String>>,
    active_thinking_buf: Arc<Mutex<String>>,
    reader_task: Mutex<Option<JoinHandle<()>>>,
}

impl AcpLiveSession {
    pub async fn connect(
        session_id: String,
        driver: &DriverProbeStatus,
        ctx: &CfCardContext,
        profile: PermissionProfile,
        resume_native_id: Option<&str>,
        handoff_prefix: Option<&str>,
        events_tx: broadcast::Sender<AgentUiEvent>,
    ) -> Result<Arc<Self>, String> {
        let exe = driver
            .resolved_path
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&driver.manifest.executable);

        let mut cmd = Command::new(exe);
        cmd.args(&driver.manifest.acp_args);
        match profile {
            PermissionProfile::SafeTune => {
                cmd.args(&driver.manifest.safe_tune_extra_args);
            }
            PermissionProfile::CardDev => {
                cmd.args(&driver.manifest.card_dev_extra_args);
            }
        }
        cmd.current_dir(&ctx.cards_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 ACP 驱动 `{}` 失败：{e}", driver.manifest.name))?;
        let stdin = child.stdin.take().ok_or("无法打开 ACP stdin 管道")?;
        let stdout = child.stdout.take().ok_or("无法打开 ACP stdout 管道")?;

        let pending_rpc: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let pending_perms: Arc<Mutex<HashMap<String, PendingPermission>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let meta_arc = Arc::new(Mutex::new(AcpLiveMeta::default()));
        let active_turn_msg_id = Arc::new(Mutex::new(None::<String>));
        let active_text_buf = Arc::new(Mutex::new(String::new()));
        let active_thinking_buf = Arc::new(Mutex::new(String::new()));
        let stdin_arc = Arc::new(tokio::sync::Mutex::new(stdin));

        let live = Arc::new(Self {
            native_session_id: Mutex::new(resume_native_id.map(str::to_owned)),
            supports_image: AtomicBool::new(driver.manifest.supports_image),
            supports_fork: AtomicBool::new(driver.manifest.supports_fork),
            alive: alive.clone(),
            meta: meta_arc.clone(),
            stdin: stdin_arc.clone(),
            child: Arc::new(tokio::sync::Mutex::new(child)),
            pending_rpc: pending_rpc.clone(),
            pending_perms: pending_perms.clone(),
            next_id: AtomicU64::new(1),
            active_turn_msg_id: active_turn_msg_id.clone(),
            active_text_buf: active_text_buf.clone(),
            active_thinking_buf: active_thinking_buf.clone(),
            reader_task: Mutex::new(None),
        });

        // 启动后台 stdout JSON-RPC 读取循环
        let live_weak = Arc::downgrade(&live);
        let ev_tx = events_tx.clone();
        let sess_id_for_reader = session_id.clone();
        let card_id_for_reader = ctx.card_id.clone();
        let drv_id_for_reader = driver.manifest.id.clone();
        let reader_handle = tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };

                // 1. JSON-RPC 响应（无 method，有 id）
                if msg.get("method").is_none() && msg.get("id").is_some() {
                    if let Some(id) = msg["id"].as_u64() {
                        let tx = pending_rpc
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .remove(&id);
                        if let Some(tx) = tx {
                            if let Some(err) = msg.get("error") {
                                let detail = err["message"]
                                    .as_str()
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| err.to_string());
                                let _ = tx.send(Err(detail));
                            } else {
                                let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                            }
                        }
                    }
                    continue;
                }

                let method = msg["method"].as_str().unwrap_or("");
                let params = msg.get("params").cloned().unwrap_or(Value::Null);

                // 2. 服务端推送通知（session/update）
                if method == "session/update" {
                    handle_acp_session_update(
                        &sess_id_for_reader,
                        &params,
                        &active_turn_msg_id,
                        &active_text_buf,
                        &active_thinking_buf,
                        &meta_arc,
                        &ev_tx,
                    );
                    continue;
                }

                // 3. 服务端反向请求（如 session/request_permission）
                if let Some(req_id_val) = msg.get("id").cloned() {
                    if method == "session/request_permission" {
                        let perm_req_id = format!("perm_{}", TEMP_SEQ.fetch_add(1, Ordering::Relaxed));
                        let tool_title = params["toolCall"]["title"]
                            .as_str()
                            .or_else(|| params["toolCall"]["name"].as_str())
                            .unwrap_or("外部工具操作")
                            .to_owned();
                        let tool_name = params["toolCall"]["kind"]
                            .as_str()
                            .or_else(|| params["toolCall"]["name"].as_str())
                            .unwrap_or("tool")
                            .to_owned();
                        let desc = params["toolCall"]["rawInput"]
                            .as_object()
                            .map(|o| serde_json::to_string(o).unwrap_or_default())
                            .unwrap_or_default();
                        let options = params["options"].as_array().cloned().unwrap_or_default();

                        let (reply_tx, reply_rx) = oneshot::channel::<Value>();
                        pending_perms
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(perm_req_id.clone(), PendingPermission { reply_tx });

                        let _ = ev_tx.send(AgentUiEvent::PermissionRequested {
                            session_id: sess_id_for_reader.clone(),
                            request_id: perm_req_id.clone(),
                            tool_name,
                            title: tool_title,
                            description: desc,
                            options: options.clone(),
                        });

                        let stdin_reply = stdin_arc.clone();
                        let perms_cleanup = pending_perms.clone();
                        tokio::spawn(async move {
                            let chosen = match tokio::time::timeout(Duration::from_secs(180), reply_rx).await {
                                Ok(Ok(v)) => v,
                                _ => {
                                    perms_cleanup.lock().unwrap_or_else(|e| e.into_inner()).remove(&perm_req_id);
                                    json!({"outcome": {"outcome": "cancelled"}})
                                }
                            };
                            let resp = json!({
                                "jsonrpc": "2.0",
                                "id": req_id_val,
                                "result": chosen,
                            });
                            if let Ok(mut line) = serde_json::to_string(&resp) {
                                line.push('\n');
                                let mut w = stdin_reply.lock().await;
                                let _ = w.write_all(line.as_bytes()).await;
                                let _ = w.flush().await;
                            }
                        });
                    } else {
                        // 其他未实现的客户端能力请求诚实返回 MethodNotFound
                        let resp = json!({
                            "jsonrpc": "2.0",
                            "id": req_id_val,
                            "error": { "code": -32601, "message": format!("Unsupported client method: {method}") }
                        });
                        if let Ok(mut line) = serde_json::to_string(&resp) {
                            line.push('\n');
                            let mut w = stdin_arc.lock().await;
                            let _ = w.write_all(line.as_bytes()).await;
                            let _ = w.flush().await;
                        }
                    }
                }
            }

            // stdout EOF：清理挂起 RPC 并广播断线通知
            let was_alive = alive.swap(false, Ordering::AcqRel);
            {
                let mut map = pending_rpc.lock().unwrap_or_else(|e| e.into_inner());
                for (_, tx) in map.drain() {
                    let _ = tx.send(Err("ACP 代理连接意外中断（EOF）".into()));
                }
            }
            if was_alive {
                let native_id = live_weak
                    .upgrade()
                    .and_then(|s| s.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone());
                let _ = ev_tx.send(AgentUiEvent::SessionDisconnected {
                    session_id: sess_id_for_reader,
                    card_id: card_id_for_reader,
                    driver_id: drv_id_for_reader,
                    can_resume: native_id.is_some(),
                    native_session_id: native_id,
                    reason: "外部 ACP 代理进程已退出或连接中断，可使用原会话 ID 断点续接。".into(),
                });
            }
        });
        *live.reader_task.lock().unwrap_or_else(|e| e.into_inner()) = Some(reader_handle);

        // 1. ACP initialize 握手
        let init_res = live
            .rpc_call(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": { "name": "CartridgeFlow Author Desk", "version": "1.0.0" }
                }),
                Duration::from_secs(20),
            )
            .await?;

        if let Some(img) = init_res["agentCapabilities"]["promptCapabilities"]["image"].as_bool() {
            live.supports_image.store(img, Ordering::Release);
        }
        let has_fork = init_res["agentCapabilities"]["sessionCapabilities"]
            .get("fork")
            .is_some()
            || init_res["agentCapabilities"]["session_capabilities"]
                .get("fork")
                .is_some();
        live.supports_fork.store(has_fork, Ordering::Release);
        {
            let mut m = live.meta.lock().unwrap_or_else(|e| e.into_inner());
            m.agent_name = init_res["agentInfo"]["name"].as_str().map(str::to_owned);
            m.agent_version = init_res["agentInfo"]["version"].as_str().map(str::to_owned);
            m.auth_methods = init_res["authMethods"].as_array().cloned().unwrap_or_default();
            m.supports_logout = init_res["agentCapabilities"]["auth"].get("logout").is_some();
            m.supports_list_sessions = init_res["agentCapabilities"]["sessionCapabilities"]
                .get("list")
                .is_some()
                || init_res["agentCapabilities"]["session_capabilities"]
                    .get("list")
                    .is_some();
        }

        // 2. 构造零污染会话级 author-mcp + CF 特调追加指令
        let cfg_str = ctx
            .author_config_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let mcp_servers = json!([
            {
                "name": "cartridgeflow-author",
                "command": ctx.cli_exe_path,
                "args": ["author-mcp", "--config", cfg_str],
                "env": []
            }
        ]);
        let mut adaptation = build_cf_system_adaptation(ctx, profile);
        if let Some(handoff) = handoff_prefix.filter(|s| !s.trim().is_empty()) {
            adaptation.push_str("\n\n");
            adaptation.push_str(handoff);
        }
        let meta = json!({
            "antigravity": {
                "systemPrompt": { "append": adaptation }
            }
        });

        // 3. 按需恢复旧会话（session/resume -> session/load）或新建会话（session/new）
        let cwd_str = ctx.cards_root.to_string_lossy().into_owned();
        let session_payload = if let Some(old_id) = resume_native_id.filter(|s| !s.trim().is_empty()) {
            let resume_params = json!({
                "sessionId": old_id,
                "cwd": cwd_str,
                "mcpServers": mcp_servers,
                "_meta": meta,
            });
            let loaded = match live.rpc_call("session/resume", resume_params.clone(), Duration::from_secs(25)).await {
                Ok(v) => Ok(v),
                Err(_) => live.rpc_call("session/load", resume_params, Duration::from_secs(25)).await,
            };
            match loaded {
                Ok(val) => val,
                Err(_) => {
                    live.rpc_call(
                        "session/new",
                        json!({
                            "cwd": cwd_str,
                            "mcpServers": mcp_servers,
                            "_meta": meta,
                        }),
                        Duration::from_secs(25),
                    )
                    .await?
                }
            }
        } else {
            live.rpc_call(
                "session/new",
                json!({
                    "cwd": cwd_str,
                    "mcpServers": mcp_servers,
                    "_meta": meta,
                }),
                Duration::from_secs(25),
            )
            .await?
        };
        let final_native_id = session_payload["sessionId"]
            .as_str()
            .or(resume_native_id)
            .ok_or("ACP session/new 未返回 sessionId")?
            .to_owned();

        // 提取模型、思考深度、模式、订阅等级等实时元数据
        {
            let mut m = live.meta.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(models) = session_payload.get("models") {
                if let Some(arr) = models["availableModels"].as_array() {
                    m.available_models = arr.clone();
                }
                if let Some(cur) = models["currentModelId"].as_str() {
                    m.current_model_id = Some(cur.to_owned());
                }
            }
            if let Some(modes) = session_payload.get("modes") {
                if let Some(arr) = modes["availableModes"].as_array() {
                    m.available_modes = arr.clone();
                }
                if let Some(cur) = modes["currentModeId"].as_str() {
                    m.current_mode_id = Some(cur.to_owned());
                }
            }
            if let Some(opts) = session_payload["configOptions"].as_array() {
                m.config_options = opts.clone();
            }
            if let Some(tier) = session_payload.pointer("/_meta/antigravity/tier") {
                if let Some(name) = tier["name"].as_str() {
                    m.tier_name = Some(name.to_owned());
                }
                if let Some(id) = tier["id"].as_str() {
                    m.tier_id = Some(id.to_owned());
                }
            }
        }
        let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
            session_id,
            meta: live.meta_snapshot(),
        });

        *live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(final_native_id);
        Ok(live)
    }

    pub async fn rpc_call(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        if !self.alive.load(Ordering::Acquire) {
            return Err("ACP 会话已断开".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_rpc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');
        {
            let mut w = self.stdin.lock().await;
            if let Err(e) = w.write_all(line.as_bytes()).await.and_then(|_| Ok(())) {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("写入 ACP 管道失败：{e}"));
            }
            if let Err(e) = w.flush().await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("刷新 ACP 管道失败：{e}"));
            }
        }

        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err("等待 ACP 响应通道关闭".into()),
            Err(_) => {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                Err(format!("ACP 请求 `{method}` 超时"))
            }
        }
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        if !self.alive.load(Ordering::Acquire) {
            return Ok(());
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');
        let mut w = self.stdin.lock().await;
        w.write_all(line.as_bytes())
            .await
            .map_err(|e| format!("写入 ACP 通知失败：{e}"))?;
        w.flush()
            .await
            .map_err(|e| format!("刷新 ACP 通知失败：{e}"))?;
        Ok(())
    }

    pub async fn send_prompt(
        &self,
        message_id: &str,
        prompt_blocks: Vec<Value>,
    ) -> Result<(String, String, Option<String>), String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("ACP 会话缺少 native_session_id")?;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(message_id.to_owned());
        self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();

        let res = self
            .rpc_call(
                "session/prompt",
                json!({
                    "sessionId": native_id,
                    "prompt": prompt_blocks,
                }),
                Duration::from_secs(600),
            )
            .await;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let text = self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking_raw = self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking = (!thinking_raw.trim().is_empty()).then_some(thinking_raw);

        match res {
            Ok(val) => {
                let stop_reason = val["stopReason"]
                    .as_str()
                    .or_else(|| val["stop_reason"].as_str())
                    .unwrap_or("end_turn")
                    .to_owned();
                let final_text = if !text.trim().is_empty() {
                    text
                } else {
                    val["text"].as_str().unwrap_or("已完成本轮处理。").to_owned()
                };
                Ok((stop_reason, final_text, thinking))
            }
            Err(e) => Err(e),
        }
    }

    pub async fn fork_native_session(&self, ctx: &CfCardContext) -> Result<String, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        if !self.supports_fork.load(Ordering::Acquire) {
            return Err("当前 ACP 驱动未声明 session/fork 能力".into());
        }
        let cfg_str = ctx
            .author_config_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let res = self
            .rpc_call(
                "session/fork",
                json!({
                    "sessionId": native_id,
                    "cwd": ctx.cards_root.to_string_lossy(),
                    "mcpServers": [{
                        "name": "cartridgeflow-author",
                        "command": ctx.cli_exe_path,
                        "args": ["author-mcp", "--config", cfg_str],
                        "env": []
                    }]
                }),
                Duration::from_secs(20),
            )
            .await?;
        res["sessionId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "session/fork 未返回新 sessionId".to_owned())
    }

    pub async fn cancel_turn(&self) {
        let native_id = {
            self.native_session_id
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        if let Some(native_id) = native_id {
            let _ = self
                .notify("session/cancel", json!({ "sessionId": native_id }))
                .await;
        }
    }

    pub fn resolve_permission(&self, request_id: &str, option_id: Option<&str>) -> bool {
        let pending = self
            .pending_perms
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(request_id);
        let Some(p) = pending else {
            return false;
        };
        let payload = match option_id.filter(|s| !s.trim().is_empty()) {
            Some(oid) => json!({ "outcome": { "outcome": "selected", "optionId": oid } }),
            None => json!({ "outcome": { "outcome": "cancelled" } }),
        };
        p.reply_tx.send(payload).is_ok()
    }

    pub fn meta_snapshot(&self) -> Value {
        let m = self.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        serde_json::to_value(m).unwrap_or(Value::Null)
    }

    pub async fn set_model(&self, model_id: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_model",
                json!({ "sessionId": native_id, "modelId": model_id }),
                Duration::from_secs(15),
            )
            .await?;
        self.meta
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_model_id = Some(model_id.to_owned());
        Ok(res)
    }

    pub async fn set_mode(&self, mode_id: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_mode",
                json!({ "sessionId": native_id, "modeId": mode_id }),
                Duration::from_secs(15),
            )
            .await?;
        self.meta
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_mode_id = Some(mode_id.to_owned());
        Ok(res)
    }

    pub async fn set_config_option(&self, config_id: &str, value: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_config_option",
                json!({ "sessionId": native_id, "configId": config_id, "value": value }),
                Duration::from_secs(15),
            )
            .await?;
        if let Some(opts) = res.get("configOptions").and_then(Value::as_array) {
            self.meta
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .config_options = opts.clone();
        }
        Ok(res)
    }

    pub async fn list_native_sessions(&self, cwd: &Path) -> Result<Vec<Value>, String> {
        let res = self
            .rpc_call(
                "session/list",
                json!({ "cwd": cwd.to_string_lossy() }),
                Duration::from_secs(15),
            )
            .await?;
        Ok(res["sessions"].as_array().cloned().unwrap_or_default())
    }

    pub async fn logout(&self) -> Result<Value, String> {
        self.rpc_call("logout", json!({}), Duration::from_secs(15))
            .await
    }

    pub async fn shutdown(&self) {
        self.alive.store(false, Ordering::Release);
        self.cancel_turn().await;
        let mut child = self.child.lock().await;
        let _ = child.start_kill();
        let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
        if let Some(h) = self.reader_task.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.abort();
        }
    }
}

fn extract_acp_text_chunk(update: &Value) -> Option<String> {
    if let Some(t) = update["content"]["text"].as_str() {
        return Some(t.to_owned());
    }
    if let Some(t) = update["text"].as_str() {
        return Some(t.to_owned());
    }
    if let Some(arr) = update["content"].as_array() {
        let joined: String = arr
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect();
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

fn handle_acp_session_update(
    session_id: &str,
    params: &Value,
    active_msg_id: &Arc<Mutex<Option<String>>>,
    text_buf: &Arc<Mutex<String>>,
    thinking_buf: &Arc<Mutex<String>>,
    meta_arc: &Arc<Mutex<AcpLiveMeta>>,
    events_tx: &broadcast::Sender<AgentUiEvent>,
) {
    let update = params.get("update").unwrap_or(params);
    let kind = update["sessionUpdate"]
        .as_str()
        .or_else(|| update["type"].as_str())
        .unwrap_or("");
    let msg_id = active_msg_id
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| "live".to_owned());

    match kind {
        "agent_message_chunk" | "message_chunk" => {
            if let Some(delta) = extract_acp_text_chunk(update) {
                text_buf.lock().unwrap_or_else(|e| e.into_inner()).push_str(&delta);
                let _ = events_tx.send(AgentUiEvent::MessageDelta {
                    session_id: session_id.to_owned(),
                    message_id: msg_id,
                    channel: "text".into(),
                    delta,
                });
            }
        }
        "agent_thought_chunk" | "thought_chunk" => {
            if let Some(delta) = extract_acp_text_chunk(update) {
                thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).push_str(&delta);
                let _ = events_tx.send(AgentUiEvent::MessageDelta {
                    session_id: session_id.to_owned(),
                    message_id: msg_id,
                    channel: "thinking".into(),
                    delta,
                });
            }
        }
        "tool_call" | "tool_call_update" => {
            let tool_call_id = update["toolCallId"]
                .as_str()
                .or_else(|| update["id"].as_str())
                .unwrap_or("tool")
                .to_owned();
            let title = update["title"]
                .as_str()
                .or_else(|| update["name"].as_str())
                .unwrap_or("工具调用")
                .to_owned();
            let tool_name = update["kind"]
                .as_str()
                .or_else(|| update["name"].as_str())
                .unwrap_or(&title)
                .to_owned();
            let status = update["status"].as_str().unwrap_or("in_progress").to_owned();
            let input = update.get("rawInput").cloned();
            let output = update.get("rawOutput").cloned();
            let step_id = input
                .as_ref()
                .and_then(|v| v["step_id"].as_str().map(str::to_owned));
            let trial_id = output
                .as_ref()
                .and_then(|v| v["trial_id"].as_str().map(str::to_owned));
            let _ = events_tx.send(AgentUiEvent::ToolCallUpdate {
                session_id: session_id.to_owned(),
                tool_call_id,
                tool_name,
                title,
                status,
                input,
                output,
                step_id,
                trial_id,
            });
        }
        "available_commands_update" => {
            if let Some(cmds) = update["availableCommands"].as_array() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.available_commands = cmds.clone();
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        "usage_update" => {
            let snap = {
                let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(used) = update["used"].as_u64() {
                    m.context_used = used;
                }
                if let Some(size) = update["size"].as_u64() {
                    m.context_size = size;
                }
                serde_json::to_value(m.clone()).unwrap_or(Value::Null)
            };
            let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                session_id: session_id.to_owned(),
                meta: snap,
            });
        }
        "current_mode_update" => {
            if let Some(mode_id) = update["currentModeId"].as_str() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.current_mode_id = Some(mode_id.to_owned());
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        "config_option_update" => {
            if let Some(opts) = update["configOptions"].as_array() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.config_options = opts.clone();
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        _ => {}
    }
}

// ==================== NDJSON 流式驱动（Claude Code / Codex / 自定义） ====================

pub async fn run_stream_json_turn(
    session_id: &str,
    message_id: &str,
    driver: &DriverProbeStatus,
    ctx: &CfCardContext,
    profile: PermissionProfile,
    native_session_id: Option<&str>,
    mcp_path: &Path,
    prompt_text: &str,
    events_tx: &broadcast::Sender<AgentUiEvent>,
) -> Result<(Option<String>, String), String> {
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&driver.manifest.executable);

    let mut args: Vec<String> = Vec::new();
    match driver.manifest.id.as_str() {
        "claude-code" => {
            args.extend(driver.manifest.stream_args.clone());
            args.push("--mcp-config".into());
            args.push(mcp_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            match profile {
                PermissionProfile::SafeTune => args.extend(driver.manifest.safe_tune_extra_args.clone()),
                PermissionProfile::CardDev => args.extend(driver.manifest.card_dev_extra_args.clone()),
            }
            if let Some(nid) = native_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("--resume".into());
                args.push(nid.to_owned());
            } else {
                args.push("--append-system-prompt".into());
                args.push(build_cf_system_adaptation(ctx, profile));
            }
            args.push(prompt_text.to_owned());
        }
        "codex" => {
            let cfg_str = ctx
                .author_config_path
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .replace('\\', "\\\\");
            let exe_esc = ctx.cli_exe_path.replace('\\', "\\\\");
            args.push("-c".into());
            args.push(format!("mcp_servers.cartridgeflow_author.command=\"{exe_esc}\""));
            args.push("-c".into());
            args.push(format!(
                "mcp_servers.cartridgeflow_author.args=[\"author-mcp\",\"--config\",\"{cfg_str}\"]"
            ));
            args.push("exec".into());
            args.push("--json".into());
            match profile {
                PermissionProfile::SafeTune => args.extend(driver.manifest.safe_tune_extra_args.clone()),
                PermissionProfile::CardDev => args.extend(driver.manifest.card_dev_extra_args.clone()),
            }
            if let Some(nid) = native_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("resume".into());
                args.push(nid.to_owned());
                args.push(prompt_text.to_owned());
            } else {
                let full_prompt = format!(
                    "{}\n\n---\n用户需求：\n{}",
                    build_cf_system_adaptation(ctx, profile),
                    prompt_text
                );
                args.push(full_prompt);
            }
        }
        _ => {
            args.extend(driver.manifest.stream_args.clone());
            if let (Some(flag), Some(nid)) = (&driver.manifest.resume_flag, native_session_id) {
                args.push(flag.clone());
                args.push(nid.to_owned());
            }
            args.push(prompt_text.to_owned());
        }
    }

    let mut cmd = Command::new(exe);
    cmd.args(&args)
        .current_dir(&ctx.cards_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动流式驱动 `{}` 失败：{e}", driver.manifest.name))?;
    let stdout = child.stdout.take().ok_or("无法读取驱动 stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    let mut captured_native_id = native_session_id.map(str::to_owned);
    let mut reply_buf = String::new();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(sid) = obj["session_id"]
            .as_str()
            .or_else(|| obj["thread_id"].as_str())
            .filter(|s| !s.is_empty())
        {
            captured_native_id = Some(sid.to_owned());
        }
        // 解析 Claude stream-json / Codex exec --json 常见文本与结果事件
        let delta = obj["result"]
            .as_str()
            .or_else(|| obj["item"]["text"].as_str())
            .or_else(|| obj["delta"]["text"].as_str())
            .or_else(|| {
                obj["message"]["content"]
                    .as_array()
                    .and_then(|arr| arr.iter().find_map(|b| b["text"].as_str()))
            });
        if let Some(text) = delta.filter(|s| !s.is_empty()) {
            if obj["type"] == "result" || obj["type"] == "item.completed" {
                reply_buf = text.to_owned();
            } else {
                reply_buf.push_str(text);
            }
            let _ = events_tx.send(AgentUiEvent::MessageDelta {
                session_id: session_id.to_owned(),
                message_id: message_id.to_owned(),
                channel: "text".into(),
                delta: text.to_owned(),
            });
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("等待驱动退出失败：{e}"))?;
    if !status.success() && reply_buf.trim().is_empty() {
        return Err(format!(
            "驱动 `{}` 退出码 {:?}，未能产出有效回复",
            driver.manifest.name,
            status.code()
        ));
    }
    Ok((
        captured_native_id,
        if reply_buf.trim().is_empty() {
            "驱动已完成本轮执行。".to_owned()
        } else {
            reply_buf
        },
    ))
}

// ==================== 内置极简默认兜底驱动（cf-builtin） ====================

fn curl_escape_strict(value: &str) -> Result<String, String> {
    if value.contains('\r') || value.contains('\n') || value.contains('\0') {
        return Err("请求头或配置包含非法控制字符".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
}

async fn post_builtin_llm(
    cfg: &BuiltinLlmOverride,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String, String> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if base.is_empty() || cfg.api_key.trim().is_empty() {
        return Err("未配置内置默认引擎的外部中转 Base URL 或 API Key".into());
    }
    let is_anthropic = cfg.protocol == "anthropic";
    let url = if is_anthropic {
        format!("{base}/messages")
    } else {
        format!("{base}/chat/completions")
    };
    let model = if cfg.model.trim().is_empty() {
        "gpt-4.1"
    } else {
        cfg.model.trim()
    };
    let body = if is_anthropic {
        json!({
            "model": model,
            "max_tokens": 1024,
            "system": system_prompt,
            "messages": [{"role": "user", "content": user_prompt}]
        })
    } else {
        json!({
            "model": model,
            "temperature": cfg.temperature.unwrap_or(0.35),
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt}
            ]
        })
    };

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let body_path = env::temp_dir().join(format!("cf-builtin-llm-{}-{seq}.json", std::process::id()));
    let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    fs::write(&body_path, &bytes).map_err(|e| format!("写入临时请求失败：{e}"))?;

    let mut curl_cfg = String::new();
    curl_cfg.push_str(&format!("url = \"{}\"\n", curl_escape_strict(&url)?));
    curl_cfg.push_str("request = \"POST\"\n");
    curl_cfg.push_str("max-time = 45\n");
    curl_cfg.push_str("header = \"Content-Type: application/json\"\n");
    if is_anthropic {
        curl_cfg.push_str(&format!("header = \"x-api-key: {}\"\n", curl_escape_strict(cfg.api_key.trim())?));
        curl_cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
    } else {
        curl_cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            curl_escape_strict(cfg.api_key.trim())?
        ));
    }
    curl_cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        curl_escape_strict(&body_path.to_string_lossy())?
    ));

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    cmd.args(["-sS", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd.spawn().map_err(|e| {
        let _ = fs::remove_file(&body_path);
        format!("启动 {curl_bin} 失败：{e}")
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_cfg.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }
    let output = child.wait_with_output().await;
    let _ = fs::remove_file(&body_path);
    let output = output.map_err(|e| format!("等待响应失败：{e}"))?;
    if !output.status.success() {
        return Err(format!(
            "请求失败：{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let parsed: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("解析模型 JSON 失败：{e}"))?;
    if let Some(err) = parsed.get("error") {
        return Err(format!("模型接口返回错误：{err}"));
    }
    let text = if is_anthropic {
        parsed["content"][0]["text"].as_str()
    } else {
        parsed["choices"][0]["message"]["content"].as_str()
    }
    .unwrap_or("")
    .trim()
    .to_owned();
    if text.is_empty() {
        return Err("模型返回内容为空".into());
    }
    Ok(text)
}

pub async fn run_builtin_turn(
    ctx: &CfCardContext,
    profile: PermissionProfile,
    prompt_text: &str,
    builtin_llm: Option<&BuiltinLlmOverride>,
) -> String {
    if let Some(cfg) = builtin_llm.filter(|c| !c.base_url.trim().is_empty() && !c.api_key.trim().is_empty()) {
        let sys = build_cf_system_adaptation(ctx, profile);
        match post_builtin_llm(cfg, &sys, prompt_text).await {
            Ok(reply) => return reply,
            Err(err) => {
                return format!(
                    "内置默认引擎调用外部接口失败（{err}）。你可以在顶部引擎下拉栏一键切换为本机已安装的 Antigravity (agy) / Claude Code / Codex，或在 ⚙ 设置里检查中转地址。"
                );
            }
        }
    }

    let idx = build_cf_json_index(ctx);
    let step_cnt = idx["steps"].as_array().map(|a| a.len()).unwrap_or(0);
    let slot_cnt = idx["slots"].as_array().map(|a| a.len()).unwrap_or(0);
    let trial_cnt = idx["recent_trials"].as_array().map(|a| a.len()).unwrap_or(0);
    let ann_cnt = idx["unresolved_annotations"].as_array().map(|a| a.len()).unwrap_or(0);
    format!(
        "【CF 默认极简引擎 · 离线兜底模式】\n\
         当前已读取卡带「{}」（{} 步 · {} 个插槽 · {} 条近期试跑 · {} 条待处理批注 · 权限：{}）。\n\
         若需要完整自主改代码、真实多轮试跑与看图修 Bug，推荐直接在左上角引擎选择器切换为本机已安装的 **Antigravity (agy)** / **Claude Code** / **Codex**，或在 ⚙ 中为默认引擎填入中转 API Key。",
        ctx.card_title,
        step_cnt,
        slot_cnt,
        trial_cnt,
        ann_cnt,
        profile.display_label()
    )
}

/// 将文本、拾取上下文、未解决批注与本地图片附件打包成标准 ACP prompt 块（或纯文本摘要）。
pub fn build_prompt_blocks(
    req: &SendPromptRequest,
    ctx: &CfCardContext,
    supports_image: bool,
    encode_base64: &dyn Fn(&[u8]) -> String,
) -> (String, Vec<Value>) {
    let mut sections = Vec::new();
    if let Some(picked) = &req.picked_context {
        let label = picked["label"].as_str().unwrap_or("界面元素");
        let kind = picked["type"].as_str().unwrap_or("元素");
        let snippet = picked["json"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| serde_json::to_string_pretty(picked).unwrap_or_default());
        sections.push(format!("【🎯 设计台拾取上下文 · {kind}：{label}】\n```json\n{snippet}\n```"));
    }

    if !req.annotation_ids.is_empty() {
        let matched: Vec<Value> = ctx
            .unresolved_annotations
            .get("items")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|a| {
                        a["id"]
                            .as_str()
                            .is_some_and(|id| req.annotation_ids.iter().any(|wanted| wanted == id))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if !matched.is_empty() {
            sections.push(format!(
                "【📌 附带人类试跑框选批注】\n```json\n{}\n```",
                serde_json::to_string_pretty(&matched).unwrap_or_default()
            ));
        }
    }

    let mut image_blocks: Vec<Value> = Vec::new();
    let mut media_notes: Vec<String> = Vec::new();
    for att in &req.attachments {
        let p = Path::new(&att.path);
        let mime = att.media_type.clone().or_else(|| guess_media_mime(p));
        let label = att.label.as_deref().unwrap_or(&att.path);
        if supports_image {
            if let Some(ref m) = mime {
                if m.starts_with("image/") {
                    if let Ok(bytes) = fs::read(p) {
                        if !bytes.is_empty() && bytes.len() <= MAX_IMAGE_ATTACH_BYTES {
                            image_blocks.push(json!({
                                "type": "image",
                                "data": encode_base64(&bytes),
                                "mimeType": m,
                            }));
                            media_notes.push(format!("- 已原生附带图片 `{label}`（{m}，{} KB）", bytes.len() / 1024));
                            continue;
                        }
                    }
                }
            }
        }
        media_notes.push(format!("- 本地参考素材路径：`{}`（{}）", att.path, label));
    }
    if !media_notes.is_empty() {
        sections.push(format!("【📎 附带参考素材】\n{}", media_notes.join("\n")));
    }

    sections.push(req.text.trim().to_owned());
    let composed_text = sections.join("\n\n");

    let mut blocks = vec![json!({ "type": "text", "text": composed_text })];
    blocks.extend(image_blocks);
    (composed_text, blocks)
}

fn guess_media_mime(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(
        match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "mp4" => "video/mp4",
            "mov" => "video/quicktime",
            _ => return None,
        }
        .to_owned(),
    )
}

// ==================== 原生 `/` 斜杠命令路由、用量查询、账号认证与原生会话枚举 ====================

/// 解析用户输入中的斜杠命令（返回 `(小写命令名不含斜杠, 剩余参数)`）。
pub fn parse_slash_input(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix('/')?;
    if rest.is_empty() {
        return None;
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let name = parts.next()?.trim().to_ascii_lowercase();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return None;
    }
    let arg = parts.next().unwrap_or("").trim().to_owned();
    Some((name, arg))
}

/// 判断该斜杠命令是否应由宿主本地拦截执行（零 LLM Token 消耗，不发给模型瞎回复）。
pub fn is_host_slash_command(name: &str) -> bool {
    matches!(
        name,
        "usage" | "quota" | "sessions" | "resume" | "model" | "mode" | "login" | "logout" | "status" | "clear" | "new" | "help"
    )
}

/// 根据当前驱动声明的能力动态生成宿主侧斜杠命令目录（与 ACP `available_commands_update` 合并展示）。
pub fn host_slash_commands(driver: &DriverProbeStatus, acp_supports_logout: bool) -> Vec<Value> {
    let m = &driver.manifest;
    let has_usage = !m.usage_args.is_empty();
    let has_login = !m.login_args.is_empty();
    let has_logout = !m.logout_args.is_empty() || acp_supports_logout || m.kind == DriverKind::Acp;
    let is_acp = m.kind == DriverKind::Acp;

    vec![
        json!({
            "name": "usage",
            "scope": "host",
            "icon": "📊",
            "description": if has_usage { "查看订阅等级、5小时/周剩余配额与上下文占用（零 Token）" } else { "查看当前会话上下文与驱动用量状态" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "sessions",
            "scope": "host",
            "icon": "🗂",
            "description": "查看本卡带与驱动原生的全部历史会话，支持一键续接",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "model",
            "scope": "host",
            "icon": "🧠",
            "description": if is_acp { "查看并实时切换当前会话模型与思考深度（无需重启）" } else { "查看当前驱动模型配置" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "mode",
            "scope": "host",
            "icon": "🎛",
            "description": if is_acp { "切换执行模式（Default / Accept edits / Plan）" } else { "查看当前权限档位" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "login",
            "scope": "host",
            "icon": "🔐",
            "description": if has_login { format!("唤起 {} 官方账号 OAuth 登入（浏览器认证）", m.name) } else { "查看当前引擎认证方式".to_owned() },
            "takes_arg": false,
            "supported": has_login
        }),
        json!({
            "name": "logout",
            "scope": "host",
            "icon": "🚪",
            "description": if has_logout { format!("登出当前 {} 账号并断开活跃会话", m.name) } else { "当前内置引擎无需登出".to_owned() },
            "takes_arg": false,
            "supported": has_logout
        }),
        json!({
            "name": "status",
            "scope": "host",
            "icon": "🩺",
            "description": "汇总当前驱动、订阅等级、模型、MCP 桥接与上下文窗口状态",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "clear",
            "scope": "host",
            "icon": "✨",
            "description": "开启一条全新干净的代理会话",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "help",
            "scope": "host",
            "icon": "❓",
            "description": "列出当前驱动全部可用的宿主命令与原生 Agent 斜杠命令",
            "takes_arg": false,
            "supported": true
        }),
    ]
}

/// 静默执行驱动的只读工具子命令（如 `agy usage --json`、`agy conversations list`、`claude auth status`、`claude auth logout`）。
pub async fn run_driver_cli_utility(
    driver: &DriverProbeStatus,
    args: &[String],
    cwd: &Path,
    timeout_secs: u64,
) -> Result<(String, Option<Value>), String> {
    if args.is_empty() {
        return Err(format!("驱动 `{}` 未声明该命令参数", driver.manifest.name));
    }
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;

    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let child = cmd
        .spawn()
        .map_err(|e| format!("启动 `{exe}` 失败：{e}"))?;
    let out = tokio::time::timeout(
        Duration::from_secs(timeout_secs.clamp(5, 45)),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| format!("执行 `{} {}` 超时", driver.manifest.executable, args.join(" ")))?
    .map_err(|e| format!("读取命令输出失败：{e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if !out.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            format!("命令退出码 {:?}", out.status.code())
        } else {
            msg
        });
    }
    let parsed_json = serde_json::from_str::<Value>(&stdout).ok();
    Ok((stdout, parsed_json))
}

/// 为需要浏览器 OAuth 交互的 `/login` 弹出干净的原生终端（CF 绝不接触或拦截用户密码与 Cookie）。
pub fn spawn_driver_auth_terminal(
    driver: &DriverProbeStatus,
    args: &[String],
    cwd: &Path,
    spawn_window: bool,
) -> Result<Value, String> {
    if args.is_empty() {
        return Err(format!("驱动 `{}` 未声明交互登录命令", driver.manifest.name));
    }
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;
    let cmd_line = std::iter::once(quote_shell_arg(exe))
        .chain(args.iter().map(|a| quote_shell_arg(a)))
        .collect::<Vec<_>>()
        .join(" ");
    let spec = json!({
        "executable": exe,
        "args": args,
        "cwd": cwd.to_string_lossy(),
        "command_line": cmd_line,
    });
    let mut launched = false;
    let mut launch_error = None;
    if spawn_window {
        match spawn_external_terminal(&spec) {
            Ok(()) => launched = true,
            Err(e) => launch_error = Some(e),
        }
    }
    Ok(json!({
        "launched": launched,
        "launch_error": launch_error,
        "command_line": cmd_line,
        "driver_name": driver.manifest.name,
    }))
}

/// 当尚未建立活跃 ACP 会话时，拉起一次性 ACP 握手并执行原生 `logout` RPC 后安全退出。
pub async fn run_ephemeral_acp_logout(driver: &DriverProbeStatus, cwd: &Path) -> Result<Value, String> {
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;
    let mut cmd = Command::new(exe);
    cmd.args(&driver.manifest.acp_args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd.spawn().map_err(|e| format!("启动 ACP 登出进程失败：{e}"))?;
    let mut stdin = child.stdin.take().ok_or("无法打开 ACP stdin")?;
    let stdout = child.stdout.take().ok_or("无法打开 ACP stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    async fn rpc(
        stdin: &mut ChildStdin,
        lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
        id: u64,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        let mut line = serde_json::to_string(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .map_err(|e| e.to_string())?;
        line.push('\n');
        stdin.write_all(line.as_bytes()).await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
            if rem.is_zero() {
                return Err(format!("ACP `{method}` 超时"));
            }
            let next = tokio::time::timeout(rem, lines.next_line())
                .await
                .map_err(|_| format!("ACP `{method}` 超时"))?
                .map_err(|e| e.to_string())?;
            let Some(raw) = next else {
                return Err("ACP 进程提前退出".into());
            };
            let Ok(v) = serde_json::from_str::<Value>(raw.trim()) else {
                continue;
            };
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(err["message"].as_str().unwrap_or("ACP 返回错误").to_owned());
                }
                return Ok(v.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    let res = async {
        let init = rpc(
            &mut stdin,
            &mut lines,
            1,
            "initialize",
            json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"cf-relay-auth","version":"1.0.0"}}),
        )
        .await?;
        if init["agentCapabilities"]["auth"].get("logout").is_none() {
            return Err("当前 ACP 驱动未声明 auth.logout 能力".into());
        }
        rpc(&mut stdin, &mut lines, 2, "logout", json!({})).await
    }
    .await;

    let _ = child.kill().await;
    let _ = child.wait().await;
    res
}

/// 解析 `agy conversations list` 纯文本表格输出（当未连入活跃 ACP 会话时的只读降级枚举）。
pub fn parse_conversations_list_text(raw: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("Saved conversations:")
            || t.starts_with("ID ")
            || t.starts_with("ID\t")
        {
            continue;
        }
        let cols: Vec<&str> = t.split_whitespace().collect();
        if cols.len() >= 6 && cols[0].len() >= 16 && cols[0].contains('-') {
            let id = cols[0];
            let updated = format!("{} {}", cols[3], cols[4]);
            let status = cols[5];
            let title = if cols.len() > 6 { cols[6..].join(" ") } else { "(untitled)".into() };
            out.push(json!({
                "sessionId": id,
                "title": title,
                "updatedAt": updated,
                "status": status,
                "size": format!("{} {}", cols[1], cols[2]),
            }));
        }
    }
    out
}
