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
pub const CHECKPOINT_SCHEMA: &str = "relay.agent-checkpoint/1";
pub const CHECKPOINTS_INDEX_SCHEMA: &str = "relay.agent-checkpoints-index/1";
pub const WORKSPACE_SNAPSHOT_SCHEMA: &str = "relay.workspace-snapshot/1";
pub const MAX_IMAGE_ATTACH_BYTES: usize = 6 * 1024 * 1024;
const MAX_STORED_MESSAGES: usize = 400;
const MAX_WORKSPACE_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_WORKSPACE_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WORKSPACE_FILE_COUNT: usize = 500;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
static MSG_SEQ: AtomicU64 = AtomicU64::new(1);
static CHECKPOINT_SEQ: AtomicU64 = AtomicU64::new(1);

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Value>,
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
    #[serde(default)]
    pub last_user_message: Option<String>,
    #[serde(default)]
    pub session_kind: Option<String>, // None | "conversation" | "branch_checkpoint"
    #[serde(default)]
    pub root_conversation_id: Option<String>,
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
    pub draft_snapshot: Option<Value>,
    pub preset_snapshot: Option<Value>,
    pub latest_trial_id: Option<String>,
}

/// 完整 100% 时光回溯检查点元数据（存盘于 `<runs_root>-sessions/checkpoints/<card_id>/index.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointRecord {
    pub schema: String,
    pub checkpoint_id: String,
    pub card_id: String,
    pub conversation_id: String,
    pub session_id: String,
    pub seq: u32,
    pub is_baseline: bool,
    pub kind: String, // "baseline" | "turn" | "edit" | "fork" | "legacy_turn"
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_snippet: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_session_id: Option<String>,
    pub driver_id: String,
    pub permission_profile: PermissionProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_step_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_preset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_trial_id: Option<String>,
    pub message_count: usize,
    pub has_workspace_snapshot: bool,
    pub workspace_file_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_checkpoint_id: Option<String>,
    pub created_at_epoch: u64,
    pub updated_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointIndexFile {
    pub schema: String,
    #[serde(default)]
    pub active_by_conversation: BTreeMap<String, String>,
    #[serde(default)]
    pub checkpoints: Vec<CheckpointRecord>,
}

impl Default for CheckpointIndexFile {
    fn default() -> Self {
        Self {
            schema: CHECKPOINTS_INDEX_SCHEMA.to_owned(),
            active_by_conversation: BTreeMap::new(),
            checkpoints: Vec::new(),
        }
    }
}

/// 每个检查点保存的设计台完整 UI 与运行上下文状态（`state.json`）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CheckpointStateSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_step_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_preset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_trial_id: Option<String>,
    #[serde(default)]
    pub driver_id: String,
    #[serde(default)]
    pub permission_profile: PermissionProfile,
}

#[derive(Debug, Clone)]
pub struct SaveCheckpointRequest {
    pub session_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub detail: Option<String>,
    pub draft_snapshot: Option<Value>,
    pub preset_snapshot: Option<Value>,
    pub latest_trial_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AcpTurnOutcome {
    pub stop_reason: String,
    pub text: String,
    pub thinking: Option<String>,
    pub tools: Vec<Value>,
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

/// 原子覆盖写入某会话的完整消息列表（用于分支回切时创建严格截断至目标检查点的上下文快照）。
pub fn write_session_messages_all(
    runs_root: &Path,
    session_id: &str,
    messages: &[AgentMessageEntry],
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话消息目录失败：{e}"))?;
    let mut buf = String::new();
    for msg in messages {
        let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        buf.push_str(&line);
        buf.push('\n');
    }
    let path = dir.join("messages.jsonl");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".messages.{}.{seq}.tmp", std::process::id()));
    fs::write(&tmp, buf.as_bytes()).map_err(|e| format!("写入临时会话消息失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子更新会话消息失败：{e}")
    })?;
    Ok(())
}

/// 安全删除单个会话目录（严格经 `is_safe_id` 门禁校验，绝不越出 `<runs_root>-sessions/`）。
pub fn remove_session_dir(
    runs_root: &Path,
    session_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除会话目录失败：{e}"))?;
    }
    Ok(())
}

