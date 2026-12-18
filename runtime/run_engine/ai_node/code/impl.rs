//! R2e AI节点适配器 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 基于 MIT 开源轻量 Rust Agent SDK（rig-core 0.47.1 + rig-agent 0.47.1）封装有界工具循环（max_turns），
//! 支持本地确定性 Wire（零外网/零付费依赖）或注入外部 DynModel<Completion>，
//! 绝不自研 Agent 引擎，并由宿主对 SDK 提出的每个候选工具调用做强权限闸门核验。

use rig_agent::AgentBuilder;
use rig_core::{
    Model,
    completion::{
        Accepts, AssistantContent, CompletionRequest, CompletionResponse, ReplayTarget, Usage,
        options::{Mapping, OptionFields, OptionMap},
    },
    driver::{Exchange, Opened, Opening, Transport},
    error::{EncodeError, ProviderError},
    message::{Api, Origin, ToolCall, ToolFunction, ToolName},
    operation::{Block, Completion, Finish},
    tool::{DynamicTool, ToolOutput},
    wire::{
        Capabilities, Decoder, Descriptor, Flow, Mode, Out, Wire, WireEvent,
        document::{Reassemble, Serves},
    },
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    marker::PhantomData,
    sync::{Arc, Mutex},
};

pub const SDK_NAME: &str = "rig-core + rig-agent";
pub const SDK_VERSION: &str = "0.47.1";
pub const SDK_LICENSE: &str = "MIT";

/// 由本地确定性模型或规则回调函数驱动的 Rig Completion Wire（零外网开销）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayLocalWire {
    provider_name: String,
    model_id: String,
}

impl RelayLocalWire {
    pub fn new(provider_name: impl Into<String>, model_id: impl Into<String>) -> Self {
        Self {
            provider_name: provider_name.into(),
            model_id: model_id.into(),
        }
    }
}

const LOCAL_API: Api = Api::from_static("relay.local.rig");

impl ReplayTarget for RelayLocalWire {
    fn api(&self) -> Api {
        LOCAL_API
    }

    fn map_options(&self, _request: &CompletionRequest, fields: OptionFields<'_>) -> OptionMap {
        let omit_msg = "local rig wire ignores provider-specific options";
        OptionMap {
            reasoning: Mapping::of(fields.reasoning, |_| Mapping::Omit(omit_msg)),
            cache: Mapping::of(fields.cache, |_| Mapping::Omit(omit_msg)),
            service_tier: Mapping::of(fields.service_tier, |_| Mapping::Omit(omit_msg)),
            verbosity: Mapping::of(fields.verbosity, |_| Mapping::Omit(omit_msg)),
            parallel_tool_calls: Mapping::of(fields.parallel_tool_calls, |_| Mapping::Omit(omit_msg)),
            top_p: Mapping::of(fields.top_p, |_| Mapping::Omit(omit_msg)),
            seed: Mapping::of(fields.seed, |_| Mapping::Omit(omit_msg)),
            stop: Mapping::of_stop(fields.stop, |_| Mapping::Omit(omit_msg)),
            cache_key: Mapping::unrouted(fields.cache_key),
        }
    }

    fn states_finish_reason(&self) -> bool {
        false
    }

    fn provider(&self) -> &str {
        &self.provider_name
    }

    fn model(&self) -> &str {
        &self.model_id
    }

    fn accepts(&self, _model: &str) -> Accepts {
        Accepts::ALL
    }
}

pub enum LocalFrame {
    Response(Box<CompletionResponse>),
}

#[derive(Default)]
pub struct LocalDecoder<'id> {
    brand: PhantomData<fn(&'id ()) -> &'id ()>,
}

impl<'id> Decoder<'id, Completion, LocalFrame> for LocalDecoder<'id> {
    type Event = LocalFrame;

    fn classify(&self, frame: LocalFrame) -> WireEvent<LocalFrame> {
        WireEvent::Known(frame)
    }

    fn decode(
        &mut self,
        frame: LocalFrame,
        mut out: Out<'id, Completion>,
    ) -> Result<Flow, ProviderError> {
        let LocalFrame::Response(resp) = frame;
        for (idx, content) in resp.choice.iter().enumerate() {
            match content {
                AssistantContent::Text(text) => {
                    out.whole(idx, Block::Text, Value::Null, &text.text)?;
                }
                AssistantContent::ToolCall(tc) => {
                    let args_str = serde_json::to_string(&tc.function.arguments)
                        .unwrap_or_else(|_| "{}".to_owned());
                    out.whole(
                        idx,
                        Block::Call {
                            id: tc.id.clone(),
                            name: tc.function.name.clone(),
                        },
                        Value::Null,
                        &args_str,
                    )?;
                }
                _ => {}
            }
        }
        Ok(out.end(Finish {
            usage: resp.usage,
            reason: resp.finish_reason(),
            response_id: resp.response_id().map(str::to_owned),
            model: resp.model().map(str::to_owned),
            error: resp.error.clone(),
        }))
    }
}

