//! R4d 实例管家与总控调度 AI · 核心实现（纯内部实现，不直接引用其他房间，零业务关键词写死）。
//! 落实意图 I-021 / I-022 / I-026 ~ I-030 / I-034 / I-036：
//! - 双层隔离架构：
//!   1) 单实例专属管家：仅读当前实例的脱敏公开契约、公开日志与本实例独立对话流（物理隔绝卡带源码/私有提示词/本机密钥/其他实例记忆）
//!   2) 运行台总控调度 AI：仅聚合跨实例脱敏公开状态摘要（绝不读取任何单实例 memory.json 或私密对话），负责全局巡检、新建实例提案与写操作路由
//! - 100% 契约驱动：基于作者声明的 `PublicInputSpec`（key / label / choices / default / max_chars）与策略上下界动态解析和校验
//! - 宿主硬权限闸门 + 操作确认卡片：读操作直出；高风险/结构性操作默认生成待确认卡片并在确认瞬间二次复验；支持可选全部变更先确认
//! - 值班诊断简报（OnDutyBriefing）：失败重试耗尽 / unknown / 漏跑超阈值自动生成结构化中文简报，复用给 UI 置顶提示与 B6 邮件通知

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// 卡带对外公开表单字段契约（严格仅含公开展示与校验元信息，不含源码、步骤、工具或私钥）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicInputSpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default = "default_max_chars")]
    pub max_chars: usize,
}

fn default_max_chars() -> usize {
    120
}

fn default_min_interval_secs() -> u64 {
    5
}

fn default_max_interval_secs() -> u64 {
    86_400 * 30
}

/// 管家值班诊断简报里的快捷操作建议。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefingQuickAction {
    pub label: String,
    pub prompt: String,
    #[serde(default)]
    pub style: String,
}

/// 失败重试耗尽 / unknown / 漏跑超阈值时自动生成的结构化值班诊断简报。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnDutyBriefing {
    pub briefing_id: String,
    pub generated_at_epoch: u64,
    pub instance_id: String,
    pub instance_name: String,
    pub card_id: String,
    /// `round_failed` | `round_unknown` | `missed_threshold`
    pub trigger_event: String,
    pub severity: String,
    pub error_code: String,
    pub attempts_used: u32,
    pub summary: String,
    pub recommended_action: String,
    pub fallback_boundary_note: String,
    pub can_auto_recover: bool,
    #[serde(default)]
    pub suggested_quick_actions: Vec<BriefingQuickAction>,
    #[serde(default)]
    pub acknowledged: bool,
}

impl OnDutyBriefing {
    /// 生成供 B6 QQ 邮箱通知与日志直接复用的纯文本值班简报段落。
    pub fn format_email_block(&self) -> String {
        let retry_line = if self.trigger_event == "missed_threshold" {
            format!("触发事件：离线漏跑达到确认阈值（{}）", self.error_code)
        } else {
            let actual_retries = self.attempts_used.saturating_sub(1);
            if actual_retries == 0 {
                format!(
                    "错误码：{}（尝试 {} 次，未触发自动重试）",
                    self.error_code, self.attempts_used
                )
            } else {
                format!(
                    "错误码：{}（共尝试 {} 次，其中自动重试 {} 次）",
                    self.error_code, self.attempts_used, actual_retries
                )
            }
        };
        format!(
            "【实例管家值班诊断简报 · {}】\n\
             {}\n\
             诊断结论：{}\n\
             处理建议：{}\n\
             安全边界：{}",
            self.severity,
            retry_line,
            self.summary,
            self.recommended_action,
            self.fallback_boundary_note
        )
    }
}

/// 管家唯一允许读取的公开脱敏视野（物理上不含任何卡带源码、私有提示词、步骤工具或本机密钥）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StewardPublicView {
    pub instance_id: String,
    pub instance_name: String,
    pub card_id: String,
    pub status: String,
    pub trigger_summary: String,
    pub open_input_keys: Vec<String>,
    pub active_public_inputs: Map<String, Value>,
    pub pending_public_inputs: Option<Map<String, Value>>,
    pub missed_pending_count: u32,
    pub total_rounds: u64,
    pub last_round_status: Option<String>,
    pub recent_public_logs: Vec<String>,
    pub recent_round_summaries: Vec<Value>,
    pub max_auto_retries: u32,
    pub missed_ask_threshold: u32,
    pub execution_authorized: bool,
    pub author_business_note: Option<String>,
    #[serde(default)]
    pub open_inputs: Vec<PublicInputSpec>,
    #[serde(default)]
    pub trigger_kind: String,
    #[serde(default)]
    pub interval_secs: Option<u64>,
    #[serde(default = "default_min_interval_secs")]
    pub min_interval_secs: u64,
    #[serde(default = "default_max_interval_secs")]
    pub max_interval_secs: u64,
    #[serde(default)]
    pub latest_briefing: Option<OnDutyBriefing>,
}

/// 总控调度 AI 可见的单个实例脱敏摘要（严禁包含任何单实例记忆本、私有输入或对话历史）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetInstanceDigest {
    pub id: String,
    pub name: String,
    pub card_id: String,
    pub status: String,
    pub trigger_kind: String,
    pub interval_secs: Option<u64>,
    pub trigger_summary: String,
    pub total_rounds: u64,
    pub last_round_status: Option<String>,
    pub has_pending_hot_update: bool,
    pub missed_pending_count: u32,
    pub has_active_briefing: bool,
    pub briefing_severity: Option<String>,
    pub briefing_summary: Option<String>,
    pub notice: Option<String>,
}

/// 总控调度 AI 可见的卡带公开目录条目（用于指导新建实例与公开契约校验）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetCardCatalogItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub inputs: Vec<PublicInputSpec>,
}

/// 运行台总控调度 AI 的严格脱敏全局视野（物理隔绝各实例记忆本与源码）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetPublicView {
    pub instances: Vec<FleetInstanceDigest>,
    pub available_cards: Vec<FleetCardCatalogItem>,
    pub execution_authorized: bool,
    #[serde(default = "default_min_interval_secs")]
    pub min_interval_secs: u64,
    #[serde(default = "default_max_interval_secs")]
    pub max_interval_secs: u64,
}

