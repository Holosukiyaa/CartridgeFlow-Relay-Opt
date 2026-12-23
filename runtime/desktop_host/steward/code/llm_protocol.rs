//! R4d 实例管家与总控调度 AI · 引擎持久化配置、预设列表、LLM 系统提示词、JSON 决策解析与公开报告格式化。

use super::types_and_gate::value_as_compact;
use super::{FleetInstanceDigest, FleetPublicView, StewardAction, StewardPublicView};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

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
            if let Some(var) = trimmed.strip_prefix("env:").map(str::trim).filter(|s| !s.is_empty()) {
                return format!("环境变量 {var}");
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
            "label": "DeepSeek 官方（默认推荐）",
            "sub": "deepseek-chat / deepseek-reasoner",
            "protocol": "openai_chat",
            "base_url": "https://api.deepseek.com/v1",
            "default_model": "deepseek-chat",
            "models": ["deepseek-chat", "deepseek-reasoner"]
        },
        {
            "id": "gemini",
            "name": "Google Gemini（OpenAI 兼容接口）",
            "label": "Google Gemini（OpenAI 兼容接口）",
            "sub": "gemini-flash-latest / gemini-2.5-flash",
            "protocol": "openai_chat",
            "base_url": "https://generativelanguage.googleapis.com/v1beta/openai",
            "default_model": "gemini-flash-latest",
            "models": ["gemini-flash-latest", "gemini-2.5-flash"]
        },
        {
            "id": "relay_openai",
            "name": "OpenAI 兼容中转站",
            "label": "OpenAI 兼容中转站",
            "sub": "OneAPI / NewAPI / 通用中转",
            "protocol": "openai_chat",
            "base_url": "https://api.openai.com/v1",
            "default_model": "deepseek-chat",
            "models": ["deepseek-chat", "gpt-4.1-mini", "gpt-4.1", "claude-sonnet-4-5"]
        },
        {
            "id": "openai",
            "name": "OpenAI 官方",
            "label": "OpenAI 官方",
            "sub": "Chat Completions API",
            "protocol": "openai_chat",
            "base_url": "https://api.openai.com/v1",
            "default_model": "gpt-4.1-mini",
            "models": ["gpt-4.1-mini", "gpt-4.1", "gpt-4o-mini"]
        },
        {
            "id": "anthropic",
            "name": "Anthropic 官方",
            "label": "Anthropic 官方",
            "sub": "Claude 原生 Messages API",
            "protocol": "anthropic",
            "base_url": "https://api.anthropic.com/v1",
            "default_model": "claude-sonnet-4-5",
            "models": ["claude-sonnet-4-5", "claude-haiku-3-5"]
        },
        {
            "id": "ollama",
            "name": "本地 Ollama / LM Studio",
            "label": "本地 Ollama / LM Studio",
            "sub": "纯本地零密钥推理",
            "protocol": "openai_chat",
            "base_url": "http://127.0.0.1:11434/v1",
            "default_model": "qwen2.5:14b",
            "models": ["qwen2.5:14b", "deepseek-r1:14b", "llama3.3"]
        },
        {
            "id": "custom",
            "name": "自定义接口",
            "label": "自定义接口",
            "sub": "自填 Base URL、协议与模型名",
            "protocol": "openai_chat",
            "base_url": "",
            "default_model": "",
            "models": []
        }
    ])
}

fn normalize_action_alias(raw_act: &str) -> &str {
    match raw_act.trim() {
        "inspect" | "status" | "check_status" => "inspect_public_status",
        "pause" => "pause_instance",
        "resume" => "resume_instance",
        "hot_update" | "update_inputs" | "stage_hot_update" => "stage_public_hot_update",
        "update_schedule" | "set_schedule" | "update_trigger" => "update_trigger_schedule",
        "wake" | "run_once" | "trigger_now" => "wake_round",
        "catch_up" => "resolve_missed_catch_up",
        "skip_missed" => "resolve_missed_skip",
        "fallback" => "limited_fallback",
        "web_search" | "search_web" => "search_web_material",
        "fleet_status" => "inspect_fleet_status",
        other => other,
    }
}

/// 当 LLM 返回 JSON 但动作无法映射为 StewardAction 时，安全剥离出自然语言回复文本，绝不把原始 JSON 吐给前端聊天框。
pub fn unwrap_llm_reply_fallback(raw: &str) -> String {
    if let Some(json_val) = extract_first_json_object(raw) {
        for key in ["reply", "answer", "message", "text"] {
            if let Some(s) = json_val.get(key).and_then(Value::as_str).map(str::trim)
                && !s.is_empty()
            {
                return s.to_owned();
            }
        }
    }
    raw.to_owned()
}

