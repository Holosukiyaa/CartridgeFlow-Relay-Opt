//! C3e 代理驱动与会话宿主 · 公共常量、数据模型、事件协议与基础原语。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const DRIVER_SCHEMA: &str = "relay.agent-driver/1";
pub const SESSION_SCHEMA: &str = "relay.agent-session/1";
pub const CHECKPOINT_SCHEMA: &str = "relay.agent-checkpoint/1";
pub const CHECKPOINTS_INDEX_SCHEMA: &str = "relay.agent-checkpoints-index/1";
pub const WORKSPACE_SNAPSHOT_SCHEMA: &str = "relay.workspace-snapshot/1";
pub const MAX_IMAGE_ATTACH_BYTES: usize = 6 * 1024 * 1024;

pub(super) static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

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

pub(super) fn atomic_write_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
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
