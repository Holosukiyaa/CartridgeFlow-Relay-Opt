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

/// 可选外部 OpenAI-Compatible 模型配置（仅当宿主显式设置环境变量时启用；未配置时默认离线零付费）。
#[derive(Debug, Clone)]
pub struct ExternalLlmConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl ExternalLlmConfig {
    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("CF_LLM_BASE_URL").ok()?.trim().trim_end_matches('/').to_owned();
        let api_key = std::env::var("CF_LLM_API_KEY").ok()?.trim().to_owned();
        let model = std::env::var("CF_LLM_MODEL").ok()?.trim().to_owned();
        if base_url.is_empty() || api_key.is_empty() || model.is_empty() {
            return None;
        }
        Some(Self { base_url, api_key, model })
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
    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("CF_SEARCH_API_KEY").ok()?.trim().to_owned();
        if api_key.is_empty() {
            return None;
        }
        Some(Self {
            api_key,
            endpoint: "https://api.deepseek.com/anthropic/v1/messages".to_owned(),
            model: "deepseek-flash".to_owned(),
        })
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
    let body_path = std::env::temp_dir().join(format!(
        "cf-relay-http-{}-{seq}.json",
        std::process::id()
    ));
    let body_bytes = serde_json::to_vec(body).map_err(|e| format!("序列化请求体失败：{e}"))?;
    std::fs::write(&body_path, &body_bytes).map_err(|e| format!("写入临时请求体失败：{e}"))?;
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

/// 调用外部 OpenAI-Compatible 聊天补全接口（如 https://mgoole.com/v1 + gpt-6.1-sol）。
pub async fn call_openai_compat_chat_core(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let url = format!("{}/chat/completions", cfg.base_url);
    let auth = format!("Bearer {}", cfg.api_key);
    let payload = json!({
        "model": cfg.model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt}
        ],
        "max_tokens": max_tokens,
        "temperature": 0.7
    });
    let resp = post_json_via_curl(&url, &[("Authorization", &auth)], &payload, 45).await?;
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