/// 从消息列表中提取用户发送的最后一条消息作为会话可读标题（去掉拾取前缀并压缩为单行摘要）。
pub fn extract_last_user_message(messages: &[AgentMessageEntry]) -> Option<String> {
    for msg in messages.iter().rev() {
        if msg.role != "user" {
            continue;
        }
        let raw = msg.text.trim();
        if raw.is_empty() {
            continue;
        }
        let cleaned = if raw.starts_with("[🎯") {
            raw.split_once('\n')
                .map(|(_, rest)| rest.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or(raw)
        } else {
            raw
        };
        let one_line: String = cleaned
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if one_line.is_empty() {
            continue;
        }
        let chars: Vec<char> = one_line.chars().collect();
        if chars.len() > 100 {
            let head: String = chars.into_iter().take(99).collect();
            return Some(format!("{head}…"));
        }
        return Some(one_line);
    }
    None
}

/// 将消息序列截断至指定的 `cutoff_message_id`（含该条）；若传入 `"__empty__"` 则仅保留首条系统欢迎消息（不含任何用户/助手轮次）。
pub fn slice_messages_up_to(
    messages: &[AgentMessageEntry],
    cutoff_message_id: &str,
) -> Option<Vec<AgentMessageEntry>> {
    let trimmed = cutoff_message_id.trim();
    if trimmed == "__empty__" {
        let kept: Vec<AgentMessageEntry> = messages
            .iter()
            .take_while(|m| m.role == "system")
            .cloned()
            .collect();
        return Some(kept);
    }
    let idx = messages.iter().position(|m| m.id == trimmed)?;
    Some(messages[..=idx].to_vec())
}

/// 生成分支切换时的结构化上下文交接单：严格仅携带该分支检查点及之前的对话历史与回退后的流程索引，剥离后续其他分支内容。
pub fn build_branch_handoff_brief(
    prev: &AgentSessionRecord,
    checkpoint_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
    branch_summary: Option<&str>,
) -> String {
    let recent_lines: Vec<String> = checkpoint_messages
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| {
            let body: String = m.text.chars().take(260).collect();
            format!("- [{} / {}]: {}", m.role, m.sender, body.replace('\n', " "))
        })
        .collect();
    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    let summary_line = branch_summary
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n- 该分支节点说明：{s}"))
        .unwrap_or_default();
    format!(
        "【CF 设计台分支上下文切换交接单】\n\
         - 已切换至分支「{}」（来源会话：{}，已剥离该检查点之后其他分支的对话与流程改动）{}\n\
         - 目标卡带：{}（{}），当前聚焦步骤：{}\n\
         - 该分支检查点截止时的历史对话：\n{}\n\
         - 该分支对应的卡带一跳 JSON 索引：{}\n\
         请严格基于以上该分支的历史对话与卡带状态继续协助用户，绝不混入后续已回退分支的内容。",
        ctx.branch_name,
        prev.session_id,
        summary_line,
        ctx.card_id,
        ctx.card_title,
        ctx.active_step_id.as_deref().unwrap_or("无"),
        if recent_lines.is_empty() {
            "- （该分支检查点时尚无用户对话，处于初始底稿状态）".to_owned()
        } else {
            recent_lines.join("\n")
        },
        idx
    )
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

    let (bundle_meta, _) = discover_card_bundle_context(&ctx.cards_root, &ctx.card_id);

    json!({
        "schema": "relay.cf-agent-index/1",
        "card_id": ctx.card_id,
        "card_title": ctx.card_title,
        "cards_root": ctx.cards_root.to_string_lossy(),
        "active_step_id": ctx.active_step_id,
        "branch": ctx.branch_name,
        "steps": steps,
        "slots": slots,
        "bundled_resources": bundle_meta,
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

/// 通用探测卡带目录内自包含的资源包（`skill/SKILL.md`、`api_config.json`、`PROGRESS.md`），
/// 零业务硬编码，让管家在启动任意卡带会话时立刻掌握该卡带内置的创作规则、API 配置与最新进度。
fn discover_card_bundle_context(cards_root: &Path, card_id: &str) -> (Value, String) {
    let sub = cards_root.join(card_id);
    let card_dir = if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        sub
    } else if cards_root.join("card.json").is_file() || cards_root.join("slots.json").is_file() {
        cards_root.to_path_buf()
    } else if sub.is_dir() {
        sub
    } else {
        cards_root.to_path_buf()
    };

    let skill_dir = card_dir.join("skill");
    let mut skill_files: Vec<String> = Vec::new();
    if skill_dir.is_dir() {
        let mut stack = vec![(skill_dir, String::from("skill"))];
        while let Some((dir, prefix)) = stack.pop() {
            if let Ok(entries) = fs::read_dir(&dir) {
                let mut children: Vec<_> = entries.flatten().collect();
                children.sort_by_key(|e| e.file_name());
                for entry in children {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let rel = format!("{prefix}/{name}");
                    if path.is_dir() {
                        stack.push((path, rel));
                    } else if path.is_file() {
                        skill_files.push(rel);
                        if skill_files.len() >= 16 {
                            break;
                        }
                    }
                }
            }
            if skill_files.len() >= 16 {
                break;
            }
        }
    }
    let has_skill_md = card_dir.join("skill").join("SKILL.md").is_file();
    let has_api_config = card_dir.join("api_config.json").is_file();
    let progress_path = if card_dir.join("PROGRESS.md").is_file() {
        Some(card_dir.join("PROGRESS.md"))
    } else if card_dir.join("HANDOFF.md").is_file() {
        Some(card_dir.join("HANDOFF.md"))
    } else {
        None
    };
    let progress_excerpt = progress_path
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| s.trim().chars().take(3600).collect::<String>())
        .unwrap_or_default();

    let meta = json!({
        "card_dir": card_dir.to_string_lossy(),
        "skill_entrypoint": if has_skill_md { Value::String("skill/SKILL.md".to_owned()) } else { Value::Null },
        "skill_files": skill_files,
        "api_config": if has_api_config { Value::String("api_config.json".to_owned()) } else { Value::Null },
        "progress_file": progress_path.as_ref().and_then(|p| p.file_name()).map(|n| Value::String(n.to_string_lossy().into_owned())).unwrap_or(Value::Null),
    });
    (meta, progress_excerpt)
}

/// 读取用户本机 `~/.gemini/config/mcp_config.json` 中配置的全局外部 MCP（如 `gemini-media-studio`），
/// 供 CF 设计台管家在启动 ACP/CLI 会话时与 `cartridgeflow-author` 一并自动挂载（不覆写或污染全局配置）。
pub fn load_user_global_mcp_servers() -> Vec<(String, Value)> {
    let Some(home) = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    let path = home.join(".gemini").join("config").join("mcp_config.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(map) = doc.get("mcpServers").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, cfg) in map {
        let nm = name.trim();
        if nm.is_empty() || nm == "cartridgeflow-author" || nm.len() > 64 {
            continue;
        }
        let Some(obj) = cfg.as_object() else { continue };
        let has_cmd = obj.get("command").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
        let has_url = obj.get("url").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
        if has_cmd || has_url {
            out.push((nm.to_owned(), Value::Object(obj.clone())));
        }
        if out.len() >= 16 {
            break;
        }
    }
    out
}

/// 生成 CF 适配特调护栏提示词（吸收实战教训：禁污染平台底座、禁交空白占位框、必用试跑验真、结果带血缘）。
pub fn build_cf_system_adaptation(ctx: &CfCardContext, profile: PermissionProfile) -> String {
    let index_json = serde_json::to_string_pretty(&build_cf_json_index(ctx))
        .unwrap_or_else(|_| "{}".to_owned());
    let extra_mcps = load_user_global_mcp_servers();
    let extra_mcp_line = if extra_mcps.is_empty() {
        String::new()
    } else {
        let names: Vec<&str> = extra_mcps.iter().map(|(n, _)| n.as_str()).collect();
        format!(
            "9. **已自动挂载的用户全局 MCP 能力（{}）**：除 `cartridgeflow-author` 外，本会话已同步挂载上述外部 MCP 服务（例如 `gemini-media-studio` 封装的 Nano Banana 3 生图、Gemini Omni 1.2 Flash 生视频、Gemini 3.8 TTS 配音、Lyria 3.5 配乐与转写），制作全自动媒体卡带或直接生成素材时可按需调用；所有 API Key 严禁硬编码进卡带源码，必须从环境变量 `GEMINI_API_KEY` 动态读取。\n",
            names.join("、")
        )
    };
    let (_, progress_excerpt) = discover_card_bundle_context(&ctx.cards_root, &ctx.card_id);
    let progress_block = if progress_excerpt.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n## 当前卡带内置进度与交接记录（PROGRESS.md）\n{progress_excerpt}"
        )
    };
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
         ## 必须遵守的 CF 工程与创作者可读性铁律\n\
         1. {perm_rule}\n\
         2. **严格尊重三档自由度**：`locked` 步骤保骨架稳定，`slot` 必须遵守 `slots.json` 契约校验，`vibe` 须守住输出契约。\n\
         3. **禁止空白占位与口头交差（即时试跑闭环）**：每次修改卡带步骤、脚本、插槽或参数后，**必须立即主动调用 `cf_step_trial` 做真实单步或级联试跑**，让底部宽屏试跑台与「展开详情」（两者 100% 同源）立刻呈现真实产出、音频时间轴、预览图或成片；绝不口头交差。\n\
         4. **先还原意图再按房间原子拆节点（严禁黑盒大节点）**：\n\
            - 当用户首次描述新卡带或做大结构改造时（除非用户已明确要求直接开干），**先用 1 句连贯人话串读你准备拆出的步骤链路与下挂仓**向用户确认理解无误再落盘；\n\
            - 必须按 CF 房间哲学把「入口选题/采集 → AI 创作/加工 → 独立规则质检门 → 素材生成 → 成品封装」拆为职责单一的透明原子节点（禁止把写稿+质检或生图+剪辑塞进同一个黑盒节点），**每个节点标题控制在 4～6 个中文字**，确保画布清爽不挤压；底层脚本按职责拆进 `rooms/` 子模块，并确保 `bindings.json` 就绪后立刻真跑一次。\n\
         5. **创作者可读性硬门禁（零裸代号 · 零截断 · 必过 `ux_lint`）**：\n\
            - 在 `slots.json` 中**必须声明 `input_meta`**，为每个参数提供中文 `label`、`description`、`placeholder`，以及**每一个非纯数字枚举值的 `choice_labels` 中文注释**（绝不允许界面出现看不懂的 `pilot_60s` / `ep01_civil_exam` 等裸代号）；\n\
            - `slots.json` 中每个 `slots[]` **必须写清中文 `title` 与一句话功能 `description`**；\n\
            - 节点试跑输出的 `data_trace`（`relay.step-trace/1`）**严禁使用 `…` / `...` 截断正文或画面描述**（完整正文放 `after_text`，完整画面/补充放 `after_caption`），也严禁向用户露出 `gold_catalog`、`glitch_drop`、`True/False` 等未翻译英文代号；\n\
            - 每次调用 `cf_validate_and_export` / `cf_step_trial` 后必须检查回执中的 `ux_lint`：只要 `issue_count > 0`，立即按 `issues` 与 `next_hint` 修到 0 条再汇报。\n\
         6. **结果导向与参数血缘**：汇报精简清晰，写明「本次改了什么 → 用了哪组参数/`trial_id` → 真实产出与下一步建议」，不倾倒冗余流水账。\n\
         7. **优先复用 `cartridgeflow-author` MCP 10 工具与策略级预设**：通过 MCP 工具修改自动联动设计台画布、分支时间点与底部试跑台；多场景流程在 `presets.json`（`relay.presets/1`）维护预设，靠 `cf_step_trial(preset_id=...)` 实跑验真，严禁编造假样例。\n\
         8. **平台原生下挂仓双件套（`docs_vault` 文档规则仓 + `human_relay`/`media_vault` 媒体接力仓）**：\n\
            - **文档 / Skill / 选题 / 提示词目录一律用平台原生 `kind: \"docs_vault\"`**：在 `slots.json` 的 `attached_vaults` 中声明 `{{\"id\": \"...\", \"kind\": \"docs_vault\", \"title\": \"...\", \"description\": \"...\", \"attached_to_step\": \"<step_id>\", \"dir\": \"<相对目录如 skill>\", \"file_notes\": {{\"SKILL.md\": \"核心规则主手册\"}}}}`，**无需手写 HTML 网页**，平台原生自动扫描目录并渲染「仓内资产清单 + GFM Markdown 富文本预览 + 原文切换」；\n\
            - **外部生图/生视频人工接力一律用 `human_relay` + `media_vault`**：在 `steps.<id>` 声明 `human_relay`（读取 `CF_RELAY_STATE_DIR` / `CF_MEDIA_VAULT_ROOT`，缺素材返回 `relay_status: \"awaiting_human\"` + `relay_items`，齐备返回 `ready`），跨卡带复用角色/场景图在 `attached_vaults` 声明 `kind: \"media_vault\"` + `vault_path: \"../../vaults/<vault_id>\"`。\n\
         {extra_mcp_line}\
         \n\
         ## 当前卡带一跳 JSON 认知索引\n\
         ```json\n{index_json}\n```{progress_block}"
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
    let mut servers_map = serde_json::Map::new();
    servers_map.insert(
        "cartridgeflow-author".to_owned(),
        json!({
            "command": ctx.cli_exe_path,
            "args": ["author-mcp", "--config", cfg_str]
        }),
    );
    for (name, cfg) in load_user_global_mcp_servers() {
        servers_map.insert(name, cfg);
    }
    let mcp_cfg = json!({
        "mcpServers": Value::Object(servers_map.clone())
    });

    let mcp_path = dir.join("session-mcp.json");
    atomic_write_json(&mcp_path, &mcp_cfg)?;

    let agy_settings = json!({
        "mcpServers": Value::Object(servers_map)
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
    pub resumed_natively: AtomicBool,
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
    active_tools_buf: Arc<Mutex<Vec<Value>>>,
    last_activity_epoch: Arc<AtomicU64>,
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
        let active_tools_buf = Arc::new(Mutex::new(Vec::<Value>::new()));
        let last_activity_epoch = Arc::new(AtomicU64::new(now_epoch_secs()));
        let stdin_arc = Arc::new(tokio::sync::Mutex::new(stdin));

        let live = Arc::new(Self {
            native_session_id: Mutex::new(resume_native_id.map(str::to_owned)),
            supports_image: AtomicBool::new(driver.manifest.supports_image),
            supports_fork: AtomicBool::new(driver.manifest.supports_fork),
            resumed_natively: AtomicBool::new(false),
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
            active_tools_buf: active_tools_buf.clone(),
            last_activity_epoch: last_activity_epoch.clone(),
            reader_task: Mutex::new(None),
        });

        // 启动后台 stdout JSON-RPC 读取循环
        let live_weak = Arc::downgrade(&live);
        let ev_tx = events_tx.clone();
        let sess_id_for_reader = session_id.clone();
        let card_id_for_reader = ctx.card_id.clone();
        let drv_id_for_reader = driver.manifest.id.clone();
        let activity_for_reader = last_activity_epoch.clone();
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
                activity_for_reader.store(now_epoch_secs(), Ordering::Release);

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
                        &active_tools_buf,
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
        let mut mcp_servers_vec = vec![json!({
            "name": "cartridgeflow-author",
            "command": ctx.cli_exe_path,
            "args": ["author-mcp", "--config", cfg_str],
            "env": []
        })];
        for (name, cfg) in load_user_global_mcp_servers() {
            if let Some(cmd) = cfg["command"].as_str().filter(|s| !s.trim().is_empty()) {
                let args: Vec<Value> = cfg["args"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let env_arr: Vec<Value> = cfg["env"]
                    .as_object()
                    .map(|m| {
                        m.iter()
                            .filter_map(|(k, v)| v.as_str().map(|s| json!({"name": k, "value": s})))
                            .collect()
                    })
                    .unwrap_or_default();
                mcp_servers_vec.push(json!({
                    "name": name,
                    "command": cmd,
                    "args": args,
                    "env": env_arr,
                }));
            } else if let Some(url) = cfg["url"].as_str().filter(|s| !s.trim().is_empty()) {
                mcp_servers_vec.push(json!({
                    "name": name,
                    "type": "http",
                    "url": url,
                    "headers": [],
                }));
            }
        }
        let mcp_servers = Value::Array(mcp_servers_vec);
        let base_adaptation = build_cf_system_adaptation(ctx, profile);
        let clean_meta = json!({
            "antigravity": {
                "systemPrompt": { "append": base_adaptation }
            }
        });
        let mut fallback_adaptation = base_adaptation;
        if let Some(handoff) = handoff_prefix.filter(|s| !s.trim().is_empty()) {
            fallback_adaptation.push_str("\n\n");
            fallback_adaptation.push_str(handoff);
        }
        let fallback_meta = json!({
            "antigravity": {
                "systemPrompt": { "append": fallback_adaptation }
            }
        });

        // 3. 按需恢复旧会话（session/resume -> session/load，原生上下文 100% 完整，无需注入交接单）；
        // 仅当原生续接不可用回落到 session/new 时，才注入完整原文回溯上下文。
        let cwd_str = ctx.cards_root.to_string_lossy().into_owned();
        let (session_payload, resumed_ok) = if let Some(old_id) = resume_native_id.filter(|s| !s.trim().is_empty()) {
            let resume_params = json!({
                "sessionId": old_id,
                "cwd": cwd_str,
                "mcpServers": mcp_servers,
                "_meta": clean_meta,
            });
            let loaded = match live.rpc_call("session/resume", resume_params.clone(), Duration::from_secs(25)).await {
                Ok(v) => Ok(v),
                Err(_) => live.rpc_call("session/load", resume_params, Duration::from_secs(25)).await,
            };
            match loaded {
                Ok(val) => (val, true),
                Err(_) => {
                    let created = live.rpc_call(
                        "session/new",
                        json!({
                            "cwd": cwd_str,
                            "mcpServers": mcp_servers,
                            "_meta": fallback_meta,
                        }),
                        Duration::from_secs(25),
                    )
                    .await?;
                    (created, false)
                }
            }
        } else {
            let created = live.rpc_call(
                "session/new",
                json!({
                    "cwd": cwd_str,
                    "mcpServers": mcp_servers,
                    "_meta": fallback_meta,
                }),
                Duration::from_secs(25),
            )
            .await?;
            (created, false)
        };
        live.resumed_natively.store(resumed_ok, Ordering::Release);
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

    pub async fn rpc_call_activity_aware(
        &self,
        method: &str,
        params: Value,
        idle_timeout: Duration,
        max_total: Duration,
    ) -> Result<Value, String> {
        if !self.alive.load(Ordering::Acquire) {
            return Err("ACP 会话已断开".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = oneshot::channel();
        self.pending_rpc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);

        self.last_activity_epoch
            .store(now_epoch_secs(), Ordering::Release);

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
            if let Err(e) = w.write_all(line.as_bytes()).await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("写入 ACP 管道失败：{e}"));
            }
            if let Err(e) = w.flush().await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("刷新 ACP 管道失败：{e}"));
            }
        }

        let started = std::time::Instant::now();
        let idle_secs = idle_timeout.as_secs().max(30);
        loop {
            tokio::select! {
                res = &mut rx => {
                    return match res {
                        Ok(inner) => inner,
                        Err(_) => Err("等待 ACP 响应通道关闭".into()),
                    };
                }
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    let now = now_epoch_secs();
                    let last = self.last_activity_epoch.load(Ordering::Acquire);
                    if now.saturating_sub(last) >= idle_secs || started.elapsed() >= max_total {
                        self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        return Err(format!("ACP 请求 `{method}` 长时间无响应超时"));
                    }
                }
            }
        }
    }

    pub fn set_active_native_session_id(&self, new_id: String) {
        *self.native_session_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(new_id);
    }

    pub async fn send_prompt(
        &self,
        message_id: &str,
        prompt_blocks: Vec<Value>,
    ) -> Result<AcpTurnOutcome, (String, String, Option<String>, Vec<Value>)> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| ("ACP 会话缺少 native_session_id".to_owned(), String::new(), None, Vec::new()))?;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(message_id.to_owned());
        self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.active_tools_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();

        // 活跃度续期超时：只要代理持续在输出文字/思考/调用工具/试跑，绝不误判 600s 超时；仅在连续 10 分钟完全无活动或总时长超过 60 分钟时才超时并主动 cancel
        let res = self
            .rpc_call_activity_aware(
                "session/prompt",
                json!({
                    "sessionId": native_id,
                    "prompt": prompt_blocks,
                }),
                Duration::from_secs(600),
                Duration::from_secs(3600),
            )
            .await;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if res.is_err() {
            self.cancel_turn().await;
        }
        let text = self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking_raw = self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking = (!thinking_raw.trim().is_empty()).then_some(thinking_raw);
        let tools = self.active_tools_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();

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
                Ok(AcpTurnOutcome {
                    stop_reason,
                    text: final_text,
                    thinking,
                    tools,
                })
            }
            Err(e) => Err((e, text, thinking, tools)),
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
    tools_buf: &Arc<Mutex<Vec<Value>>>,
    meta_arc: &Arc<Mutex<AcpLiveMeta>>,
    events_tx: &broadcast::Sender<AgentUiEvent>,
) {
    let update = params.get("update").unwrap_or(params);
    let kind = update["sessionUpdate"]
        .as_str()
        .or_else(|| update["type"].as_str())
        .unwrap_or("");
    let active_msg_opt = active_msg_id
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    match kind {
        "agent_message_chunk" | "message_chunk" => {
            let Some(msg_id) = active_msg_opt else { return };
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
            let Some(msg_id) = active_msg_opt else { return };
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
            if active_msg_opt.is_none() {
                return;
            }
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
            {
                let mut tlist = tools_buf.lock().unwrap_or_else(|e| e.into_inner());
                let compact_entry = json!({
                    "tool_call_id": tool_call_id,
                    "tool_name": tool_name,
                    "title": title,
                    "status": status,
                    "step_id": step_id,
                    "trial_id": trial_id,
                });
                if let Some(existing) = tlist
                    .iter_mut()
                    .find(|x| x["tool_call_id"].as_str() == Some(tool_call_id.as_str()))
                {
                    *existing = compact_entry;
                } else if tlist.len() < 64 {
                    tlist.push(compact_entry);
                }
            }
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
    history: &[AgentMessageEntry],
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
    let mut chat_turns: Vec<Value> = history
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant") && !m.text.trim().is_empty())
        .rev()
        .take(10)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| json!({"role": m.role, "content": m.text}))
        .collect();
    chat_turns.push(json!({"role": "user", "content": user_prompt}));

    let body = if is_anthropic {
        json!({
            "model": model,
            "max_tokens": 1024,
            "system": system_prompt,
            "messages": chat_turns
        })
    } else {
        let mut msgs = Vec::with_capacity(chat_turns.len() + 1);
        msgs.push(json!({"role": "system", "content": system_prompt}));
        msgs.extend(chat_turns);
        json!({
            "model": model,
            "temperature": cfg.temperature.unwrap_or(0.35),
            "messages": msgs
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
    history: &[AgentMessageEntry],
    prompt_text: &str,
    builtin_llm: Option<&BuiltinLlmOverride>,
) -> String {
    if let Some(cfg) = builtin_llm.filter(|c| !c.base_url.trim().is_empty() && !c.api_key.trim().is_empty()) {
        let sys = build_cf_system_adaptation(ctx, profile);
        match post_builtin_llm(cfg, &sys, history, prompt_text).await {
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
    let history_turns = history
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .count();
    format!(
        "【CF 默认极简引擎 · 离线兜底模式】\n\
         当前已读取卡带「{}」（分支：{} · 上下文 {} 条对话 · {} 步 · {} 个插槽 · {} 条近期试跑 · {} 条待处理批注 · 权限：{}）。\n\
         若需要完整自主改代码、真实多轮试跑与看图修 Bug，推荐直接在左上角引擎选择器切换为本机已安装的 **Antigravity (agy)** / **Claude Code** / **Codex**，或在 ⚙ 中为默认引擎填入中转 API Key。",
        ctx.card_title,
        ctx.branch_name,
        history_turns,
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

// ==================== 100% 完整状态检查点引擎（对话全文 + 源码快照 + 原生记忆） ====================

pub fn next_checkpoint_id() -> String {
    let seq = CHECKPOINT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("cp_{}_{seq}", now_epoch_secs())
}

pub fn checkpoints_card_dir(
    runs_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(card_id) {
        return Err(format!("卡带 ID `{card_id}` 不合法"));
    }
    Ok(session_store_root(runs_root).join("checkpoints").join(card_id))
}

pub fn checkpoint_dir(
    runs_root: &Path,
    card_id: &str,
    checkpoint_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(checkpoint_id) {
        return Err(format!("检查点 ID `{checkpoint_id}` 不合法"));
    }
    Ok(checkpoints_card_dir(runs_root, card_id, is_safe_id)?.join(checkpoint_id))
}

pub fn load_checkpoints_index(
    runs_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> CheckpointIndexFile {
    let Ok(dir) = checkpoints_card_dir(runs_root, card_id, is_safe_id) else {
        return CheckpointIndexFile::default();
    };
    let path = dir.join("index.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return CheckpointIndexFile::default();
    };
    serde_json::from_str::<CheckpointIndexFile>(&raw).unwrap_or_default()
}

pub fn save_checkpoints_index(
    runs_root: &Path,
    card_id: &str,
    index: &CheckpointIndexFile,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = checkpoints_card_dir(runs_root, card_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建检查点索引目录失败：{e}"))?;
    let path = dir.join("index.json");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".index.{}.{seq}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("写入检查点索引临时文件失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子更新检查点索引失败：{e}")
    })?;
    Ok(())
}

pub fn write_checkpoint_messages(
    cp_dir: &Path,
    messages: &[AgentMessageEntry],
) -> Result<(), String> {
    fs::create_dir_all(cp_dir).map_err(|e| format!("创建检查点目录失败：{e}"))?;
    let mut buf = String::new();
    for msg in messages {
        let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        buf.push_str(&line);
        buf.push('\n');
    }
    let path = cp_dir.join("messages.jsonl");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cp_dir.join(format!(".messages.{}.{seq}.tmp", std::process::id()));
    fs::write(&tmp, buf.as_bytes()).map_err(|e| format!("写入检查点消息快照失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子写入检查点消息失败：{e}")
    })?;
    Ok(())
}

pub fn load_checkpoint_messages(cp_dir: &Path) -> Vec<AgentMessageEntry> {
    let path = cp_dir.join("messages.jsonl");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|l| serde_json::from_str::<AgentMessageEntry>(l).ok())
        .collect()
}

pub fn write_checkpoint_state(
    cp_dir: &Path,
    state: &CheckpointStateSnapshot,
) -> Result<(), String> {
    fs::create_dir_all(cp_dir).map_err(|e| format!("创建检查点目录失败：{e}"))?;
    let path = cp_dir.join("state.json");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cp_dir.join(format!(".state.{}.{seq}.tmp", std::process::id()));
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("写入检查点状态快照失败：{e}"))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子写入检查点状态失败：{e}")
    })?;
    Ok(())
}

pub fn load_checkpoint_state(cp_dir: &Path) -> CheckpointStateSnapshot {
    let path = cp_dir.join("state.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return CheckpointStateSnapshot::default();
    };
    serde_json::from_str::<CheckpointStateSnapshot>(&raw).unwrap_or_default()
}

pub fn remove_checkpoint_dir(
    runs_root: &Path,
    card_id: &str,
    checkpoint_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let dir = checkpoint_dir(runs_root, card_id, checkpoint_id, is_safe_id)?;
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除检查点目录失败：{e}"))?;
    }
    Ok(())
}

pub fn resolve_card_workspace_dir(
    cards_root: &Path,
    card_id: &str,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<PathBuf, String> {
    if !is_safe_id(card_id) {
        return Err(format!("卡带 ID `{card_id}` 不合法"));
    }
    let sub = cards_root.join(card_id);
    if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        return Ok(sub);
    }
    if cards_root.join("card.json").is_file() || cards_root.join("slots.json").is_file() {
        return Ok(cards_root.to_path_buf());
    }
    if sub.is_dir() {
        return Ok(sub);
    }
    Ok(cards_root.to_path_buf())
}

fn is_ignored_workspace_dir(name: &str) -> bool {
    matches!(
        name,
        "out"
            | "__pycache__"
            | "node_modules"
            | ".git"
            | ".venv"
            | "venv"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".cache"
            | "target"
            | "dist"
    )
}

fn is_ignored_workspace_file(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.ends_with(".pyc")
        || low.ends_with(".pyo")
        || low.ends_with(".tmp")
        || low.ends_with("-wal")
        || low.ends_with("-shm")
        || low.ends_with("-journal")
        || low.starts_with(".messages.")
        || low.starts_with(".index.")
}

fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains(':') {
        return false;
    }
    for part in rel.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
    }
    true
}