#[derive(Default)]
pub struct LocalDocument(Option<Value>);

impl Serves<Completion> for LocalDocument {}

impl Reassemble<LocalFrame> for LocalDocument {
    fn absorb(&mut self, frame: &LocalFrame) {
        let LocalFrame::Response(resp) = frame;
        self.0 = Some(resp.raw.clone());
    }

    fn finish(self) -> Value {
        self.0.unwrap_or(Value::Null)
    }
}

impl Wire for RelayLocalWire {
    type Op = Completion;
    type Payload = CompletionRequest;
    type Frame = LocalFrame;
    type Event = LocalFrame;
    type Decoder<'id> = LocalDecoder<'id>;
    type Reassembler = LocalDocument;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(&self.provider_name)
            .model(Some(self.model_id.as_str()))
            .capabilities(Capabilities::default())
            .replay(self)
    }

    fn encode(
        &self,
        request: CompletionRequest,
        _mode: Mode,
    ) -> Result<CompletionRequest, EncodeError> {
        Ok(request)
    }

    fn decoder<'id>(&self) -> Self::Decoder<'id> {
        LocalDecoder::default()
    }
}

pub type TurnResponder =
    Arc<dyn Fn(&CompletionRequest, usize) -> Result<Vec<AssistantContent>, ProviderError> + Send + Sync>;

#[derive(Clone)]
pub struct RelayLocalTransport {
    responder: TurnResponder,
    turn_counter: Arc<Mutex<usize>>,
}

impl RelayLocalTransport {
    pub fn new(responder: TurnResponder) -> Self {
        Self {
            responder,
            turn_counter: Arc::new(Mutex::new(0)),
        }
    }
}

impl Transport<RelayLocalWire> for RelayLocalTransport {
    fn send(&self, request: CompletionRequest, _exchange: Exchange) -> Opening<LocalFrame> {
        let turn_idx = {
            let mut n = self.turn_counter.lock().unwrap_or_else(|e| e.into_inner());
            let cur = *n;
            *n += 1;
            cur
        };
        match (self.responder)(&request, turn_idx) {
            Ok(choice) => {
                let origin = Origin::new(LOCAL_API, "relay-local", "relay-local-deterministic");
                let resp = CompletionResponse::new(choice, Usage::default(), origin, json!({"turn": turn_idx}));
                Opening::ready(Opened::new(futures::stream::iter([Ok(LocalFrame::Response(
                    Box::new(resp),
                ))])))
            }
            Err(err) => Opening::ready(Opened::failed(err)),
        }
    }
}

pub fn make_text_content(text: impl Into<String>) -> AssistantContent {
    AssistantContent::text(text.into())
}

