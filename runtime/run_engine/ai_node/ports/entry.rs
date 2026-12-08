//! R2e AI节点适配器 · 连接入口：把 MIT rig-core + rig-agent 有界循环暴露给卡带 AI 节点与实例管家(R4d)，并接入 B5 轨迹。

#[path = "../code/impl.rs"]
mod actual;

use crate::telemetry::TraceCollector;
use rig_core::tool::DynamicTool;
use serde_json::{Value, json};

pub use actual::{
    AgentLoopOutcome, DeepSeekSearchConfig, ExternalLlmConfig, SDK_LICENSE, SDK_NAME, SDK_VERSION,
    TurnResponder, curl_escape_strict, make_text_content, make_tool_call_content,
};

const CODE_PATH: &str = "runtime/run_engine/ai_node/code/impl.rs";

pub async fn run_bounded_agent(
    agent_name: &str,
    preamble: &str,
    prompt: &str,
    max_turns: usize,
    tools: Vec<DynamicTool>,
    responder: TurnResponder,
    trace: Option<&TraceCollector>,
) -> Result<AgentLoopOutcome, String> {
    if let Some(t) = trace {
        t.enter(
            "R2e",
            CODE_PATH,
            json!({
                "agent": agent_name,
                "sdk": format!("{SDK_NAME} {SDK_VERSION}"),
                "max_turns": max_turns
            }),
        );
    }
    let res = actual::run_bounded_rig_agent_core(
        agent_name, preamble, prompt, max_turns, tools, responder,
    )
    .await;
    if let Some(t) = trace {
        match &res {
            Ok(out) => t.exit(
                "R2e",
                CODE_PATH,
                json!({"turns_used": out.turns_used, "sdk": out.sdk, "license": out.license}),
            ),
            Err(e) => t.fail("R2e", CODE_PATH, "R2e", "ai.loop_failed", e),
        }
    }
    res
}

pub async fn run_ai_selection_node(
    task_instruction: &str,
    choices: &[String],
    context_summary: &str,
    max_turns: usize,
    trace: Option<&TraceCollector>,
) -> Result<Value, String> {
    if let Some(t) = trace {
        t.enter(
            "R2e",
            CODE_PATH,
            json!({"mode": "ai_selection_node", "choices": choices.len()}),
        );
    }
    let res = actual::run_ai_selection_node_core(task_instruction, choices, context_summary, max_turns).await;
    if let Some(t) = trace {
        match &res {
            Ok(val) => t.exit("R2e", CODE_PATH, json!({"selected": val["selection"]})),
            Err(e) => t.fail("R2e", CODE_PATH, "R2e", "ai.node_failed", e),
        }
    }
    res
}

/// 当宿主配置了 CF_LLM_BASE_URL / CF_LLM_API_KEY / CF_LLM_MODEL 时，调用真实外部模型（如 gpt-6.1-sol）。
pub async fn call_external_llm(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    trace: Option<&TraceCollector>,
) -> Result<String, String> {
    if let Some(t) = trace {
        t.enter("R2e", CODE_PATH, json!({"mode": "external_llm", "model": cfg.model}));
    }
    let res = actual::call_openai_compat_chat_core(cfg, system_prompt, user_prompt, max_tokens).await;
    if let Some(t) = trace {
        match &res {
            Ok(text) => t.exit("R2e", CODE_PATH, json!({"model": cfg.model, "chars": text.chars().count()})),
            Err(e) => t.fail("R2e", CODE_PATH, "R2e", "ai.external_llm_failed", e),
        }
    }
    res
}

/// 调用 DeepSeek 专用联网搜索 API（只允许用于网络检索素材）。
pub async fn call_deepseek_search(
    cfg: &DeepSeekSearchConfig,
    query: &str,
    max_uses: u32,
    trace: Option<&TraceCollector>,
) -> Result<Value, String> {
    if let Some(t) = trace {
        t.enter("R2e", CODE_PATH, json!({"mode": "deepseek_web_search", "query": query}));
    }
    let res = actual::call_deepseek_web_search_core(cfg, query, max_uses).await;
    if let Some(t) = trace {
        match &res {
            Ok(val) => t.exit("R2e", CODE_PATH, json!({"results": val["result_count"]})),
            Err(e) => t.fail("R2e", CODE_PATH, "R2e", "ai.web_search_failed", e),
        }
    }
    res
}