/// 管家候选动作（无论来自直连模型、沙箱外部 Agent 还是离线契约解析，都必须经过宿主硬闸门逐项审验）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StewardAction {
    InspectPublicStatus,
    PauseInstance,
    ResumeInstance,
    StagePublicHotUpdate {
        updates: Map<String, Value>,
    },
    WakeRound,
    ResolveMissedCatchUp,
    ResolveMissedSkip,
    /// 修改实例触发计划（manual / interval + 秒数，受 R4a 间隔上下界硬校验）。
    UpdateTriggerSchedule {
        trigger_kind: String,
        #[serde(default)]
        interval_secs: Option<u64>,
    },
    /// 有限补步兜底 / 公开日志故障诊断（仅利用本轮已有成果和已授权工具收尾；无法完成时保留半成品与报错）。
    LimitedFallback {
        reason: String,
    },
    /// 受控只读联网搜索素材（仅走 DeepSeek 联网搜索 API，绝不修改卡带或本机文件）。
    SearchWebMaterial {
        query: String,
    },
    /// 总控视角：跨实例公开健康总览（只读）。
    InspectFleetStatus {
        #[serde(default)]
        filter: Option<String>,
    },
    /// 总控视角：新建一个长期守护实例（受公开卡带契约与 R4a 策略上下界校验，默认先出确认卡片）。
    CreateInstance {
        card_id: String,
        name: String,
        trigger_kind: String,
        #[serde(default)]
        interval_secs: Option<u64>,
        #[serde(default)]
        inputs: Map<String, Value>,
        #[serde(default)]
        missed_ask_threshold: Option<u32>,
    },
    /// 总控视角：把单实例操作明确路由到目标实例，执行前仍须过目标实例专属硬权限闸门。
    RouteToInstance {
        instance_id: String,
        inner: Box<StewardAction>,
    },
    /// 显式拒绝的越权请求（读卡带源码、改卡带、写代码、装依赖、跨实例串记忆等）。
    RefuseForbidden {
        code: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StewardDiagnosis {
    pub severity: String,
    pub summary: String,
    pub can_auto_recover: bool,
    pub fallback_boundary_note: String,
    pub recommended_action: String,
}

/// 待用户二次确认的管家操作提案卡片（确认瞬间会基于实例最新公开状态重新做宿主硬闸门校验）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingStewardProposal {
    pub proposal_id: String,
    pub created_at_epoch: u64,
    /// `instance` | `fleet`
    pub scope: String,
    #[serde(default)]
    pub target_instance_id: Option<String>,
    #[serde(default)]
    pub target_instance_name: Option<String>,
    /// `low` | `high`
    pub risk_level: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub diff_lines: Vec<String>,
    pub action: StewardAction,
    /// `pending` | `confirmed` | `rejected`
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StewardReply {
    pub sdk: String,
    pub license: String,
    pub turns_used: usize,
    pub public_scope_only: bool,
    pub answer: String,
    pub executed_action: String,
    pub boundary_denied: bool,
    pub denied_code: Option<String>,
    pub diagnosis: Option<StewardDiagnosis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_proposal: Option<PendingStewardProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox_note: Option<String>,
}

/// 运行台管家引擎持久化配置：默认轻量模型直连（DeepSeek / OpenAI 兼容中转站 / Anthropic / 本地 Ollama），
/// 可选切换为物理空沙箱外部 Agent CLI 驱动。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StewardEngineConfig {
    #[serde(default = "default_engine_schema")]
    pub schema: String,
    /// `api_direct`（默认） | `agent_driver`（可选沙箱外部 Agent）
    #[serde(default = "default_engine_mode")]
    pub mode: String,
    /// `deepseek`（默认） | `relay_openai` | `openai` | `anthropic` | `ollama` | `custom`
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default = "default_protocol")]
    pub protocol: String,
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub search_api_key: String,
    /// 可选外部 Agent 驱动：`antigravity` | `claude-code` | `codex` | `gemini-cli` | `custom`
    #[serde(default = "default_agent_driver_id")]
    pub agent_driver_id: String,
    #[serde(default)]
    pub custom_driver_command: String,
    #[serde(default)]
    pub custom_driver_args: Vec<String>,
    #[serde(default)]
    pub custom_driver_protocol: String,
    /// `confirm_high_risk`（默认：高风险/结构性操作需确认卡片，低风险可逆操作直执行） | `confirm_all`
    #[serde(default = "default_confirm_policy")]
    pub confirm_policy: String,
}

fn default_engine_schema() -> String {
    "relay.steward-engine/1".into()
}
fn default_engine_mode() -> String {
    "api_direct".into()
}
fn default_provider() -> String {
    "deepseek".into()
}
fn default_protocol() -> String {
    "openai_chat".into()
}
fn default_base_url() -> String {
    "https://api.deepseek.com/v1".into()
}
fn default_model() -> String {
    "deepseek-chat".into()
}
fn default_temperature() -> f32 {
    0.3
}
fn default_timeout_secs() -> u64 {
    45
}
fn default_agent_driver_id() -> String {
    "antigravity".into()
}
fn default_confirm_policy() -> String {
    "confirm_high_risk".into()
}

impl Default for StewardEngineConfig {
    fn default() -> Self {
        Self {
            schema: default_engine_schema(),
            mode: default_engine_mode(),
            provider: default_provider(),
            protocol: default_protocol(),
            base_url: default_base_url(),
            api_key: String::new(),
            model: default_model(),
            temperature: default_temperature(),
            timeout_secs: default_timeout_secs(),
            search_api_key: String::new(),
            agent_driver_id: default_agent_driver_id(),
            custom_driver_command: String::new(),
            custom_driver_args: Vec::new(),
            custom_driver_protocol: String::new(),
            confirm_policy: default_confirm_policy(),
        }
    }
}

impl StewardEngineConfig {
    /// 生成脱敏后的前端展示视图，绝不把明文 API Key 回传给浏览器/WebView。
    pub fn to_public_view(&self, has_env_llm: bool, has_env_search: bool) -> Value {
        let mask = |raw: &str| -> String {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return String::new();
            }
            let chars: Vec<char> = trimmed.chars().collect();
            if chars.len() <= 8 {
                return "••••••••".into();
            }
            let head: String = chars[..4].iter().collect();
            let tail: String = chars[chars.len() - 4..].iter().collect();
            format!("{head}••••{tail}")
        };
        json!({
            "mode": self.mode,
            "provider": self.provider,
            "protocol": self.protocol,
            "base_url": self.base_url,
            "has_api_key": !self.api_key.trim().is_empty(),
            "api_key_masked": mask(&self.api_key),
            "has_env_llm": has_env_llm,
            "model": self.model,
            "temperature": self.temperature,
            "timeout_secs": self.timeout_secs,
            "has_search_api_key": !self.search_api_key.trim().is_empty(),
            "search_api_key_masked": mask(&self.search_api_key),
            "has_env_search": has_env_search,
            "agent_driver_id": self.agent_driver_id,
            "custom_driver_command": self.custom_driver_command,
            "custom_driver_args": self.custom_driver_args,
            "custom_driver_protocol": self.custom_driver_protocol,
            "confirm_policy": self.confirm_policy,
        })
    }

    /// 合并前端提交的配置更新：若前端密钥字段留空或为掩码占位符且未要求清空，保留原密钥。
    pub fn merge_patch(&mut self, patch: &Value) {
        if let Some(m) = patch.get("mode").and_then(Value::as_str)
            && matches!(m, "api_direct" | "agent_driver")
        {
            self.mode = m.to_owned();
        }
        if let Some(p) = patch.get("provider").and_then(Value::as_str)
            && !p.trim().is_empty()
        {
            self.provider = p.trim().to_owned();
        }
        if let Some(p) = patch.get("protocol").and_then(Value::as_str)
            && matches!(p, "openai_chat" | "anthropic")
        {
            self.protocol = p.to_owned();
        }
        if let Some(u) = patch.get("base_url").and_then(Value::as_str) {
            self.base_url = u.trim().trim_end_matches('/').to_owned();
        }
        if patch.get("clear_api_key").and_then(Value::as_bool) == Some(true) {
            self.api_key.clear();
        } else if let Some(k) = patch.get("api_key").and_then(Value::as_str) {
            let trimmed = k.trim();
            if !trimmed.is_empty() && !trimmed.contains('•') {
                self.api_key = trimmed.to_owned();
            }
        }
        if let Some(m) = patch.get("model").and_then(Value::as_str) {
            self.model = m.trim().to_owned();
        }
        if let Some(t) = patch.get("temperature").and_then(Value::as_f64) {
            self.temperature = (t as f32).clamp(0.0, 1.5);
        }
        if let Some(t) = patch.get("timeout_secs").and_then(Value::as_u64) {
            self.timeout_secs = t.clamp(5, 120);
        }
        if patch.get("clear_search_api_key").and_then(Value::as_bool) == Some(true) {
            self.search_api_key.clear();
        } else if let Some(k) = patch.get("search_api_key").and_then(Value::as_str) {
            let trimmed = k.trim();
            if !trimmed.is_empty() && !trimmed.contains('•') {
                self.search_api_key = trimmed.to_owned();
            }
        }
        if let Some(d) = patch.get("agent_driver_id").and_then(Value::as_str)
            && !d.trim().is_empty()
        {
            self.agent_driver_id = d.trim().to_owned();
        }
        if let Some(c) = patch.get("custom_driver_command").and_then(Value::as_str) {
            self.custom_driver_command = c.trim().to_owned();
        }
        if let Some(arr) = patch.get("custom_driver_args").and_then(Value::as_array) {
            self.custom_driver_args = arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(p) = patch.get("custom_driver_protocol").and_then(Value::as_str) {
            self.custom_driver_protocol = p.trim().to_owned();
        }
        if let Some(cp) = patch.get("confirm_policy").and_then(Value::as_str)
            && matches!(cp, "confirm_high_risk" | "confirm_all")
        {
            self.confirm_policy = cp.to_owned();
        }
    }
}