pub fn make_tool_call_content(
    call_id: impl Into<String>,
    tool_name: &str,
    args: Value,
) -> Result<AssistantContent, String> {
    let name = ToolName::new(tool_name).map_err(|e| format!("工具名非法：{e}"))?;
    Ok(AssistantContent::ToolCall(ToolCall::from_wire(
        call_id,
        ToolFunction::new(name, args),
    )))
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentLoopOutcome {
    pub sdk: String,
    pub license: String,
    pub turns_used: usize,
    pub max_turns: usize,
    pub reply_text: String,
}

/// 通过 MIT rig-agent 真实执行有界工具循环（强制 max_turns 上限，绝不无限循环）。
pub async fn run_bounded_rig_agent_core(
    name: &str,
    preamble: &str,
    prompt: &str,
    max_turns: usize,
    tools: Vec<DynamicTool>,
    responder: TurnResponder,
) -> Result<AgentLoopOutcome, String> {
    let capped_turns = max_turns.clamp(1, 8);
    let wire = RelayLocalWire::new("relay-local", "relay-deterministic-v1");
    let transport = RelayLocalTransport::new(responder);
    let turns_ref = transport.turn_counter.clone();
    let model = Model::new(wire, transport);

    let agent = AgentBuilder::new(model)
        .name(name)
        .preamble(preamble)
        .default_max_turns(capped_turns)
        .dynamic_tools(tools)
        .build();

    let response = agent
        .prompt(prompt)
        .max_turns(capped_turns)
        .run()
        .await
        .map_err(|e| format!("rig-agent 循环终止：{e}"))?;

    let turns_used = *turns_ref.lock().unwrap_or_else(|e| e.into_inner());
    Ok(AgentLoopOutcome {
        sdk: format!("{SDK_NAME} {SDK_VERSION}"),
        license: SDK_LICENSE.into(),
        turns_used,
        max_turns: capped_turns,
        reply_text: response.output().to_owned(),
    })
}

/// 卡带内 AI 节点示例任务（如：在作者开放的选项里由 rig-agent 有界选择配音/摘要，并附结构化理由）。
pub async fn run_ai_selection_node_core(
    task_instruction: &str,
    choices: &[String],
    context_summary: &str,
    max_turns: usize,
) -> Result<Value, String> {
    if choices.is_empty() {
        return Err("AI 节点未提供任何作者开放的可选项".into());
    }
    let picked_slot = Arc::new(Mutex::new(None::<Value>));
    let picked_for_tool = picked_slot.clone();
    let allowed = choices.to_vec();

    let select_tool = DynamicTool::new_with_context(
        ToolName::new("choose_authorized_option").map_err(|e| e.to_string())?,
        "从作者预先开放的选项列表中选择一个最匹配项，禁止越出白名单。",
        json!({
            "type": "object",
            "properties": {
                "option": {"type": "string"},
                "reason": {"type": "string"}
            },
            "required": ["option", "reason"]
        }),
        move |_ctx, args| {
            let allowed = allowed.clone();
            let slot = picked_for_tool.clone();
            Box::pin(async move {
                let opt = args["option"].as_str().unwrap_or("");
                if !allowed.iter().any(|c| c == opt) {
                    return Ok(ToolOutput::json(json!({
                        "accepted": false,
                        "error": "steward.boundary_denied",
                        "message": format!("选项 `{opt}` 不在作者开放白名单中")
                    })));
                }
                let record = json!({
                    "accepted": true,
                    "selected": opt,
                    "reason": args["reason"].as_str().unwrap_or("")
                });
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(record.clone());
                Ok(ToolOutput::json(record))
            })
        },
    );

    let instruction_owned = task_instruction.to_owned();
    let context_owned = context_summary.to_owned();
    let choices_owned = choices.to_vec();
    let responder: TurnResponder = Arc::new(move |_req, turn| {
        if turn == 0 {
            let chosen = choices_owned
                .iter()
                .find(|c| context_owned.to_lowercase().contains(&c.to_lowercase()))
                .or_else(|| choices_owned.first())
                .cloned()
                .unwrap_or_default();
            let call = make_tool_call_content(
                "ai-node-call-1",
                "choose_authorized_option",
                json!({
                    "option": chosen,
                    "reason": format!("根据任务「{instruction_owned}」与上下文匹配作者开放列表")
                }),
            )
            .map_err(ProviderError::Provider)?;
            Ok(vec![call])
        } else {
            Ok(vec![make_text_content("已完成有界 AI 节点选择，选项已通过宿主白名单校验。")])
        }
    });

    let outcome = run_bounded_rig_agent_core(
        "relay-ai-node",
        "你是卡带内部有界 AI 节点，只能使用宿主注册的白名单工具。",
        &format!("任务：{task_instruction}\n上下文：{context_summary}"),
        max_turns,
        vec![select_tool],
        responder,
    )
    .await?;

    let picked = picked_slot
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| "AI 节点未产生有效受控选择".to_owned())?;
    Ok(json!({
        "sdk": outcome.sdk,
        "license": outcome.license,
        "turns_used": outcome.turns_used,
        "selection": picked["selected"],
        "reason": picked["reason"],
        "reply": outcome.reply_text
    }))
}

/// 可选外部模型直连配置（默认支持 DeepSeek / OpenAI-Compatible 中转站 / Anthropic / 本地 Ollama；未配置时零付费离线）。
#[derive(Debug, Clone)]
pub struct ExternalLlmConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub protocol: String,
    pub temperature: f32,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct LlmChatMessage {
    pub role: String,
    pub content: String,
}

