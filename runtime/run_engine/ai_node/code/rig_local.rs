//! R2e AI节点适配器 · 本地确定性 Rig Wire / Transport 与有界工具循环执行器。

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