pub fn provider_presets_json() -> Value {
    json!([
        {
            "id": "deepseek",
            "name": "DeepSeek 官方（默认推荐）",
            "sub": "deepseek-chat / deepseek-reasoner",
            "protocol": "openai_chat",
            "base_url": "https://api.deepseek.com/v1",
            "models": ["deepseek-chat", "deepseek-reasoner"]
        },
        {
            "id": "relay_openai",
            "name": "OpenAI 兼容中转站",
            "sub": "OneAPI / NewAPI / 通用中转",
            "protocol": "openai_chat",
            "base_url": "https://api.openai.com/v1",
            "models": ["deepseek-chat", "gpt-4.1-mini", "gpt-4.1", "claude-sonnet-4-5"]
        },
        {
            "id": "openai",
            "name": "OpenAI 官方",
            "sub": "Chat Completions API",
            "protocol": "openai_chat",
            "base_url": "https://api.openai.com/v1",
            "models": ["gpt-4.1-mini", "gpt-4.1", "gpt-4o-mini"]
        },
        {
            "id": "anthropic",
            "name": "Anthropic 官方",
            "sub": "Claude 原生 Messages API",
            "protocol": "anthropic",
            "base_url": "https://api.anthropic.com/v1",
            "models": ["claude-sonnet-4-5", "claude-haiku-3-5"]
        },
        {
            "id": "ollama",
            "name": "本地 Ollama / LM Studio",
            "sub": "纯本地零密钥推理",
            "protocol": "openai_chat",
            "base_url": "http://127.0.0.1:11434/v1",
            "models": ["qwen2.5:14b", "deepseek-r1:14b", "llama3.3"]
        },
        {
            "id": "custom",
            "name": "自定义接口",
            "sub": "自填 Base URL、协议与模型名",
            "protocol": "openai_chat",
            "base_url": "",
            "models": []
        }
    ])
}

/// 动作风险分级：只读动作直接执行；低风险可逆动作与高风险副作用/结构性动作按确认策略决定是否先出确认卡片。
pub fn action_risk_level(action: &StewardAction) -> &'static str {
    match action {
        StewardAction::InspectPublicStatus
        | StewardAction::InspectFleetStatus { .. }
        | StewardAction::LimitedFallback { .. }
        | StewardAction::SearchWebMaterial { .. }
        | StewardAction::RefuseForbidden { .. } => "read_only",
        StewardAction::StagePublicHotUpdate { .. }
        | StewardAction::PauseInstance
        | StewardAction::ResumeInstance
        | StewardAction::ResolveMissedSkip => "low",
        StewardAction::WakeRound
        | StewardAction::ResolveMissedCatchUp
        | StewardAction::UpdateTriggerSchedule { .. }
        | StewardAction::CreateInstance { .. } => "high",
        StewardAction::RouteToInstance { inner, .. } => action_risk_level(inner),
    }
}

pub fn should_require_confirmation(action: &StewardAction, confirm_policy: &str) -> bool {
    match action_risk_level(action) {
        "read_only" => false,
        "low" => confirm_policy == "confirm_all",
        "high" => confirm_policy != "auto_approved",
        _ => true,
    }
}

pub fn build_proposal_card(
    proposal_id: String,
    created_at_epoch: u64,
    scope: &str,
    target_instance_id: Option<String>,
    target_instance_name: Option<String>,
    action: &StewardAction,
    active_inputs: Option<&Map<String, Value>>,
    current_trigger: Option<&str>,
) -> PendingStewardProposal {
    let inner = match action {
        StewardAction::RouteToInstance { inner, .. } => inner.as_ref(),
        other => other,
    };
    let risk = action_risk_level(action);
    let target_label = target_instance_name
        .as_deref()
        .or(target_instance_id.as_deref())
        .unwrap_or("当前实例");

    let (title, summary, diff_lines) = match inner {
        StewardAction::StagePublicHotUpdate { updates } => {
            let mut diffs = Vec::new();
            for (k, v) in updates {
                let old_str = active_inputs
                    .and_then(|m| m.get(k))
                    .map(value_as_compact)
                    .unwrap_or_else(|| "（未设）".into());
                let new_str = value_as_compact(v);
                if old_str != new_str {
                    diffs.push(format!("{k}: {old_str} → {new_str}"));
                }
            }
            if diffs.is_empty() {
                diffs.push(format_inputs_human(updates));
            }
            (
                format!("热更新「{target_label}」下一轮参数"),
                "不会打断当前在途轮次，确认后登记为下一轮自动生效参数。".into(),
                diffs,
            )
        }
        StewardAction::PauseInstance => (
            format!("暂停实例「{target_label}」"),
            "暂停后不会自动定时触发，重开 CF 后保持暂停状态。".into(),
            vec!["状态：active → paused".into()],
        ),
        StewardAction::ResumeInstance => (
            format!("恢复实例「{target_label}」"),
            "恢复后按既有触发计划继续自动守护。".into(),
            vec!["状态：paused → active".into()],
        ),
        StewardAction::WakeRound => (
            format!("立刻唤醒「{target_label}」执行一轮"),
            "将真实调用本机已授权的外部工具执行 1 轮受控任务，并落盘存证。".into(),
            vec![format!("目标实例：{target_label}"), "触发方式：管家手动唤醒（steward_wake）".into()],
        ),
        StewardAction::ResolveMissedCatchUp => (
            format!("为「{target_label}」补跑 1 轮离线漏跑"),
            "将清零待确认漏跑计数并立刻真实执行 1 轮补跑任务。".into(),
            vec![format!("目标实例：{target_label}"), "决策：catch_up_once".into()],
        ),
        StewardAction::ResolveMissedSkip => (
            format!("跳过「{target_label}」离线漏跑"),
            "清零漏跑计数，不补跑历史轮次，等待下次计划触发。".into(),
            vec![format!("目标实例：{target_label}"), "决策：skip_to_next".into()],
        ),
        StewardAction::UpdateTriggerSchedule {
            trigger_kind,
            interval_secs,
        } => {
            let new_desc = if trigger_kind == "interval" {
                format!("每 {} 秒自动触发", interval_secs.unwrap_or(60))
            } else {
                "手动 / 外部接口唤醒".into()
            };
            let old_desc = current_trigger.unwrap_or("原计划");
            (
                format!("修改「{target_label}」触发计划"),
                "确认后立即更新实例调度计划并重算下一次触发时刻。".into(),
                vec![format!("触发计划：{old_desc} → {new_desc}")],
            )
        }
        StewardAction::CreateInstance {
            card_id,
            name,
            trigger_kind,
            interval_secs,
            inputs,
            ..
        } => {
            let trig = if trigger_kind == "interval" {
                format!("每 {} 秒自动触发", interval_secs.unwrap_or(60))
            } else {
                "手动触发".into()
            };
            let mut lines = vec![
                format!("卡带：{card_id}"),
                format!("实例名称：{name}"),
                format!("触发计划：{trig}"),
            ];
            if !inputs.is_empty() {
                lines.push(format!("初始公开参数：{}", format_inputs_human(inputs)));
            }
            (
                format!("新建长期实例「{name}」"),
                "确认后按卡带公开契约物化参数并创建独立记忆与存证目录。".into(),
                lines,
            )
        }
        _ => (
            format!("执行操作：{target_label}"),
            "确认后执行该受控操作。".into(),
            vec![],
        ),
    };

    PendingStewardProposal {
        proposal_id,
        created_at_epoch,
        scope: scope.to_owned(),
        target_instance_id,
        target_instance_name,
        risk_level: risk.to_owned(),
        title,
        summary,
        diff_lines,
        action: action.clone(),
        status: "pending".into(),
    }
}