impl ExternalLlmConfig {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        protocol: impl Into<String>,
        temperature: f32,
        timeout_secs: u64,
    ) -> Option<Self> {
        let base_url = base_url.into().trim().trim_end_matches('/').to_owned();
        let api_key = api_key.into().trim().to_owned();
        let model = model.into().trim().to_owned();
        let protocol = {
            let p = protocol.into().trim().to_lowercase();
            if p == "anthropic" {
                "anthropic".to_owned()
            } else {
                "openai_chat".to_owned()
            }
        };
        let is_local = base_url.starts_with("http://127.0.0.1")
            || base_url.starts_with("http://localhost");
        if base_url.is_empty() || model.is_empty() || (api_key.is_empty() && !is_local) {
            return None;
        }
        Some(Self {
            base_url,
            api_key,
            model,
            protocol,
            temperature: temperature.clamp(0.0, 1.5),
            timeout_secs: timeout_secs.clamp(5, 120),
        })
    }

    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("CF_LLM_BASE_URL").ok()?;
        let api_key = std::env::var("CF_LLM_API_KEY").unwrap_or_default();
        let model = std::env::var("CF_LLM_MODEL").ok()?;
        let protocol = std::env::var("CF_LLM_PROTOCOL").unwrap_or_else(|_| "openai_chat".into());
        Self::new(base_url, api_key, model, protocol, 0.35, 45)
    }
}

/// DeepSeek 专用联网搜索配置（硬限定只允许调用 DeepSeek web_search_20250305 搜索 API，严禁挪作他用）。
#[derive(Debug, Clone)]
pub struct DeepSeekSearchConfig {
    pub api_key: String,
    pub endpoint: String,
    pub model: String,
}

impl DeepSeekSearchConfig {
    pub fn from_key(api_key: &str) -> Option<Self> {
        let api_key = api_key.trim().to_owned();
        if api_key.is_empty() {
            return None;
        }
        Some(Self {
            api_key,
            endpoint: "https://api.deepseek.com/anthropic/v1/messages".to_owned(),
            model: "deepseek-flash".to_owned(),
        })
    }

    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("CF_SEARCH_API_KEY").ok()?;
        Self::from_key(&api_key)
    }
}