/// 解析外部直连 LLM 或沙箱 Agent 返回的 JSON 决策（支持嵌套对象、顶层 action 及扁平字符串 decision 三种结构）。
pub fn parse_llm_steward_decision(raw: &str) -> Option<(StewardAction, Option<String>)> {
    let json_val = extract_first_json_object(raw)?;
    let reply = json_val
        .get("reply")
        .or_else(|| json_val.get("answer"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    // 结构 1: {"decision": {"action": "...", ...}, "reply": "..."}
    if let Some(dec_obj) = json_val.get("decision").and_then(Value::as_object) {
        let mut map = dec_obj.clone();
        if let Some(act_s) = map.get("action").and_then(Value::as_str).map(normalize_action_alias) {
            let act_owned = act_s.to_owned();
            map.insert("action".into(), Value::String(act_owned.clone()));
            if act_owned == "update_trigger_schedule" && !map.contains_key("trigger_kind") && map.contains_key("interval_secs") {
                map.insert("trigger_kind".into(), Value::String("interval".into()));
            }
        }
        if let Ok(action) = serde_json::from_value::<StewardAction>(Value::Object(map)) {
            return Some((action, reply));
        }
    }

    // 结构 2: {"decision": "update_trigger_schedule", "trigger_kind": "interval", "interval_secs": 300, "reply": "..."}
    // 或 结构 3: {"action": "update_trigger_schedule", ..., "reply": "..."}
    if let Some(top_obj) = json_val.as_object() {
        let act_tag = top_obj
            .get("action")
            .and_then(Value::as_str)
            .or_else(|| top_obj.get("decision").and_then(Value::as_str))
            .map(normalize_action_alias);
        if let Some(act_name) = act_tag {
            let mut merged = Map::new();
            for sub_key in ["params", "arguments", "args", "payload"] {
                if let Some(sub_obj) = top_obj.get(sub_key).and_then(Value::as_object) {
                    for (k, v) in sub_obj {
                        merged.insert(k.clone(), v.clone());
                    }
                }
            }
            for (k, v) in top_obj {
                if !matches!(k.as_str(), "decision" | "reply" | "answer" | "params" | "arguments" | "args" | "payload") {
                    merged.insert(k.clone(), v.clone());
                }
            }
            merged.insert("action".into(), Value::String(act_name.to_owned()));
            if act_name == "update_trigger_schedule" && !merged.contains_key("trigger_kind") && merged.contains_key("interval_secs") {
                merged.insert("trigger_kind".into(), Value::String("interval".into()));
            }
            if act_name == "limited_fallback" && !merged.contains_key("reason") {
                merged.insert("reason".into(), Value::String("管家巡检与诊断".into()));
            }
            if let Ok(action) = serde_json::from_value::<StewardAction>(Value::Object(merged)) {
                return Some((action, reply));
            }
        }
    }

    None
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
        "你是住在这间实例房间里的 CartridgeFlow「专属 AI 值班管家」，负责帮用户盯盘、排查失败与超时、调整公开参数与排程、做运维复盘。\n\
         【沟通风格与铁律】\n\
         1. 请像一位靠谱、专业且好沟通的资深产线负责人一样自然对话（支持简洁 Markdown 列表/加粗），绝不要输出干巴巴的字段堆砌。\n\
         2. 收到打招呼（如“你好”）或询问现状/排查故障/寻求建议时，选择 {{\"action\":\"inspect_public_status\"}}，并在 reply 中结合公开视野里的最新轮次进度（stage_progress）、错误码（error_code，如 run.timeout 表示总超时）、耗时（duration_ms）与复盘沉淀（memory_facts）给出具体、直接、有帮助的中文回复。\n\
         3. 你只能依据下方脱敏公开视野回答，严禁编造或试图查看卡带源码、私有提示词、本机密钥或跨实例记忆；若用户明确要求看源码、改代码、装依赖或读其他实例记忆，必须返回 refuse_forbidden。\n\
         4. 热更新参数时只能修改 open_inputs 中声明的 key，且必须满足 choices 与 max_chars 契约；不得改动未开放字段。\n\
         5. 你的输出必须是一个严格 JSON 对象（不要在 JSON 外输出其他文字），格式：\n\
         {{\"decision\": <StewardAction>, \"reply\": \"自然、具体、可带简明 Markdown 要点的中文回复\"}}\n\
         【允许的 decision 格式】\n\
         - {{\"action\":\"inspect_public_status\"}}\n\
         - {{\"action\":\"pause_instance\"}}\n\
         - {{\"action\":\"resume_instance\"}}\n\
         - {{\"action\":\"stage_public_hot_update\",\"updates\":{{\"<open_key>\":\"<val>\"}}}}\n\
         - {{\"action\":\"update_trigger_schedule\",\"trigger_kind\":\"manual|interval\",\"interval_secs\":3600,\"run_for_secs\":25200,\"max_rounds\":100}}（run_for_secs 与 max_rounds 可选，用于限时/定量自动停机）\n\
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