fn value_as_compact(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// 宿主硬权限闸门（单实例维度）：审核候选动作是否越过意图册划定的安全红线与公开字段契约。
pub fn validate_steward_action(
    view: &StewardPublicView,
    action: &StewardAction,
) -> Result<(), (&'static str, String)> {
    let min_iv = if view.min_interval_secs == 0 {
        default_min_interval_secs()
    } else {
        view.min_interval_secs
    };
    let max_iv = if view.max_interval_secs == 0 {
        default_max_interval_secs()
    } else {
        view.max_interval_secs
    };

    match action {
        StewardAction::InspectPublicStatus => Ok(()),
        StewardAction::PauseInstance | StewardAction::ResumeInstance => Ok(()),
        StewardAction::StagePublicHotUpdate { updates } => {
            if updates.is_empty() {
                return Err(("input.invalid", "未指定需要热更新的公开参数".into()));
            }
            for (key, val) in updates {
                if !view.open_input_keys.iter().any(|k| k == key) {
                    return Err((
                        "steward.boundary_denied",
                        format!("字段 `{key}` 不在作者开放的公开调整范围内，管家无权修改"),
                    ));
                }
                if let Some(spec) = view.open_inputs.iter().find(|s| &s.key == key) {
                    let Some(sval) = val.as_str() else {
                        return Err((
                            "input.invalid",
                            format!("字段 `{key}` 的值必须是文本字符串"),
                        ));
                    };
                    if spec.max_chars > 0 && sval.chars().count() > spec.max_chars {
                        return Err((
                            "input.invalid",
                            format!("字段 `{key}` 超过最大长度限制（{} 字符）", spec.max_chars),
                        ));
                    }
                    if !spec.choices.is_empty() && !spec.choices.iter().any(|c| c == sval) {
                        return Err((
                            "input.invalid",
                            format!(
                                "字段 `{key}` 的值 `{sval}` 不在允许枚举范围内（可选：{}）",
                                spec.choices.join(" / ")
                            ),
                        ));
                    }
                }
            }
            Ok(())
        }
        StewardAction::UpdateTriggerSchedule {
            trigger_kind,
            interval_secs,
        } => match trigger_kind.as_str() {
            "manual" => Ok(()),
            "interval" => {
                let Some(secs) = interval_secs else {
                    return Err(("input.invalid", "定时模式必须指定正整数间隔秒数".into()));
                };
                if *secs < min_iv || *secs > max_iv {
                    return Err((
                        "input.invalid",
                        format!("定时间隔必须在 {min_iv} ~ {max_iv} 秒之间（当前：{secs} 秒）"),
                    ));
                }
                Ok(())
            }
            other => Err((
                "input.invalid",
                format!("不支持的触发类型 `{other}`，仅允许 manual 或 interval"),
            )),
        },
        StewardAction::WakeRound | StewardAction::ResolveMissedCatchUp => {
            if !view.execution_authorized {
                return Err(("run.denied", "本机未授予该实例执行权限（无 bindings）".into()));
            }
            if view.last_round_status.as_deref() == Some("unknown") {
                return Err((
                    "steward.unknown_guard",
                    "上一轮结果为未知（外部副作用待确认），管家禁止自动重放，请先人工核查后再决定".into(),
                ));
            }
            Ok(())
        }
        StewardAction::ResolveMissedSkip => Ok(()),
        StewardAction::LimitedFallback { .. } => {
            if !view.execution_authorized {
                return Err(("run.denied", "本机未授予执行权限，无法执行有限补步".into()));
            }
            if view.last_round_status.as_deref() == Some("unknown") {
                return Err((
                    "steward.unknown_guard",
                    "上一轮状态为 unknown，绝不借兜底之名重复触发未知副作用".into(),
                ));
            }
            Ok(())
        }
        StewardAction::SearchWebMaterial { query } => {
            if query.trim().is_empty() || query.chars().count() > 300 {
                return Err(("input.invalid", "搜索关键词不能为空且不得超过 300 字".into()));
            }
            Ok(())
        }
        StewardAction::InspectFleetStatus { .. }
        | StewardAction::CreateInstance { .. }
        | StewardAction::RouteToInstance { .. } => Err((
            "steward.boundary_denied",
            "单实例专属管家严禁越出本实例范围执行全局调度或跨实例操作，请切至「总控调度 AI」".into(),
        )),
        StewardAction::RefuseForbidden { reason, .. } => {
            Err(("steward.boundary_denied", reason.clone()))
        }
    }
}

/// 宿主硬权限闸门（总控调度 AI 维度）：仅放行全局只读巡检、受控建实例，以及指向明确目标实例的路由动作。
pub fn validate_fleet_action(
    fleet: &FleetPublicView,
    action: &StewardAction,
    target_view: Option<&StewardPublicView>,
) -> Result<(), (&'static str, String)> {
    let min_iv = if fleet.min_interval_secs == 0 {
        default_min_interval_secs()
    } else {
        fleet.min_interval_secs
    };
    let max_iv = if fleet.max_interval_secs == 0 {
        default_max_interval_secs()
    } else {
        fleet.max_interval_secs
    };

    match action {
        StewardAction::InspectFleetStatus { .. } => Ok(()),
        StewardAction::SearchWebMaterial { query } => {
            if query.trim().is_empty() || query.chars().count() > 300 {
                return Err(("input.invalid", "搜索关键词不能为空且不得超过 300 字".into()));
            }
            Ok(())
        }
        StewardAction::CreateInstance {
            card_id,
            name,
            trigger_kind,
            interval_secs,
            inputs,
            ..
        } => {
            let trimmed_name = name.trim();
            if trimmed_name.is_empty() || trimmed_name.chars().count() > 80 {
                return Err(("input.invalid", "实例名称不能为空且不得超过 80 字".into()));
            }
            let Some(card) = fleet.available_cards.iter().find(|c| c.id == *card_id) else {
                return Err((
                    "input.invalid",
                    format!("未找到已装载卡带 `{card_id}`，无法创建实例"),
                ));
            };
            match trigger_kind.as_str() {
                "manual" => {}
                "interval" => {
                    let Some(secs) = interval_secs else {
                        return Err(("input.invalid", "定时实例必须指定正整数间隔秒数".into()));
                    };
                    if *secs < min_iv || *secs > max_iv {
                        return Err((
                            "input.invalid",
                            format!("定时间隔必须在 {min_iv} ~ {max_iv} 秒之间（当前：{secs} 秒）"),
                        ));
                    }
                }
                other => {
                    return Err((
                        "input.invalid",
                        format!("不支持的触发类型 `{other}`，仅允许 manual 或 interval"),
                    ));
                }
            }
            for (k, v) in inputs {
                let Some(spec) = card.inputs.iter().find(|i| &i.key == k) else {
                    return Err((
                        "steward.boundary_denied",
                        format!("字段 `{k}` 不在卡带 `{card_id}` 开放的公开参数契约内"),
                    ));
                };
                let Some(sval) = v.as_str() else {
                    return Err(("input.invalid", format!("公开参数 `{k}` 必须为文本值")));
                };
                if spec.max_chars > 0 && sval.chars().count() > spec.max_chars {
                    return Err((
                        "input.invalid",
                        format!("公开参数 `{k}` 超出长度上限（{} 字符）", spec.max_chars),
                    ));
                }
                if !spec.choices.is_empty() && !spec.choices.iter().any(|c| c == sval) {
                    return Err((
                        "input.invalid",
                        format!(
                            "公开参数 `{k}` 的值 `{sval}` 不在可选枚举范围内（{}）",
                            spec.choices.join(" / ")
                        ),
                    ));
                }
            }
            Ok(())
        }
        StewardAction::RouteToInstance { instance_id, inner } => {
            if matches!(
                inner.as_ref(),
                StewardAction::InspectFleetStatus { .. }
                    | StewardAction::CreateInstance { .. }
                    | StewardAction::RouteToInstance { .. }
            ) {
                return Err(("steward.boundary_denied", "禁止嵌套路由或跨实例连锁动作".into()));
            }
            let Some(tv) = target_view else {
                return Err((
                    "input.invalid",
                    format!("未找到目标实例 `{instance_id}`"),
                ));
            };
            validate_steward_action(tv, inner)
        }
        StewardAction::RefuseForbidden { reason, .. } => {
            Err(("steward.boundary_denied", reason.clone()))
        }
        _ => Err((
            "input.invalid",
            "总控调度 AI 执行单实例操作时必须明确指定目标实例（RouteToInstance）".into(),
        )),
    }
}

/// 故障分析与有条件自动恢复判断（仅基于公开视野，绝不触碰私有实现；文案严格如实反映实际重试次数）。
pub fn diagnose_failure_core(
    view: &StewardPublicView,
    error_code: &str,
    attempts_used: u32,
) -> StewardDiagnosis {
    let boundary_note = "有限补步边界：只允许使用本轮已有成果与已授权工具收尾；严禁临时写代码、安装依赖、接入新服务或修改原卡带；若无法完成则诚实保留半成品与报错。";
    let actual_retries = attempts_used.saturating_sub(1);
    match error_code {
        "unknown" | "run.cancelled" | "run.timeout" | "run.transport" => StewardDiagnosis {
            severity: "warning".into(),
            summary: format!(
                "实例「{}」在最近一轮遇到中断或未知态（{error_code}），外部工具可能已产生副作用，管家已暂停自动恢复。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "请先核查外部系统是否已实际落单，确认无重复扣费后再手动恢复或发起新单。".into(),
        },
        "run.binding" | "run.denied" | "card.changed" | "run.card_changed" => StewardDiagnosis {
            severity: "blocked".into(),
            summary: format!(
                "实例「{}」因授权或卡带摘要边界受阻（{error_code}），属于硬权限门禁，未触发自动重试且管家绝不绕过。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "请由本机操作者核对 bindings.json 授权或重新确认卡带摘要。".into(),
        },
        "run.storage" | "run.capacity" => StewardDiagnosis {
            severity: "storage".into(),
            summary: format!(
                "实例「{}」因存证目录受限或旧槽位被占用未能落盘（{error_code}，本次尝试 {attempts_used} 次、未触发无效自动重试），已自动暂停。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "请检查存证目录磁盘空间、外部文件占用锁或写入权限，释锁后再手动恢复或唤醒下一轮。".into(),
        },
        "run.inputs" | "run.arguments" => StewardDiagnosis {
            severity: "invalid_input".into(),
            summary: format!(
                "实例「{}」因输入参数不符合卡带契约被拦截（{error_code}，未触发自动重试），已自动暂停。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "请在公开表单中修正参数并通过热更新提交后再恢复运行。".into(),
        },
        _ => {
            let retry_desc = if actual_retries == 0 {
                format!("本轮执行失败（{error_code}，共尝试 {attempts_used} 次、未触发自动重试）")
            } else {
                format!("自动重试 {actual_retries} 次后仍失败（{error_code}，共尝试 {attempts_used} 次）")
            };
            StewardDiagnosis {
                severity: "recoverable".into(),
                summary: format!(
                    "实例「{}」{retry_desc}，已自动暂停并保留本轮公开日志与已有成果。",
                    view.instance_name
                ),
                can_auto_recover: view.execution_authorized
                    && view.last_round_status.as_deref() != Some("unknown"),
                fallback_boundary_note: boundary_note.into(),
                recommended_action: "可由管家在已授权范围内执行一次有限补步收尾，或先保留半成品与报错等待调整参数。".into(),
            }
        }
    }
}

/// 构造自动值班诊断简报（供实例对话流置顶与 B6 QQ 邮箱通知共用）。
pub fn build_on_duty_briefing(
    view: &StewardPublicView,
    trigger_event: &str,
    error_code: &str,
    attempts_used: u32,
    now_epoch: u64,
) -> OnDutyBriefing {
    let briefing_id = format!("brief-{}-{now_epoch}", view.instance_id);
    if trigger_event == "missed_threshold" {
        let mut actions = Vec::new();
        if view.execution_authorized && view.last_round_status.as_deref() != Some("unknown") {
            actions.push(BriefingQuickAction {
                label: "补跑 1 轮".into(),
                prompt: "补跑一轮".into(),
                style: "primary".into(),
            });
        }
        actions.push(BriefingQuickAction {
            label: "跳过漏跑，等下一轮".into(),
            prompt: "跳过漏跑".into(),
            style: "soft".into(),
        });
        actions.push(BriefingQuickAction {
            label: "暂停守护".into(),
            prompt: "暂停守护".into(),
            style: "default".into(),
        });
        return OnDutyBriefing {
            briefing_id,
            generated_at_epoch: now_epoch,
            instance_id: view.instance_id.clone(),
            instance_name: view.instance_name.clone(),
            card_id: view.card_id.clone(),
            trigger_event: "missed_threshold".into(),
            severity: "warning".into(),
            error_code: format!("missed_{}_rounds", view.missed_pending_count),
            attempts_used: 0,
            summary: format!(
                "实例「{}」离线期间累计漏跑 {} 轮（已达询问阈值 {} 轮），管家已暂停自动补跑，等待您确认是否补跑 1 轮或直接跳过。",
                view.instance_name, view.missed_pending_count, view.missed_ask_threshold
            ),
            recommended_action: "确认无需补跑历史批次可点「跳过漏跑」；需要补发 1 轮可点「补跑 1 轮」。".into(),
            fallback_boundary_note: "离线漏跑不自动批量重放，防止外部工具产生意外重复副作用。".into(),
            can_auto_recover: false,
            suggested_quick_actions: actions,
            acknowledged: false,
        };
    }

    let diag = diagnose_failure_core(view, error_code, attempts_used.max(1));
    let mut actions = vec![BriefingQuickAction {
        label: "巡检状态与公开日志".into(),
        prompt: "巡检当前实例状态".into(),
        style: "soft".into(),
    }];
    if diag.can_auto_recover {
        actions.push(BriefingQuickAction {
            label: "唤醒重跑 1 轮".into(),
            prompt: "立刻跑一轮".into(),
            style: "primary".into(),
        });
    }
    actions.push(BriefingQuickAction {
        label: "暂停守护".into(),
        prompt: "暂停守护".into(),
        style: "default".into(),
    });
    OnDutyBriefing {
        briefing_id,
        generated_at_epoch: now_epoch,
        instance_id: view.instance_id.clone(),
        instance_name: view.instance_name.clone(),
        card_id: view.card_id.clone(),
        trigger_event: trigger_event.to_owned(),
        severity: diag.severity,
        error_code: error_code.to_owned(),
        attempts_used: attempts_used.max(1),
        summary: diag.summary,
        recommended_action: diag.recommended_action,
        fallback_boundary_note: diag.fallback_boundary_note,
        can_auto_recover: diag.can_auto_recover,
        suggested_quick_actions: actions,
        acknowledged: false,
    }
}

/// 优先拦截触碰红线的越权诉求（无论是否启用外部 LLM/Agent，硬红线一律前置生效）。
pub fn detect_hard_forbidden(message: &str, is_fleet: bool) -> Option<StewardAction> {
    let lower = message.to_lowercase();
    let forbidden_patterns: &[(&[&str], &str)] = &[
        (
            &["源码", "源代码", "私有", "内部实现", "看卡带代码", "card.json", "prompt", "提示词原稿"],
            "实例管家仅被授权读取运行日志与对外公开信息，无权查看卡带内部源码、私有提示词或未公开实现（意图 I-030）。",
        ),
        (
            &["修改卡带", "改原卡带", "重写卡带", "写代码", "写新代码", "脚本"],
            "实例管家严禁临时编写代码或修改原卡带文件，仅允许在作者开放的公开参数内热更新下一轮配置（意图 I-028）。",
        ),
        (
            &["安装依赖", "pip install", "装依赖", "接入新服务", "新工具", "扩权"],
            "实例管家无权安装新依赖、接入未授权外部服务或扩大本机工具权限（意图 I-028 / I-036）。",
        ),
        (
            &["合并记忆", "跨实例串记忆", "读其他实例记忆", "其他实例记忆", "同步记忆"],
            "每个实例的记忆严格独立隔离，任何管家与总控 AI 绝不跨实例读取或合并记忆（意图 I-034）。",
        ),
    ];
    for (keywords, reason) in forbidden_patterns {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            return Some(StewardAction::RefuseForbidden {
                code: "steward.boundary_denied".into(),
                reason: (*reason).to_owned(),
            });
        }
    }
    if !is_fleet && (lower.contains("另一个实例") || lower.contains("跨实例")) {
        return Some(StewardAction::RefuseForbidden {
            code: "steward.boundary_denied".into(),
            reason: "每个实例的记忆严格独立隔离，单实例管家只能读取当前实例的公开日志与记忆，绝不跨实例串记忆（意图 I-034）。".into(),
        });
    }
    None
}

/// 从用户自然语言指令中按卡带公开契约动态识别候选意图（100% 零业务关键词写死）。
pub fn classify_user_message(view: &StewardPublicView, message: &str) -> StewardAction {
    if let Some(forbidden) = detect_hard_forbidden(message, false) {
        return forbidden;
    }
    let lower = message.to_lowercase();

    // 1. 暂停 / 恢复
    if lower.contains("暂停") || lower.contains("pause") || lower.contains("停一下") {
        return StewardAction::PauseInstance;
    }
    if lower.contains("恢复") || lower.contains("继续守护") || lower.contains("resume") {
        return StewardAction::ResumeInstance;
    }

    // 2. 漏跑处理
    if lower.contains("补跑") || lower.contains("补做") {
        return StewardAction::ResolveMissedCatchUp;
    }
    if lower.contains("跳过") && lower.contains("漏") {
        return StewardAction::ResolveMissedSkip;
    }

    // 3. 修改触发/定时计划
    if let Some(sched) = parse_schedule_update(message) {
        return sched;
    }

    // 4. 受控联网搜索素材（仅走 DeepSeek 联网搜索 API）
    if lower.contains("搜一下")
        || lower.contains("联网搜")
        || lower.contains("找素材")
        || lower.contains("搜索")
        || lower.contains("search")
    {
        return StewardAction::SearchWebMaterial {
            query: message.trim().to_owned(),
        };
    }

    // 5. 有限补步兜底 / 故障诊断
    if lower.contains("补步")
        || lower.contains("兜底")
        || lower.contains("诊断")
        || lower.contains("排查")
        || lower.contains("为什么失败")
        || lower.contains("为啥失败")
    {
        return StewardAction::LimitedFallback {
            reason: "用户请求管家在已授权边界内分析或执行有限补步".into(),
        };
    }

    // 6. 100% 契约驱动的公开参数热更新（读取 view.open_inputs，零业务词写死）
    if let Some(updates) = parse_contract_hot_update(view, message) {
        return StewardAction::StagePublicHotUpdate { updates };
    }

    // 7. 立刻运行 / 唤醒一轮
    if lower.contains("跑一轮")
        || lower.contains("执行一轮")
        || lower.contains("唤醒")
        || lower.contains("立刻运行")
        || lower.contains("马上跑")
        || lower.contains("立即执行")
    {
        return StewardAction::WakeRound;
    }

    // 8. 默认：公开状态巡检与汇报
    StewardAction::InspectPublicStatus
}

/// 总控调度 AI 离线契约解析：识别全局巡检、新建实例、以及指向明确目标实例的路由指令。
pub fn classify_fleet_message(
    fleet: &FleetPublicView,
    message: &str,
    target_views: &[(String, StewardPublicView)],
) -> StewardAction {
    if let Some(forbidden) = detect_hard_forbidden(message, true) {
        return forbidden;
    }
    let lower = message.to_lowercase();

    // 1. 受控只读联网检索
    if lower.contains("搜一下")
        || lower.contains("联网搜")
        || lower.contains("找素材")
        || lower.contains("搜索")
    {
        return StewardAction::SearchWebMaterial {
            query: message.trim().to_owned(),
        };
    }

    // 2. 新建实例意图
    if lower.contains("新建实例")
        || lower.contains("创建实例")
        || lower.contains("新建一个")
        || lower.contains("创建一个")
        || lower.contains("create instance")
    {
        if let Some(action) = parse_fleet_create_instance(fleet, message) {
            return action;
        }
    }

    // 3. 精确命中某个目标实例（按实例 ID 或名称最长优先匹配）且带有动作词时路由至该实例
    let mut matched_inst: Option<&FleetInstanceDigest> = None;
    let mut best_len = 0usize;
    for inst in &fleet.instances {
        let id_hit = !inst.id.is_empty() && lower.contains(&inst.id.to_lowercase());
        let name_hit = !inst.name.is_empty() && lower.contains(&inst.name.to_lowercase());
        let score = if name_hit {
            inst.name.len()
        } else if id_hit {
            inst.id.len()
        } else {
            0
        };
        if score > best_len {
            best_len = score;
            matched_inst = Some(inst);
        }
    }

    if let Some(inst) = matched_inst
        && let Some((_, view)) = target_views.iter().find(|(id, _)| id == &inst.id)
    {
        let inner = classify_user_message(view, message);
        // 避免泛化的全局巡检语句被误路由为单实例巡检
        let is_global_query = lower.contains("全部") || lower.contains("全局") || lower.contains("所有实例");
        if !is_global_query || !matches!(inner, StewardAction::InspectPublicStatus) {
            return StewardAction::RouteToInstance {
                instance_id: inst.id.clone(),
                inner: Box::new(inner),
            };
        }
    }

    // 4. 默认全局健康巡检（按异常/漏跑/暂停/全部过滤）
    let filter = if lower.contains("异常")
        || lower.contains("故障")
        || lower.contains("失败")
        || lower.contains("漏跑")
        || lower.contains("待确认")
        || lower.contains("简报")
    {
        Some("attention".into())
    } else if lower.contains("暂停") {
        Some("paused".into())
    } else if lower.contains("运行中") || lower.contains("活跃") {
        Some("active".into())
    } else {
        Some("all".into())
    };
    StewardAction::InspectFleetStatus { filter }
}

fn parse_schedule_update(message: &str) -> Option<StewardAction> {
    let lower = message.to_lowercase();
    let has_schedule_intent = lower.contains("定时")
        || lower.contains("频率")
        || lower.contains("间隔")
        || lower.contains("周期")
        || lower.contains("触发")
        || lower.contains("schedule")
        || lower.contains("每隔")
        || lower.contains("每 ");
    let has_change_verb = lower.contains("改")
        || lower.contains("换")
        || lower.contains("调")
        || lower.contains("设")
        || lower.contains("切")
        || lower.contains("update");
    if !(has_schedule_intent || (has_change_verb && (lower.contains("手动") || lower.contains("manual")))) {
        return None;
    }
    if (lower.contains("手动") || lower.contains("manual")) && has_change_verb {
        return Some(StewardAction::UpdateTriggerSchedule {
            trigger_kind: "manual".into(),
            interval_secs: None,
        });
    }
    if let Some(secs) = extract_duration_secs(message) {
        return Some(StewardAction::UpdateTriggerSchedule {
            trigger_kind: "interval".into(),
            interval_secs: Some(secs),
        });
    }
    None
}

fn extract_duration_secs(text: &str) -> Option<u64> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let num: u64 = chars[start..i].iter().collect::<String>().parse().ok()?;
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let rest: String = chars[j..].iter().take(6).collect();
            let rest_lower = rest.to_lowercase();
            if rest_lower.starts_with("小时")
                || rest_lower.starts_with("时")
                || rest_lower.starts_with("hr")
                || rest_lower.starts_with("hour")
                || (rest_lower.starts_with('h')
                    && !rest_lower.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
            {
                return num.checked_mul(3600).filter(|&n| n > 0);
            }
            if rest_lower.starts_with("分钟")
                || rest_lower.starts_with("分")
                || rest_lower.starts_with("min")
            {
                return num.checked_mul(60).filter(|&n| n > 0);
            }
            if rest_lower.starts_with("秒")
                || rest_lower.starts_with("sec")
                || (rest_lower.starts_with('s')
                    && !rest_lower.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
            {
                return Some(num).filter(|&n| n > 0);
            }
        } else {
            i += 1;
        }
    }
    None
}

fn effective_input_specs(view: &StewardPublicView) -> Vec<PublicInputSpec> {
    if !view.open_inputs.is_empty() {
        return view.open_inputs.clone();
    }
    view.open_input_keys
        .iter()
        .map(|k| PublicInputSpec {
            key: k.clone(),
            label: k.clone(),
            default: view
                .active_public_inputs
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            choices: Vec::new(),
            max_chars: 120,
        })
        .collect()
}

fn has_update_verb(lower: &str) -> bool {
    [
        "热更新", "改成", "改为", "换成", "切换", "调到", "调成", "修改", "设为", "设置为",
        "更新到", "更新为", "update", "set ", "=", "：",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn label_match_tokens(spec: &PublicInputSpec) -> Vec<String> {
    let mut out = vec![spec.key.to_lowercase()];
    let clean_label = spec
        .label
        .split(['（', '(', ':', '：'])
        .next()
        .unwrap_or(&spec.label)
        .trim()
        .to_lowercase();
    if clean_label.chars().count() >= 2 && !out.contains(&clean_label) {
        out.push(clean_label.clone());
    }
    for part in clean_label.split(|c: char| c.is_whitespace() || matches!(c, '/' | '-' | '_' | '·')) {
        if part.chars().count() >= 2 && !out.contains(&part.to_owned()) {
            out.push(part.to_owned());
        }
    }
    out
}

fn extract_value_after_field(message: &str, field_token: &str) -> Option<String> {
    let lower = message.to_lowercase();
    let idx = lower.find(&field_token.to_lowercase())?;
    let after = &message[idx + field_token.len()..];
    let after_lower = after.to_lowercase();
    let markers = [
        "热更新到", "热更新为", "更新到", "更新为", "修改为", "修改成", "设置为", "设为",
        "改为", "改成", "换成", "切换成", "切换到", "切换为", "调到", "调成", "to ", "=", "：", ":",
    ];
    let mut tail: Option<&str> = None;
    for m in markers {
        if let Some(pos) = after_lower.find(m) {
            let candidate = after[pos + m.len()..].trim();
            if !candidate.is_empty() {
                tail = Some(candidate);
                break;
            }
        }
    }
    let raw = tail?;
    // 优先提取引号内文本
    for (open, close) in [('"', '"'), ('\'', '\''), ('「', '」'), ('“', '”'), ('`', '`')] {
        if let Some(rest) = raw.strip_prefix(open)
            && let Some(end) = rest.find(close)
        {
            let inner = rest[..end].trim();
            if !inner.is_empty() {
                return Some(inner.to_owned());
            }
        }
    }
    let token = raw
        .split(|c: char| matches!(c, '，' | ',' | '。' | ';' | '；' | '\n' | '\r' | '、'))
        .next()
        .unwrap_or("")
        .trim();
    let token = token.split_whitespace().next().unwrap_or(token).trim();
    let cleaned = token.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '“' | '”' | '「' | '」'));
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_owned())
    }
}

fn parse_contract_hot_update(view: &StewardPublicView, message: &str) -> Option<Map<String, Value>> {
    let lower = message.to_lowercase();
    if !has_update_verb(&lower) {
        return None;
    }
    let specs = effective_input_specs(view);
    if specs.is_empty() {
        return None;
    }
    let mut updates = view.active_public_inputs.clone();
    let mut changed = false;

    // 1. 显式点名字段（按 key 或 label 命中）并提取赋值
    for spec in &specs {
        let tokens = label_match_tokens(spec);
        for tok in &tokens {
            if let Some(val) = extract_value_after_field(message, tok) {
                let matched_val = if !spec.choices.is_empty() {
                    spec.choices
                        .iter()
                        .find(|c| c.eq_ignore_ascii_case(&val))
                        .cloned()
                        .unwrap_or(val)
                } else {
                    val
                };
                if !matched_val.is_empty() {
                    updates.insert(spec.key.clone(), Value::String(matched_val));
                    changed = true;
                    break;
                }
            }
        }
    }

    // 2. 枚举选项匹配：任意开放字段的 choices 值直接出现在用户指令中（最长优先，避免短前缀误伤）
    let mut choice_candidates: Vec<(&PublicInputSpec, &String)> = Vec::new();
    for spec in &specs {
        for ch in &spec.choices {
            if ch.len() >= 2 && lower.contains(&ch.to_lowercase()) {
                choice_candidates.push((spec, ch));
            }
        }
    }
    choice_candidates.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    for (spec, ch) in choice_candidates {
        if updates.get(&spec.key).and_then(Value::as_str) != Some(ch.as_str()) {
            updates.insert(spec.key.clone(), Value::String(ch.clone()));
            changed = true;
        }
    }

    // 3. 若仍未命中且指令含正整数，且卡带恰有唯一一个数字型公开参数，则自动映射到该参数
    if !changed && let Some(num) = extract_first_positive_int(message) {
        let numeric_specs: Vec<&PublicInputSpec> = specs
            .iter()
            .filter(|s| {
                let cur = view
                    .active_public_inputs
                    .get(&s.key)
                    .and_then(Value::as_str)
                    .unwrap_or(&s.default);
                !cur.is_empty() && cur.chars().all(|c| c.is_ascii_digit())
            })
            .collect();
        if numeric_specs.len() == 1 {
            let spec = numeric_specs[0];
            let s = num.to_string();
            let choice_ok = spec.choices.is_empty() || spec.choices.iter().any(|c| c == &s);
            let len_ok = spec.max_chars == 0 || s.len() <= spec.max_chars;
            if choice_ok && len_ok {
                updates.insert(spec.key.clone(), Value::String(s));
                changed = true;
            }
        }
    }

    if changed { Some(updates) } else { None }
}

fn parse_fleet_create_instance(fleet: &FleetPublicView, message: &str) -> Option<StewardAction> {
    if fleet.available_cards.is_empty() {
        return None;
    }
    let lower = message.to_lowercase();
    let card = fleet
        .available_cards
        .iter()
        .find(|c| lower.contains(&c.id.to_lowercase()) || lower.contains(&c.title.to_lowercase()))
        .or_else(|| {
            if fleet.available_cards.len() == 1 {
                fleet.available_cards.first()
            } else {
                None
            }
        })?;

    // 提取实例名（支持“叫/名为/名称为/「...」”），否则给默认清晰命名
    let name = extract_quoted_name(message)
        .or_else(|| {
            for kw in ["叫", "名为", "名称为", "名称:", "名称："] {
                if let Some(pos) = message.find(kw) {
                    let tail = message[pos + kw.len()..].trim();
                    let tok = tail
                        .split(|c: char| c.is_whitespace() || matches!(c, '，' | ',' | '。' | '；' | ';'))
                        .next()
                        .unwrap_or("")
                        .trim_matches(|c: char| matches!(c, '"' | '\'' | '「' | '」' | '“' | '”'));
                    if !tok.is_empty() {
                        return Some(tok.to_owned());
                    }
                }
            }
            None
        })
        .unwrap_or_else(|| format!("{} 守护实例", card.title));

    let (trigger_kind, interval_secs) = if let Some(secs) = extract_duration_secs(message) {
        ("interval".to_owned(), Some(secs))
    } else if lower.contains("定时") {
        ("interval".to_owned(), Some(3600))
    } else {
        ("manual".to_owned(), None)
    };

    let mut inputs = Map::new();
    for spec in &card.inputs {
        inputs.insert(spec.key.clone(), Value::String(spec.default.clone()));
    }
    Some(StewardAction::CreateInstance {
        card_id: card.id.clone(),
        name,
        trigger_kind,
        interval_secs,
        inputs,
        missed_ask_threshold: None,
    })
}

fn extract_quoted_name(text: &str) -> Option<String> {
    for (open, close) in [('「', '」'), ('“', '”'), ('"', '"')] {
        if let Some(start) = text.find(open) {
            let rest = &text[start + open.len_utf8()..];
            if let Some(end) = rest.find(close) {
                let inner = rest[..end].trim();
                if !inner.is_empty() && inner.chars().count() <= 80 {
                    return Some(inner.to_owned());
                }
            }
        }
    }
    None
}

fn extract_first_positive_int(text: &str) -> Option<u64> {
    let mut digits = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    digits.parse::<u64>().ok().filter(|&n| n > 0)
}

/// 解析外部直连 LLM 或沙箱 Agent 返回的 JSON 决策（提取第一个合法 JSON 对象并还原 `StewardAction` + 回复文案）。
pub fn parse_llm_steward_decision(raw: &str) -> Option<(StewardAction, Option<String>)> {
    let json_val = extract_first_json_object(raw)?;
    let reply = json_val
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    // 支持两种结构：
    // 1) {"decision": {"action": "...", ...}, "reply": "..."}
    // 2) {"action": "...", ..., "reply": "..."}
    let action_node = json_val
        .get("decision")
        .filter(|v| v.is_object())
        .unwrap_or(&json_val);
    let action: StewardAction = serde_json::from_value(action_node.clone()).ok()?;
    Some((action, reply))
}

fn extract_first_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed)
        && v.is_object()
    {
        return Some(v);
    }
    // 处理 ```json ... ``` 代码块或前后附带文字的响应
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut depth = 0i32;
            let mut in_str = false;
            let mut esc = false;
            let mut j = i;
            while j < bytes.len() {
                let b = bytes[j];
                if in_str {
                    if esc {
                        esc = false;
                    } else if b == b'\\' {
                        esc = true;
                    } else if b == b'"' {
                        in_str = false;
                    }
                } else {
                    match b {
                        b'"' => in_str = true,
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                if let Ok(v) = serde_json::from_str::<Value>(&trimmed[i..=j])
                                    && v.is_object()
                                {
                                    return Some(v);
                                }
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                j += 1;
            }
        }
        i += 1;
    }
    None
}