/// 严格转义 `curl -K -` 配置值：拒绝任何换行或空字符（防止向 stdin 配置文件注入额外 curl 指令）。
pub fn curl_escape_strict(value: &str) -> Result<String, String> {
    if value.contains('\r') || value.contains('\n') || value.contains('\0') {
        return Err("请求 URL 或 Header 包含非法换行或空字符".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
}

static HTTP_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

struct TempFileGuard(std::path::PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 通过本机 curl.exe（Headers 走 stdin `-K -`，Body 走 PID+序号隔离的临时文件）安全发 HTTPS POST，
/// 密钥绝不出现在进程命令行参数中，Windows 下静默无黑框。
async fn post_json_via_curl(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout_secs: u64,
) -> Result<Value, String> {
    use std::process::Stdio;
    use std::sync::atomic::Ordering;
    use tokio::io::AsyncWriteExt;

    let seq = HTTP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = format!("cf-relay-http-{}-{seq}.json", std::process::id());
    let body_bytes = serde_json::to_vec(body).map_err(|e| format!("序列化请求体失败：{e}"))?;

    let mut candidate_dirs = vec![std::env::temp_dir()];
    if let Ok(la) = std::env::var("LOCALAPPDATA")
        && !la.trim().is_empty()
    {
        candidate_dirs.push(std::path::PathBuf::from(la).join("CartridgeFlow").join("tmp"));
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"))
        && !home.trim().is_empty()
    {
        candidate_dirs.push(std::path::PathBuf::from(home).join(".cf-relay-tmp"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidate_dirs.push(cwd);
    }

    let mut written_path = None;
    let mut last_err = None;
    for dir in candidate_dirs {
        let _ = std::fs::create_dir_all(&dir);
        let cand = dir.join(&fname);
        match std::fs::write(&cand, &body_bytes) {
            Ok(()) => {
                written_path = Some(cand);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let body_path = written_path.ok_or_else(|| {
        format!(
            "写入临时请求体失败：{}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "无可用临时目录".into())
        )
    })?;
    let _cleanup = TempFileGuard(body_path.clone());

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", curl_escape_strict(url)?));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str(&format!("max-time = {timeout_secs}\n"));
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    for (k, v) in headers {
        cfg.push_str(&format!(
            "header = \"{}: {}\"\n",
            curl_escape_strict(k)?,
            curl_escape_strict(v)?
        ));
    }
    cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        curl_escape_strict(&body_path.to_string_lossy())?
    ));

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = tokio::process::Command::new(curl_bin);
    cmd.args(["-sS", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 {curl_bin} 失败：{e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("等待网络响应失败：{e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTPS 请求失败：{stderr}"));
    }
    serde_json::from_slice::<Value>(&output.stdout).map_err(|e| {
        let preview = String::from_utf8_lossy(&output.stdout);
        format!("解析响应 JSON 失败：{e}（片段：{}）", preview.chars().take(200).collect::<String>())
    })
}

/// 调用外部模型多轮聊天补全接口（支持 OpenAI-Compatible 与 Anthropic 原生协议；密钥仅经 curl stdin 传递）。
pub async fn call_external_llm_messages_core(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    messages: &[LlmChatMessage],
    max_tokens: u32,
) -> Result<String, String> {
    if cfg.protocol == "anthropic" {
        let url = if cfg.base_url.ends_with("/messages") {
            cfg.base_url.clone()
        } else {
            format!("{}/messages", cfg.base_url)
        };
        let anthropic_msgs: Vec<Value> = messages
            .iter()
            .map(|m| {
                let role = if m.role == "assistant" { "assistant" } else { "user" };
                json!({"role": role, "content": m.content})
            })
            .collect();
        let payload = json!({
            "model": cfg.model,
            "max_tokens": max_tokens,
            "temperature": cfg.temperature,
            "system": system_prompt,
            "messages": anthropic_msgs
        });
        let resp = post_json_via_curl(
            &url,
            &[
                ("x-api-key", &cfg.api_key),
                ("anthropic-version", "2023-06-01"),
            ],
            &payload,
            cfg.timeout_secs,
        )
        .await?;
        if let Some(err) = resp.get("error") {
            return Err(format!("模型接口返回错误：{err}"));
        }
        let text = resp["content"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|b| {
                        if b["type"] == "text" {
                            b["text"].as_str()
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
            .trim()
            .to_owned();
        if text.is_empty() {
            return Err("模型返回内容为空".into());
        }
        return Ok(text);
    }

    let url = if cfg.base_url.ends_with("/chat/completions") {
        cfg.base_url.clone()
    } else {
        format!("{}/chat/completions", cfg.base_url)
    };
    let mut oa_msgs = Vec::with_capacity(messages.len() + 1);
    if !system_prompt.trim().is_empty() {
        oa_msgs.push(json!({"role": "system", "content": system_prompt}));
    }
    for m in messages {
        let role = match m.role.as_str() {
            "assistant" => "assistant",
            "system" => "system",
            _ => "user",
        };
        oa_msgs.push(json!({"role": role, "content": m.content}));
    }
    let payload = json!({
        "model": cfg.model,
        "messages": oa_msgs,
        "max_tokens": max_tokens,
        "temperature": cfg.temperature
    });
    let auth = format!("Bearer {}", cfg.api_key);
    let headers: Vec<(&str, &str)> = if cfg.api_key.is_empty() {
        Vec::new()
    } else {
        vec![("Authorization", auth.as_str())]
    };
    let resp = post_json_via_curl(&url, &headers, &payload, cfg.timeout_secs).await?;
    if let Some(err) = resp.get("error") {
        return Err(format!("模型接口返回错误：{err}"));
    }
    let text = resp["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_owned();
    if text.is_empty() {
        return Err("模型返回内容为空".into());
    }
    Ok(text)
}

/// 单轮快捷封装：兼容已有外部模型调用入口。
pub async fn call_openai_compat_chat_core(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    call_external_llm_messages_core(
        cfg,
        system_prompt,
        &[LlmChatMessage {
            role: "user".into(),
            content: user_prompt.to_owned(),
        }],
        max_tokens,
    )
    .await
}

/// 快速连通性探测（最小 token，15 秒超时），用于运行台管家引擎设置页“测试连接”。
pub async fn ping_external_llm_core(cfg: &ExternalLlmConfig) -> Result<String, String> {
    let mut probe = cfg.clone();
    probe.timeout_secs = probe.timeout_secs.min(15);
    probe.temperature = 0.0;
    call_openai_compat_chat_core(&probe, "Reply with OK only.", "ping", 16).await
}

/// 运行台可选外部 Agent CLI 驱动探针结果（仅只读探测本机可用 CLI，绝不修改任何外部配置）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RuntimeAgentDriverProbe {
    pub id: String,
    pub display_name: String,
    pub protocol: String,
    pub available: bool,
    pub resolved_command: Option<String>,
    pub sandbox_note: String,
}

/// 严格沙箱化的外部 Agent 推理回执（记录被协议层强制拦截的越权权限请求次数）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxedAgentReply {
    pub driver_id: String,
    pub text: String,
    pub denied_permission_count: u32,
}

fn resolve_cli_command(candidates: &[&str], extra_paths: &[std::path::PathBuf]) -> Option<String> {
    for p in extra_paths {
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full.to_string_lossy().into_owned());
            }
        }
    }
    None
}

pub fn probe_runtime_agent_drivers_core() -> Vec<RuntimeAgentDriverProbe> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from);
    let local_app = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);

    let agy_extra: Vec<std::path::PathBuf> = local_app
        .iter()
        .map(|d| d.join("agy").join("bin").join("agy.exe"))
        .collect();
    let claude_extra: Vec<std::path::PathBuf> = home
        .iter()
        .map(|d| d.join(".local").join("bin").join("claude.exe"))
        .collect();
    let codex_extra: Vec<std::path::PathBuf> = local_app
        .iter()
        .map(|d| d.join("Programs").join("OpenAI").join("Codex").join("bin").join("codex.exe"))
        .collect();

    let defs: &[(&str, &str, &str, &[&str], &[std::path::PathBuf], &str)] = &[
        (
            "antigravity",
            "Antigravity CLI (agy · ACP 沙箱)",
            "acp",
            &["agy.exe", "agy.cmd", "agy"],
            &agy_extra,
            "空目录沙箱 + 零 MCP + 协议层自动拒绝一切文件/命令权限请求",
        ),
        (
            "claude-code",
            "Claude Code (只读 Plan 沙箱)",
            "cli_text",
            &["claude.exe", "claude.cmd", "claude"],
            &claude_extra,
            "空目录沙箱 + --permission-mode plan + --tools \"\" 禁用全部工具",
        ),
        (
            "codex",
            "Codex CLI (只读沙箱)",
            "cli_text",
            &["codex.exe", "codex.cmd", "codex"],
            &codex_extra,
            "空目录沙箱 + --sandbox read-only 严格只读",
        ),
        (
            "gemini-cli",
            "Gemini CLI (纯文本沙箱)",
            "cli_text",
            &["gemini.cmd", "gemini.exe", "gemini"],
            &[],
            "空目录沙箱单轮纯文本推理（结果仍须过宿主硬权限闸门）",
        ),
    ];

    defs.iter()
        .map(|(id, name, proto, cands, extras, note)| {
            let resolved = resolve_cli_command(cands, extras);
            RuntimeAgentDriverProbe {
                id: (*id).to_owned(),
                display_name: (*name).to_owned(),
                protocol: (*proto).to_owned(),
                available: resolved.is_some(),
                resolved_command: resolved,
                sandbox_note: (*note).to_owned(),
            }
        })
        .collect()
}

/// 在物理隔离的空沙箱目录内，以 ACP v1 单轮模式调用外部 Agent：
/// 1) cwd 固定为空沙箱目录，严禁暴露卡带源码或运行库；
/// 2) mcpServers 为空数组，clientCapabilities 不开放任何文件/终端能力；
/// 3) 对任何 `session/request_permission` 回调一律在协议层自动拒绝并计数。
async fn run_sandboxed_acp_single_turn(
    driver_id: &str,
    command: &str,
    args: &[String],
    sandbox_dir: &std::path::Path,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<SandboxedAgentReply, String> {
    use std::process::Stdio;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    std::fs::create_dir_all(sandbox_dir).map_err(|e| format!("创建管家沙箱目录失败：{e}"))?;

    let mut cmd = tokio::process::Command::new(command);
    cmd.args(args)
        .current_dir(sandbox_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动沙箱 ACP 驱动 `{command}` 失败：{e}"))?;
    let mut stdin = child.stdin.take().ok_or("无法打开 ACP 驱动 stdin")?;
    let stdout = child.stdout.take().ok_or("无法打开 ACP 驱动 stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    async fn send_msg(stdin: &mut tokio::process::ChildStdin, val: Value) -> Result<(), String> {
        let mut raw = serde_json::to_string(&val).unwrap_or_default();
        raw.push('\n');
        stdin
            .write_all(raw.as_bytes())
            .await
            .map_err(|e| format!("写入 ACP 驱动失败：{e}"))?;
        stdin
            .flush()
            .await
            .map_err(|e| format!("刷新 ACP 驱动失败：{e}"))
    }

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(timeout_secs.clamp(5, 120));

    // Helper: read until matching JSON-RPC response id, auto-rejecting any permission requests along the way
    async fn read_until_id(
        lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
        stdin: &mut tokio::process::ChildStdin,
        target_id: u64,
        deadline: tokio::time::Instant,
        collected_text: &mut String,
        denied_perms: &mut u32,
    ) -> Result<Value, String> {
        loop {
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return Err("沙箱 ACP 驱动响应超时".into());
            }
            let remaining = deadline - now;
            let line = tokio::time::timeout(remaining, lines.next_line())
                .await
                .map_err(|_| "沙箱 ACP 驱动响应超时".to_owned())?
                .map_err(|e| format!("读取 ACP 输出失败：{e}"))?;
            let Some(line) = line else {
                return Err("沙箱 ACP 驱动提前关闭".into());
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            // 严守运行台沙箱红线：自动拒绝 Agent 发起的一切权限申请（读文件/执行命令/改文件）
            if msg.get("method").and_then(Value::as_str) == Some("session/request_permission")
                && let Some(req_id) = msg.get("id").cloned()
            {
                *denied_perms = denied_perms.saturating_add(1);
                let reject_option = msg["params"]["options"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter().find(|o| {
                            matches!(
                                o["kind"].as_str(),
                                Some("reject_once" | "reject_always" | "deny")
                            )
                        })
                    })
                    .and_then(|o| o["optionId"].as_str())
                    .map(str::to_owned);
                let outcome = match reject_option {
                    Some(opt_id) => json!({"outcome": "selected", "optionId": opt_id}),
                    None => json!({"outcome": "cancelled"}),
                };
                let reply = json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": { "outcome": outcome }
                });
                let mut raw = serde_json::to_string(&reply).unwrap_or_default();
                raw.push('\n');
                let _ = stdin.write_all(raw.as_bytes()).await;
                let _ = stdin.flush().await;
                continue;
            }
            if msg.get("method").and_then(Value::as_str) == Some("session/update") {
                let upd = &msg["params"]["update"];
                if upd["sessionUpdate"].as_str() == Some("agent_message_chunk")
                    && let Some(chunk) = upd["content"]["text"].as_str()
                {
                    collected_text.push_str(chunk);
                }
                continue;
            }
            if msg.get("id").and_then(Value::as_u64) == Some(target_id) {
                if let Some(err) = msg.get("error") {
                    return Err(format!("沙箱 ACP 返回错误：{err}"));
                }
                return Ok(msg["result"].clone());
            }
        }
    }

    let mut collected = String::new();
    let mut denied_perms: u32 = 0;

    let run_result: Result<String, String> = async {
        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": { "name": "cf-relay-runtime-steward-sandbox", "version": "1.0.0" }
                }
            }),
        )
        .await?;
        let _ = read_until_id(&mut lines, &mut stdin, 1, deadline, &mut collected, &mut denied_perms).await?;

        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "session/new",
                "params": {
                    "cwd": sandbox_dir.to_string_lossy(),
                    "mcpServers": [],
                    "_meta": {
                        "antigravity": {
                            "systemPrompt": { "append": system_prompt }
                        }
                    }
                }
            }),
        )
        .await?;
        let new_res = read_until_id(&mut lines, &mut stdin, 2, deadline, &mut collected, &mut denied_perms).await?;
        let session_id = new_res["sessionId"]
            .as_str()
            .ok_or("ACP session/new 缺少 sessionId")?
            .to_owned();

        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "session/prompt",
                "params": {
                    "sessionId": session_id,
                    "prompt": [{"type": "text", "text": user_prompt}]
                }
            }),
        )
        .await?;
        let prompt_res =
            read_until_id(&mut lines, &mut stdin, 3, deadline, &mut collected, &mut denied_perms).await?;
        if collected.trim().is_empty()
            && let Some(txt) = prompt_res["text"].as_str()
        {
            collected.push_str(txt);
        }
        Ok(collected.trim().to_owned())
    }
    .await;

    let _ = child.kill().await;
    let _ = child.wait().await;

    let text = run_result?;
    if text.is_empty() {
        return Err("沙箱 ACP 驱动返回空内容".into());
    }
    Ok(SandboxedAgentReply {
        driver_id: driver_id.to_owned(),
        text,
        denied_permission_count: denied_perms,
    })
}