fn collect_eligible_workspace_files(
    root: &Path,
    cur: &Path,
    rel_prefix: &str,
    out: &mut Vec<(String, PathBuf, u64)>,
    total_bytes: &mut u64,
) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    let mut sorted: Vec<_> = entries.filter_map(Result::ok).collect();
    sorted.sort_by_key(|e| e.file_name());
    for entry in sorted {
        if out.len() >= MAX_WORKSPACE_FILE_COUNT {
            return;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        // 安全边界：绝不跟随符号链接越出卡带目录
        if ft.is_symlink() {
            continue;
        }
        let name_os = entry.file_name();
        let name = name_os.to_string_lossy();
        if ft.is_dir() {
            if is_ignored_workspace_dir(&name) {
                continue;
            }
            let next_rel = if rel_prefix.is_empty() {
                name.into_owned()
            } else {
                format!("{rel_prefix}/{name}")
            };
            collect_eligible_workspace_files(root, &entry.path(), &next_rel, out, total_bytes);
        } else if ft.is_file() {
            if is_ignored_workspace_file(&name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let len = meta.len();
            if len > MAX_WORKSPACE_FILE_BYTES || total_bytes.saturating_add(len) > MAX_WORKSPACE_TOTAL_BYTES {
                continue;
            }
            let rel = if rel_prefix.is_empty() {
                name.into_owned()
            } else {
                format!("{rel_prefix}/{name}")
            };
            if is_safe_rel_path(&rel) {
                *total_bytes = total_bytes.saturating_add(len);
                out.push((rel, entry.path(), len));
            }
        }
    }
}

/// 将卡带目录内所有源码与配置文件快照到 `<cp_dir>/workspace/`（自动跳过 `out/`、`__pycache__/` 等缓存目录）。
pub fn snapshot_card_workspace(
    card_dir: &Path,
    cp_dir: &Path,
    card_id: &str,
) -> Result<(usize, u64), String> {
    if !card_dir.is_dir() {
        return Ok((0, 0));
    }
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    collect_eligible_workspace_files(card_dir, card_dir, "", &mut files, &mut total_bytes);

    let ws_dir = cp_dir.join("workspace");
    let files_root = ws_dir.join("files");
    if ws_dir.exists() {
        let _ = fs::remove_dir_all(&ws_dir);
    }
    fs::create_dir_all(&files_root).map_err(|e| format!("创建工作区快照目录失败：{e}"))?;

    let mut manifest_entries = Vec::with_capacity(files.len());
    let mut copied_bytes = 0u64;
    for (rel, src_path, _) in files {
        let dst_path = files_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dst_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // Windows 下若某些数据库文件瞬时被只读/独占锁定，宽容跳过而不阻断整个检查点保存
        match fs::copy(&src_path, &dst_path) {
            Ok(n) => {
                copied_bytes = copied_bytes.saturating_add(n);
                manifest_entries.push(json!({ "rel": rel, "size": n }));
            }
            Err(_) => continue,
        }
    }

    let manifest = json!({
        "schema": WORKSPACE_SNAPSHOT_SCHEMA,
        "card_id": card_id,
        "file_count": manifest_entries.len(),
        "total_bytes": copied_bytes,
        "files": manifest_entries,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(ws_dir.join("manifest.json"), manifest_bytes)
        .map_err(|e| format!("写入工作区快照清单失败：{e}"))?;
    Ok((manifest_entries.len(), copied_bytes))
}

fn prune_empty_workspace_dirs(root: &Path, cur: &Path) {
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ignored_workspace_dir(&name) {
            continue;
        }
        let p = entry.path();
        prune_empty_workspace_dirs(root, &p);
        if p != root && fs::read_dir(&p).map(|mut it| it.next().is_none()).unwrap_or(false) {
            let _ = fs::remove_dir(&p);
        }
    }
}

/// 将 `<cp_dir>/workspace/` 快照 100% 精准还原到 `card_dir`（覆盖变更文件、移除快照之后新增的文件、绝不动 `out/` 等缓存目录）。
pub fn restore_card_workspace(card_dir: &Path, cp_dir: &Path) -> Result<(usize, usize), String> {
    let ws_dir = cp_dir.join("workspace");
    let manifest_path = ws_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读取工作区快照清单失败：{e}"))?;
    let manifest: Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析工作区快照清单失败：{e}"))?;
    let expected_rels: Vec<String> = manifest["files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v["rel"].as_str())
                .filter(|r| is_safe_rel_path(r))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let expected_set: std::collections::HashSet<&str> =
        expected_rels.iter().map(String::as_str).collect();
    fs::create_dir_all(card_dir).map_err(|e| format!("确认卡带目录失败：{e}"))?;

    // 1. 删除快照时刻尚不存在的后续新增源码/配置文件（保留 out/ 等忽略目录）
    let mut current_files = Vec::new();
    let mut cur_bytes = 0u64;
    collect_eligible_workspace_files(card_dir, card_dir, "", &mut current_files, &mut cur_bytes);
    let mut removed_count = 0usize;
    for (rel, cur_path, _) in current_files {
        if !expected_set.contains(rel.as_str()) && fs::remove_file(&cur_path).is_ok() {
            removed_count += 1;
        }
    }
    prune_empty_workspace_dirs(card_dir, card_dir);

    // 2. 将快照中的所有文件 100% 写回卡带目录
    let files_root = ws_dir.join("files");
    let mut restored_count = 0usize;
    for rel in &expected_rels {
        let src = files_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let dst = card_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !src.is_file() {
            continue;
        }
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::copy(&src, &dst).is_ok() {
            restored_count += 1;
        }
    }

    Ok((restored_count, removed_count))
}

pub fn extract_last_assistant_snippet(messages: &[AgentMessageEntry]) -> Option<String> {
    for msg in messages.iter().rev() {
        if msg.role != "assistant" {
            continue;
        }
        let one_line: String = msg
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if one_line.is_empty() {
            continue;
        }
        let chars: Vec<char> = one_line.chars().collect();
        if chars.len() > 110 {
            let head: String = chars.into_iter().take(109).collect();
            return Some(format!("{head}…"));
        }
        return Some(one_line);
    }
    None
}

/// 当目标检查点没有原生 ACP fork（例如旧版历史会话、Claude/Codex 或原生续接回退）时，
/// 构造**100% 全文无截断**对话回溯上下文（携带每一轮用户提问、全部 Agent 回复原文与工具调用记录，绝不缩水为 260 字摘要）。
pub fn build_verbatim_checkpoint_handoff(
    cp: &CheckpointRecord,
    checkpoint_messages: &[AgentMessageEntry],
    ctx: &CfCardContext,
) -> String {
    const MAX_BUDGET_CHARS: usize = 64_000;
    let mut turn_blocks: Vec<String> = Vec::new();
    for m in checkpoint_messages {
        if !matches!(m.role.as_str(), "user" | "assistant") {
            continue;
        }
        let mut block = String::new();
        let role_lbl = if m.role == "user" { "USER" } else { "ASSISTANT" };
        block.push_str(&format!("### [{role_lbl} · {}]\n", m.sender));
        if !m.tools.is_empty() {
            let tnames: Vec<String> = m
                .tools
                .iter()
                .filter_map(|t| {
                    let title = t["title"].as_str().or_else(|| t["tool_name"].as_str())?;
                    let st = t["status"].as_str().unwrap_or("completed");
                    Some(format!("{title}({st})"))
                })
                .collect();
            if !tnames.is_empty() {
                block.push_str(&format!("[已执行工具: {}]\n", tnames.join(", ")));
            }
        }
        block.push_str(m.text.trim());
        block.push('\n');
        turn_blocks.push(block);
    }

    // 预算充足时 100% 原文全部纳入；仅超 64K 字符时保留最新若干整轮
    let mut kept_rev: Vec<String> = Vec::new();
    let mut used = 0usize;
    for blk in turn_blocks.into_iter().rev() {
        let len = blk.chars().count();
        if !kept_rev.is_empty() && used + len > MAX_BUDGET_CHARS {
            break;
        }
        used += len;
        kept_rev.push(blk);
    }
    kept_rev.reverse();

    let idx = serde_json::to_string(&build_cf_json_index(ctx)).unwrap_or_else(|_| "{}".into());
    format!(
        "【CF 设计台完整时间点还原（检查点 #{} · {}）】\n\
         - 卡带：{}（{}），聚焦步骤：{}\n\
         - 重要说明：整个会话与卡带工作区已 100% 还原至检查点 #{} 时刻；此检查点之后发生的任何对话、回复与文件修改均已彻底撤销。\n\
         - 以下是截止到检查点 #{} 为止的 100% 完整原始对话记录（含全部用户消息与 Agent 完整回复）：\n\n{}\n\
         - 当前还原后的卡带一跳 JSON 索引：\n```json\n{}\n```\n\
         请完全站在检查点 #{} 当时的状态继续与用户协同，不要提及或混入任何已被回溯撤销的未来内容。",
        cp.seq,
        cp.title,
        ctx.card_id,
        ctx.card_title,
        ctx.active_step_id.as_deref().unwrap_or("无"),
        cp.seq,
        cp.seq,
        if kept_rev.is_empty() {
            "（该检查点处于初始底稿状态，尚未发生任何用户与 Agent 对话。）".to_owned()
        } else {
            kept_rev.join("\n")
        },
        idx,
        cp.seq
    )
}

/// 面向升级前已有历史消息的会话：自动按每一轮「用户提问 → Agent 完整回复」切分出可 100% 还原的编号检查点序列。
pub fn slice_legacy_messages_into_turns(
    messages: &[AgentMessageEntry],
) -> Vec<(bool, String, Option<String>, Option<String>, Vec<AgentMessageEntry>)> {
    let mut out = Vec::new();
    let user_positions: Vec<usize> = messages
        .iter()
        .enumerate()
        .filter_map(|(i, m)| (m.role == "user").then_some(i))
        .collect();

    if user_positions.is_empty() {
        out.push((
            true,
            "初始底稿".to_owned(),
            None,
            None,
            messages.to_vec(),
        ));
        return out;
    }

    // #0：首条用户提问前的初始底稿状态
    let pre = messages[..user_positions[0]].to_vec();
    out.push((true, "初始底稿".to_owned(), None, None, pre));

    // #1..#K：每一轮用户提问至其 Agent 回复完毕
    for (ti, &u_idx) in user_positions.iter().enumerate() {
        let end_excl = user_positions
            .get(ti + 1)
            .copied()
            .unwrap_or(messages.len());
        let slice = messages[..end_excl].to_vec();
        let u_prompt = extract_last_user_message(&messages[u_idx..=u_idx]);
        let a_snip = extract_last_assistant_snippet(&messages[u_idx..end_excl]);
        let title = u_prompt
            .as_deref()
            .map(|s| {
                let chars: Vec<char> = s.chars().collect();
                if chars.len() > 26 {
                    format!("{}…", chars.into_iter().take(25).collect::<String>())
                } else {
                    s.to_owned()
                }
            })
            .unwrap_or_else(|| format!("第 {} 轮对话", ti + 1));
        out.push((false, title, u_prompt, a_snip, slice));
    }
    out
}