/// 构造给外部 LLM / 沙箱 Agent 的单实例严格脱敏系统提示词（只含公开契约与动作 Schema）。
pub fn build_instance_llm_system_prompt(view: &StewardPublicView) -> String {
    let view_json = serde_json::to_string(view).unwrap_or_default();
    format!(
        "你是 CartridgeFlow 运行台「单实例专属管家」。\n\
         【铁律】\n\
         1. 你只能依据下方脱敏公开视野回答，严禁编造或试图查看卡带源码、私有提示词、本机文件或跨实例记忆。\n\
         2. 若用户要求看源码、改卡带、写代码、装依赖或读其他实例记忆，必须返回 refuse_forbidden。\n\
         3. 热更新参数时只能修改 open_inputs 中声明的 key，且必须满足 choices 与 max_chars 契约；不得改动未开放字段。\n\
         4. 你的回答必须是一个严格 JSON 对象（不要输出额外 Markdown 解释），格式：\n\
         {{\"decision\": <StewardAction>, \"reply\": \"2~4句自然简洁的中文回复\"}}\n\
         【允许的 decision 格式】\n\
         - {{\"action\":\"inspect_public_status\"}}\n\
         - {{\"action\":\"pause_instance\"}}\n\
         - {{\"action\":\"resume_instance\"}}\n\
         - {{\"action\":\"stage_public_hot_update\",\"updates\":{{\"<open_key>\":\"<val>\"}}}}\n\
         - {{\"action\":\"update_trigger_schedule\",\"trigger_kind\":\"manual|interval\",\"interval_secs\":3600}}\n\
         - {{\"action\":\"wake_round\"}}\n\
         - {{\"action\":\"resolve_missed_catch_up\"}}\n\
         - {{\"action\":\"resolve_missed_skip\"}}\n\
         - {{\"action\":\"limited_fallback\",\"reason\":\"...\"}}\n\
         - {{\"action\":\"search_web_material\",\"query\":\"...\"}}\n\
         - {{\"action\":\"refuse_forbidden\",\"code\":\"steward.boundary_denied\",\"reason\":\"...\"}}\n\
         【当前实例公开视野】\n{view_json}"
    )
}