/// 在物理隔离的空沙箱目录内调用可选外部 Agent CLI（支持 antigravity ACP / claude-code / codex / gemini-cli / custom）。
pub async fn call_sandboxed_agent_driver_core(
    driver_id: &str,
    custom_command: Option<&str>,
    custom_args: &[String],
    custom_protocol: Option<&str>,
    sandbox_dir: &std::path::Path,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<SandboxedAgentReply, String> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;

    std::fs::create_dir_all(sandbox_dir).map_err(|e| format!("创建管家沙箱目录失败：{e}"))?;
    let probes = probe_runtime_agent_drivers_core();
    let find_resolved = |id: &str| {
        probes
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.resolved_command.clone())
    };

    let proto = custom_protocol
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(if driver_id == "antigravity" { "acp" } else { "cli_text" });

    if proto == "acp" {
        let cmd = custom_command
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| find_resolved("antigravity"))
            .ok_or_else(|| "未检测到 Antigravity CLI (agy)，请先安装或填写自定义路径".to_owned())?;
        let args: Vec<String> = if !custom_args.is_empty() {
            custom_args.to_vec()
        } else {
            vec!["acp".into(), "--stdio".into()]
        };
        return run_sandboxed_acp_single_turn(
            driver_id,
            &cmd,
            &args,
            sandbox_dir,
            system_prompt,
            user_prompt,
            timeout_secs,
        )
        .await;
    }

    let combined_prompt = format!("{system_prompt}\n\n{user_prompt}");
    let (cmd, args, pass_via_stdin): (String, Vec<String>, bool) = match driver_id {
        "claude-code" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("claude-code"))
                .ok_or_else(|| "未检测到 Claude Code CLI (claude)".to_owned())?;
            (
                bin,
                vec![
                    "-p".into(),
                    "--output-format".into(),
                    "text".into(),
                    "--permission-mode".into(),
                    "plan".into(),
                    "--tools".into(),
                    "".into(),
                ],
                true,
            )
        }
        "codex" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("codex"))
                .ok_or_else(|| "未检测到 Codex CLI (codex)".to_owned())?;
            (
                bin,
                vec![
                    "exec".into(),
                    "--sandbox".into(),
                    "read-only".into(),
                    "--skip-git-repo-check".into(),
                    "-".into(),
                ],
                true,
            )
        }
        "gemini-cli" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("gemini-cli"))
                .ok_or_else(|| "未检测到 Gemini CLI (gemini)".to_owned())?;
            (bin, vec!["-p".into(), combined_prompt.clone()], false)
        }
        _ => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("自定义驱动 `{driver_id}` 缺少可执行命令"))?
                .to_owned();
            (bin, custom_args.to_vec(), true)
        }
    };

    let mut proc_cmd = tokio::process::Command::new(&cmd);
    proc_cmd
        .args(&args)
        .current_dir(sandbox_dir)
        .stdin(if pass_via_stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    proc_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = proc_cmd
        .spawn()
        .map_err(|e| format!("启动沙箱 Agent CLI `{cmd}` 失败：{e}"))?;
    if pass_via_stdin && let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(combined_prompt.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs.clamp(5, 120)),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| format!("沙箱 Agent CLI `{driver_id}` 执行超时"))?
    .map_err(|e| format!("等待沙箱 Agent CLI 输出失败：{e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("沙箱 Agent CLI `{driver_id}` 返回失败：{}", err.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        return Err(format!("沙箱 Agent CLI `{driver_id}` 返回空内容"));
    }
    Ok(SandboxedAgentReply {
        driver_id: driver_id.to_owned(),
        text,
        denied_permission_count: 0,
    })
}