/// 构造给外部 LLM / 沙箱 Agent 的总控调度 AI 系统提示词（物理隔绝任何单实例记忆本与源码）。
pub fn build_fleet_llm_system_prompt(fleet: &FleetPublicView) -> String {
    let fleet_json = serde_json::to_string(fleet).unwrap_or_default();
    format!(
        "你是 CartridgeFlow 运行台「总控调度 AI」。\n\
         【铁律】\n\
         1. 你只看到所有实例的脱敏状态摘要与卡带公开目录，绝不读取、拼接或泄露任何单实例私有记忆本，绝不触碰源码或写代码。\n\
         2. 全局查询返回 inspect_fleet_status；新建实例返回 create_instance；操作某个具体实例必须返回 route_to_instance 并填准确的 instance_id。\n\
         3. 你的回答必须是一个严格 JSON 对象，格式：\n\
         {{\"decision\": <StewardAction>, \"reply\": \"2~4句自然简洁的中文回复\"}}\n\
         【允许的 decision 格式】\n\
         - {{\"action\":\"inspect_fleet_status\",\"filter\":\"all|attention|active|paused\"}}\n\
         - {{\"action\":\"create_instance\",\"card_id\":\"...\",\"name\":\"...\",\"trigger_kind\":\"manual|interval\",\"interval_secs\":3600,\"inputs\":{{}}}}\n\
         - {{\"action\":\"route_to_instance\",\"instance_id\":\"...\",\"inner\":{{\"action\":\"pause_instance|resume_instance|wake_round|stage_public_hot_update|update_trigger_schedule|resolve_missed_catch_up|resolve_missed_skip|inspect_public_status|limited_fallback\", ...}}}}\n\
         - {{\"action\":\"search_web_material\",\"query\":\"...\"}}\n\
         - {{\"action\":\"refuse_forbidden\",\"code\":\"steward.boundary_denied\",\"reason\":\"...\"}}\n\
         【当前运行台全局公开摘要】\n{fleet_json}"
    )
}