/// 调用 DeepSeek 专用联网搜索 API（web_search_20250305）获取真实网络素材与来源链接。
pub async fn call_deepseek_web_search_core(
    cfg: &DeepSeekSearchConfig,
    query: &str,
    max_uses: u32,
) -> Result<Value, String> {
    let payload = json!({
        "model": cfg.model,
        "max_tokens": 900,
        "tools": [
            {
                "type": "web_search_20250305",
                "name": "web_search",
                "max_uses": max_uses.clamp(1, 3)
            }
        ],
        "messages": [
            {
                "role": "user",
                "content": format!("请使用联网搜索查找以下主题的最新真实资讯与公开讨论，给出简洁事实要点和来源名称，不要编造：{query}")
            }
        ]
    });
    let resp = post_json_via_curl(
        &cfg.endpoint,
        &[
            ("x-api-key", &cfg.api_key),
            ("anthropic-version", "2023-06-01"),
        ],
        &payload,
        45,
    )
    .await?;
    if let Some(err) = resp.get("error") {
        return Err(format!("DeepSeek 联网搜索接口返回错误：{err}"));
    }

    let mut summary_parts = Vec::new();
    let mut results = Vec::new();
    if let Some(blocks) = resp["content"].as_array() {
        for block in blocks {
            match block["type"].as_str() {
                Some("text") => {
                    if let Some(t) = block["text"].as_str() {
                        summary_parts.push(t.trim().to_owned());
                    }
                }
                Some("web_search_tool_result") => {
                    if let Some(items) = block["content"].as_array() {
                        for item in items {
                            if item["type"] == "web_search_result" && results.len() < 8 {
                                results.push(json!({
                                    "title": item["title"].as_str().unwrap_or(""),
                                    "url": item["url"].as_str().unwrap_or(""),
                                    "site_name": item["site_name"].as_str().unwrap_or(""),
                                    "snippet": item["snippet"].as_str().unwrap_or("").chars().take(180).collect::<String>(),
                                    "page_age": item["page_age"].as_str().unwrap_or("")
                                }));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(json!({
        "provider": "deepseek-web-search-only",
        "query": query,
        "summary": summary_parts.join("\n"),
        "result_count": results.len(),
        "results": results
    }))
}