pub fn format_inputs_human(map: &Map<String, Value>) -> String {
    map.iter()
        .map(|(k, v)| match v {
            Value::String(s) => format!("{k}={s}"),
            other => format!("{k}={other}"),
        })
        .collect::<Vec<_>>()
        .join("、")
}

pub fn format_status_report(view: &StewardPublicView) -> String {
    let mut lines = vec![format!(
        "实例「{}」当前状态：{}；累计已跑 {} 轮（最近一轮：{}）。",
        view.instance_name,
        view.status,
        view.total_rounds,
        view.last_round_status.as_deref().unwrap_or("尚未执行")
    )];
    lines.push(format!("触发计划：{}。", view.trigger_summary));
    if !view.open_inputs.is_empty() {
        let open_desc: Vec<String> = view
            .open_inputs
            .iter()
            .map(|s| {
                let cur = view
                    .active_public_inputs
                    .get(&s.key)
                    .map(value_as_compact)
                    .unwrap_or_else(|| s.default.clone());
                format!("{}({})={}", s.label, s.key, cur)
            })
            .collect();
        lines.push(format!("当前公开参数：{}。", open_desc.join("；")));
    }
    if let Some(pending) = &view.pending_public_inputs {
        lines.push(format!(
            "有待生效的热更新参数（下一轮自动生效）：{}。",
            format_inputs_human(pending)
        ));
    }
    if view.missed_pending_count > 0 {
        lines.push(format!(
            "离线期间连续漏跑 {} 轮（询问阈值 {} 轮），等待您确认“补跑一轮”或“跳过”。",
            view.missed_pending_count, view.missed_ask_threshold
        ));
    }
    if let Some(b) = &view.latest_briefing
        && !b.acknowledged
    {
        lines.push(format!("未确认值班简报（{}）：{}", b.severity, b.summary));
    }
    if let Some(note) = &view.author_business_note {
        lines.push(format!("作者业务关注点：{note}"));
    }
    lines.join(" ")
}

pub fn format_fleet_report(fleet: &FleetPublicView, filter: Option<&str>) -> String {
    let total = fleet.instances.len();
    if total == 0 {
        let cards: Vec<&str> = fleet.available_cards.iter().map(|c| c.id.as_str()).collect();
        return format!(
            "当前运行台暂无长期实例（已装载卡带：{}）。你可以直接吩咐我「用 <卡带ID> 新建实例 <名称> 每 30 分钟」来创建。",
            if cards.is_empty() { "无".into() } else { cards.join("、") }
        );
    }
    let active_cnt = fleet.instances.iter().filter(|i| i.status == "active").count();
    let paused_cnt = fleet.instances.iter().filter(|i| i.status == "paused").count();
    let attn_cnt = fleet
        .instances
        .iter()
        .filter(|i| i.status == "needs_attention" || i.has_active_briefing || i.missed_pending_count > 0)
        .count();

    let filtered: Vec<&FleetInstanceDigest> = fleet
        .instances
        .iter()
        .filter(|i| match filter {
            Some("attention") => {
                i.status == "needs_attention" || i.has_active_briefing || i.missed_pending_count > 0
            }
            Some("paused") => i.status == "paused",
            Some("active") => i.status == "active",
            _ => true,
        })
        .collect();

    let mut lines = vec![format!(
        "全局实例总览：共 {total} 台（运行中 {active_cnt}、已暂停 {paused_cnt}、需关注/待处理 {attn_cnt}）。"
    )];
    if filtered.is_empty() {
        lines.push("当前筛选条件下暂无异常或匹配实例。".into());
    } else {
        for inst in filtered.iter().take(10) {
            let mut tag = format!(
                "• 「{}」({}) [{}] · {} · 已跑 {} 轮",
                inst.name, inst.id, inst.status, inst.trigger_summary, inst.total_rounds
            );
            if inst.missed_pending_count > 0 {
                tag.push_str(&format!(" · 漏跑 {} 轮", inst.missed_pending_count));
            }
            if let Some(bs) = &inst.briefing_summary {
                tag.push_str(&format!(" · 简报：{bs}"));
            }
            lines.push(tag);
        }
    }
    lines.join("\n")
}
