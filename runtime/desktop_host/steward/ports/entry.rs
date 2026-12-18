//! R4d 实例管家与总控调度 AI · 连接入口：
//! - 组合 R2e(MIT rig-agent + 可选轻量模型直连 / 严格空沙箱外部 Agent CLI + DeepSeek 只读联网搜索)
//! - 组合 R4a(策略上下界)、R4b(脱敏公开视野)与 B5(轨迹录制)
//! - 无论大脑来自直连 LLM、沙箱外部 Agent 还是离线契约引擎，所有候选动作一律须经宿主硬权限闸门复验

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    ai_node::{
        self, DeepSeekSearchConfig, ExternalLlmConfig, LlmChatMessage, TurnResponder,
        make_text_content, make_tool_call_content,
    },
    instance_policy::EffectivePolicy,
    instance_store::{InstanceLogEntry, InstanceMemory, InstanceRecord, TriggerKind},
    telemetry::TraceCollector,
};
use rig_core::{
    error::ProviderError,
    message::ToolName,
    tool::{DynamicTool, ToolOutput},
};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

pub use actual::{
    BriefingQuickAction, FleetCardCatalogItem, FleetInstanceDigest, FleetPublicView,
    OnDutyBriefing, PendingStewardProposal, PublicInputSpec, ReflectionOutcome,
    RoundTelemetrySnap, SoftAnomalySignal, StewardAction, StewardDiagnosis, StewardEngineConfig,
    StewardPublicView, StewardReply, action_risk_level, build_on_duty_briefing,
    build_proposal_card, build_soft_anomaly_briefing, compute_reflection_outcome,
    evaluate_soft_anomaly, evaluate_soft_anomaly_with_budget, format_fleet_report,
    format_inputs_human, format_status_report, parse_llm_steward_decision, provider_presets_json,
    should_require_confirmation, unwrap_llm_reply_fallback, validate_fleet_action,
    validate_steward_action,
};

const CODE_PATH: &str = "runtime/desktop_host/steward/code/impl.rs";

/// 从实例档案、公开输入契约、独立记忆与日志构造「严格脱敏公开视野」（物理排除卡带源码、私有提示词和本机密钥路径）。
#[allow(clippy::too_many_arguments)]
pub fn build_public_view(
    inst: &InstanceRecord,
    policy: &EffectivePolicy,
    open_input_keys: &[String],
    memory: &InstanceMemory,
    logs: &[InstanceLogEntry],
    author_business_note: Option<String>,
) -> StewardPublicView {
    build_public_view_with_contract(
        inst,
        policy,
        open_input_keys,
        &[],
        memory,
        logs,
        author_business_note,
        10,
        86_400 * 30,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_public_view_with_contract(
    inst: &InstanceRecord,
    policy: &EffectivePolicy,
    open_input_keys: &[String],
    open_inputs: &[PublicInputSpec],
    memory: &InstanceMemory,
    logs: &[InstanceLogEntry],
    author_business_note: Option<String>,
    min_interval_secs: u64,
    max_interval_secs: u64,
    latest_briefing: Option<OnDutyBriefing>,
) -> StewardPublicView {
    let trigger_kind = match inst.trigger.kind {
        TriggerKind::Manual => "manual".to_owned(),
        TriggerKind::Interval => "interval".to_owned(),
        TriggerKind::DailyAt => "daily_at".to_owned(),
    };
    let trigger_summary = match inst.trigger.kind {
        TriggerKind::Manual => "手动 / 外部接口唤醒".to_owned(),
        TriggerKind::Interval => format!("每 {} 秒自动触发", inst.trigger.interval_secs.unwrap_or(60)),
        TriggerKind::DailyAt => format!("每天 {} 自动触发", inst.trigger.daily_time.as_deref().unwrap_or("08:00")),
    };
    let recent_public_logs = logs
        .iter()
        .rev()
        .take(10)
        .map(|l| format!("[{}] {}", l.kind, l.message))
        .collect();
    let recent_round_summaries = memory
        .rounds
        .iter()
        .rev()
        .take(5)
        .map(|r| {
            json!({
                "round_id": r.round_id,
                "status": r.status,
                "trigger": r.trigger_reason,
                "duration_ms": r.duration_ms,
                "error_code": r.error_code,
                "error_message": r.error_message,
                "stage_progress": r.steps,
                "note": r.note,
                "outputs": r.outputs_summary
            })
        })
        .collect();
    let memory_facts: serde_json::Map<String, Value> = memory
        .facts
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    StewardPublicView {
        instance_id: inst.id.clone(),
        instance_name: inst.name.clone(),
        card_id: inst.card_id.clone(),
        status: format!("{:?}", inst.status).to_lowercase(),
        trigger_summary,
        open_input_keys: open_input_keys.to_vec(),
        active_public_inputs: inst.active_inputs.clone(),
        pending_public_inputs: inst.pending_inputs.clone(),
        missed_pending_count: inst.missed_pending_count,
        total_rounds: inst.total_rounds,
        last_round_status: inst.last_round_status.clone(),
        recent_public_logs,
        recent_round_summaries,
        max_auto_retries: policy.max_auto_retries,
        missed_ask_threshold: policy.missed_ask_threshold,
        execution_authorized: policy.resource_execution_authorized,
        author_business_note,
        open_inputs: open_inputs.to_vec(),
        trigger_kind,
        interval_secs: inst.trigger.interval_secs,
        min_interval_secs,
        max_interval_secs,
        latest_briefing,
        memory_facts,
    }
}

pub fn diagnose_failure(
    view: &StewardPublicView,
    error_code: &str,
    trace: Option<&TraceCollector>,
) -> StewardDiagnosis {
    diagnose_failure_with_attempts(view, error_code, 1, trace)
}

pub fn diagnose_failure_with_attempts(
    view: &StewardPublicView,
    error_code: &str,
    attempts_used: u32,
    trace: Option<&TraceCollector>,
) -> StewardDiagnosis {
    if let Some(t) = trace {
        t.enter(
            "R4d",
            CODE_PATH,
            json!({"action": "diagnose_failure", "error_code": error_code, "attempts_used": attempts_used}),
        );
    }
    let diag = actual::diagnose_failure_core(view, error_code, attempts_used.max(1));
    if let Some(t) = trace {
        t.exit(
            "R4d",
            CODE_PATH,
            json!({"can_auto_recover": diag.can_auto_recover, "severity": diag.severity}),
        );
    }
    diag
}

/// 按持久配置 + 环境变量回退解析直连 LLM 配置。
/// 解析 `env:VAR_NAME` 形式的密钥引用（优先进程环境变量，Windows 下再静默回退用户级注册表环境变量），绝不在配置文件落盘明文密钥。
fn resolve_secret_value(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some(var_name) = trimmed
        .strip_prefix("env:")
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    else {
        return trimmed.to_owned();
    };
    if let Ok(v) = std::env::var(var_name)
        && !v.trim().is_empty()
    {
        return v.trim().to_owned();
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(out) = std::process::Command::new("reg")
            .args(["query", "HKCU\\Environment", "/v", var_name])
            .creation_flags(0x08000000)
            .output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains(var_name) {
                    if let Some(pos) = line.find("REG_SZ") {
                        let val = line[pos + 6..].trim();
                        if !val.is_empty() {
                            return val.to_owned();
                        }
                    } else if let Some(pos) = line.find("REG_EXPAND_SZ") {
                        let val = line[pos + 13..].trim();
                        if !val.is_empty() {
                            return val.to_owned();
                        }
                    }
                }
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && let Ok(content) = std::fs::read_to_string(dir.join("local.env"))
    {
        for raw_line in content.lines() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=')
                && k.trim() == var_name
            {
                let val = v.trim().trim_matches('"');
                if !val.is_empty() {
                    return val.to_owned();
                }
            }
        }
    }
    String::new()
}

pub fn resolve_llm_config(engine: &StewardEngineConfig) -> Option<ExternalLlmConfig> {
    let resolved_key = resolve_secret_value(&engine.api_key);
    if let Some(cfg) = ExternalLlmConfig::new(
        &engine.base_url,
        &resolved_key,
        &engine.model,
        &engine.protocol,
        engine.temperature,
        engine.timeout_secs,
    ) {
        return Some(cfg);
    }
    ExternalLlmConfig::from_env()
}

/// 按持久配置 + 环境变量回退解析 DeepSeek 联网搜索配置。
pub fn resolve_search_config(engine: &StewardEngineConfig) -> Option<DeepSeekSearchConfig> {
    let resolved = resolve_secret_value(&engine.search_api_key);
    DeepSeekSearchConfig::from_key(&resolved).or_else(DeepSeekSearchConfig::from_env)
}

/// 探测本机可作为可选沙箱管家的外部 Agent CLI（供 R4 宿主展示设置页，避免 R4 直接连 R2e）。
pub fn probe_agent_drivers() -> Value {
    serde_json::to_value(ai_node::probe_runtime_agent_drivers()).unwrap_or_else(|_| json!([]))
}

/// 生成运行台管家引擎的脱敏公开视图（含是否检测到环境变量回退）。
pub fn engine_public_view(engine: &StewardEngineConfig) -> Value {
    engine.to_public_view(
        ExternalLlmConfig::from_env().is_some(),
        DeepSeekSearchConfig::from_env().is_some(),
    )
}

/// 测试当前运行台管家引擎连通性（api_direct 模式发 16-token ping；agent_driver 模式校验沙箱驱动可用性）。
pub async fn test_steward_engine(engine: &StewardEngineConfig, sandbox_dir: &Path) -> Value {
    if engine.mode == "agent_driver" {
        let probes = ai_node::probe_runtime_agent_drivers();
        if engine.agent_driver_id == "custom" {
            let ok = !engine.custom_driver_command.trim().is_empty();
            return json!({
                "ok": ok,
                "mode": "agent_driver",
                "message": if ok {
                    format!("自定义沙箱驱动已就绪：{}（空目录沙箱：{}）", engine.custom_driver_command, sandbox_dir.display())
                } else {
                    "请先填写自定义外部 Agent 可执行命令".to_owned()
                }
            });
        }
        if let Some(p) = probes.iter().find(|p| p.id == engine.agent_driver_id) {
            return json!({
                "ok": p.available,
                "mode": "agent_driver",
                "driver": p,
                "message": if p.available {
                    format!("已检测到 {}（{}），将在空沙箱目录中只读运行", p.display_name, p.resolved_command.as_deref().unwrap_or(""))
                } else {
                    format!("未在本机检测到 {}，请先安装对应 CLI 或切回轻量模型直连模式", p.display_name)
                }
            });
        }
        return json!({
            "ok": false,
            "mode": "agent_driver",
            "message": format!("未知外部 Agent 驱动 `{}`", engine.agent_driver_id)
        });
    }

    let Some(cfg) = resolve_llm_config(engine) else {
        return json!({
            "ok": true,
            "mode": "offline_contract",
            "message": "当前未填外部模型 API Key，运行台管家默认以零付费「本地契约引擎」离线运行；填入 DeepSeek / 中转站 Key 即可开启直连大模型推理。"
        });
    };
    match ai_node::ping_external_llm(&cfg).await {
        Ok(reply) => json!({
            "ok": true,
            "mode": "api_direct",
            "model": cfg.model,
            "protocol": cfg.protocol,
            "message": format!("模型直连成功（{} / {}）：{}", engine.provider, cfg.model, reply.chars().take(60).collect::<String>())
        }),
        Err(err) => json!({
            "ok": false,
            "mode": "api_direct",
            "model": cfg.model,
            "message": format!("模型直连失败：{err}")
        }),
    }
}

fn history_to_llm_messages(history: &[Value], current_user_msg: &str) -> Vec<LlmChatMessage> {
    let mut msgs: Vec<LlmChatMessage> = history
        .iter()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter_map(|m| {
            let role = m.get("role").and_then(Value::as_str)?;
            let text = m.get("text").and_then(Value::as_str)?.trim();
            if text.is_empty() || !matches!(role, "user" | "assistant") {
                return None;
            }
            let clean = actual::unwrap_llm_reply_fallback(text);
            Some(LlmChatMessage {
                role: role.to_owned(),
                content: clean.chars().take(600).collect(),
            })
        })
        .collect();
    msgs.push(LlmChatMessage {
        role: "user".into(),
        content: current_user_msg.to_owned(),
    });
    msgs
}

struct BrainProposal {
    action: StewardAction,
    reply_override: Option<String>,
    engine_label: String,
    engine_mode: String,
    sandbox_note: Option<String>,
}

/// 驱动选定大脑（默认轻量模型直连 / 可选空沙箱外部 Agent CLI / 离线零付费契约引擎）提出候选动作。
/// 无论采用哪种大脑，前置红线检测与后续宿主硬权限闸门一律强制生效。
async fn propose_with_brain(
    engine: &StewardEngineConfig,
    sandbox_dir: &Path,
    system_prompt: &str,
    history: &[Value],
    user_message: &str,
    fallback_action: StewardAction,
    trace: Option<&TraceCollector>,
) -> BrainProposal {
    // 1. 可选外部 Agent CLI 驱动（物理空目录沙箱 + 零 MCP + 自动拒绝所有权限申请）
    if engine.mode == "agent_driver" {
        let mut prompt_buf = String::new();
        for m in history.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() {
            if let (Some(r), Some(t)) = (m["role"].as_str(), m["text"].as_str()) {
                prompt_buf.push_str(&format!("[{r}] {}\n", t.chars().take(400).collect::<String>()));
            }
        }
        prompt_buf.push_str(&format!("[user] {user_message}"));
        let custom_cmd = if engine.custom_driver_command.trim().is_empty() {
            None
        } else {
            Some(engine.custom_driver_command.as_str())
        };
        let custom_proto = if engine.custom_driver_protocol.trim().is_empty() {
            None
        } else {
            Some(engine.custom_driver_protocol.as_str())
        };
        match ai_node::call_sandboxed_agent_driver(
            &engine.agent_driver_id,
            custom_cmd,
            &engine.custom_driver_args,
            custom_proto,
            sandbox_dir,
            system_prompt,
            &prompt_buf,
            engine.timeout_secs,
            trace,
        )
        .await
        {
            Ok(out) => {
                let sandbox_note = if out.denied_permission_count > 0 {
                    Some(format!(
                        "空目录只读沙箱已自动拦截外部 Agent 发起的 {} 次越权权限申请",
                        out.denied_permission_count
                    ))
                } else {
                    Some("空目录只读沙箱执行（零源码、零 MCP、结果已过宿主硬闸门）".into())
                };
                if let Some((act, reply_opt)) = actual::parse_llm_steward_decision(&out.text) {
                    return BrainProposal {
                        action: act,
                        reply_override: reply_opt,
                        engine_label: format!("sandbox-agent · {}", out.driver_id),
                        engine_mode: "agent_driver".into(),
                        sandbox_note,
                    };
                }
                return BrainProposal {
                    action: fallback_action,
                    reply_override: Some(actual::unwrap_llm_reply_fallback(&out.text)),
                    engine_label: format!("sandbox-agent · {}", out.driver_id),
                    engine_mode: "agent_driver".into(),
                    sandbox_note,
                };
            }
            Err(err) => {
                return BrainProposal {
                    action: fallback_action,
                    reply_override: None,
                    engine_label: "contract-fallback".into(),
                    engine_mode: "agent_driver_fallback".into(),
                    sandbox_note: Some(format!("外部沙箱 Agent 暂不可用（{err}），已自动回退至本地契约引擎")),
                };
            }
        }
    }

    // 2. 默认模式：轻量模型直连（DSH / DeepSeek / OpenAI 兼容中转站 / Anthropic / 本地 Ollama）
    if let Some(llm_cfg) = resolve_llm_config(engine) {
        let msgs = history_to_llm_messages(history, user_message);
        match ai_node::call_external_llm_messages(&llm_cfg, system_prompt, &msgs, 1200, trace).await {
            Ok(raw) => {
                if let Some((act, reply_opt)) = actual::parse_llm_steward_decision(&raw) {
                    return BrainProposal {
                        action: act,
                        reply_override: reply_opt,
                        engine_label: format!("{} · {}", engine.provider, llm_cfg.model),
                        engine_mode: "api_direct".into(),
                        sandbox_note: None,
                    };
                }
                return BrainProposal {
                    action: fallback_action,
                    reply_override: Some(actual::unwrap_llm_reply_fallback(&raw)),
                    engine_label: format!("{} · {}", engine.provider, llm_cfg.model),
                    engine_mode: "api_direct".into(),
                    sandbox_note: None,
                };
            }
            Err(err) => {
                return BrainProposal {
                    action: fallback_action,
                    reply_override: None,
                    engine_label: "contract-fallback".into(),
                    engine_mode: "api_fallback".into(),
                    sandbox_note: Some(format!("直连模型暂不可用（{err}），已自动回退至本地契约引擎")),
                };
            }
        }
    }

    // 3. 零付费离线契约引擎
    BrainProposal {
        action: fallback_action,
        reply_override: None,
        engine_label: "local-contract".into(),
        engine_mode: "offline_contract".into(),
        sandbox_note: None,
    }
}

/// 兼容旧入口：按默认配置与空历史运行单实例自然语言管家。
pub async fn handle_natural_language(
    view: &StewardPublicView,
    user_message: &str,
    trace: Option<&TraceCollector>,
) -> Result<(StewardReply, Option<StewardAction>), String> {
    let default_engine = StewardEngineConfig::default();
    let sandbox = std::env::temp_dir().join("cf-relay-steward-sandbox");
    handle_natural_language_with_engine(view, user_message, &[], &default_engine, &sandbox, trace).await
}

/// 完整单实例专属管家管线：前置红线拦截 -> 选定大脑提议 -> R2e(MIT rig-agent) 工具校验 -> 宿主硬权限闸门。
pub async fn handle_natural_language_with_engine(
    view: &StewardPublicView,
    user_message: &str,
    history: &[Value],
    engine: &StewardEngineConfig,
    sandbox_dir: &Path,
    trace: Option<&TraceCollector>,
) -> Result<(StewardReply, Option<StewardAction>), String> {
    if let Some(t) = trace {
        t.enter(
            "R4d",
            CODE_PATH,
            json!({"action": "steward_ask", "instance_id": view.instance_id, "engine_mode": engine.mode}),
        );
    }

    // 前置硬红线：即使接了外部大模型或外部 Agent，越权意图也绝不交给外部大脑绕过
    let brain = if let Some(forbidden) = actual::detect_hard_forbidden(user_message, false) {
        BrainProposal {
            action: forbidden,
            reply_override: None,
            engine_label: "host-hard-gate".into(),
            engine_mode: engine.mode.clone(),
            sandbox_note: None,
        }
    } else {
        let fallback = actual::classify_user_message(view, user_message);
        let sys_prompt = actual::build_instance_llm_system_prompt(view);
        propose_with_brain(engine, sandbox_dir, &sys_prompt, history, user_message, fallback, trace).await
    };

    let approved_slot = Arc::new(Mutex::new(None::<StewardAction>));
    let denied_slot = Arc::new(Mutex::new(None::<(String, String)>));

    let view_for_tool = view.clone();
    let approved_for_tool = approved_slot.clone();
    let denied_for_tool = denied_slot.clone();

    let steward_tool = DynamicTool::new_with_context(
        ToolName::new("propose_steward_action").map_err(|e| e.to_string())?,
        "向宿主提交一个单实例管家候选动作，宿主会按公开契约与红线严格核验。",
        json!({
            "type": "object",
            "properties": { "candidate": {"type": "object"} },
            "required": ["candidate"]
        }),
        move |_ctx, args| {
            let view = view_for_tool.clone();
            let approved = approved_for_tool.clone();
            let denied = denied_for_tool.clone();
            Box::pin(async move {
                let action: StewardAction = match serde_json::from_value(args["candidate"].clone()) {
                    Ok(a) => a,
                    Err(e) => {
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(("input.invalid".into(), format!("候选动作格式不合法：{e}")));
                        return Ok(ToolOutput::json(json!({"allowed": false, "code": "input.invalid"})));
                    }
                };
                match actual::validate_steward_action(&view, &action) {
                    Ok(()) => {
                        *approved.lock().unwrap_or_else(|e| e.into_inner()) = Some(action.clone());
                        Ok(ToolOutput::json(json!({"allowed": true, "action": action})))
                    }
                    Err((code, reason)) => {
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some((code.to_owned(), reason.clone()));
                        Ok(ToolOutput::json(
                            json!({"allowed": false, "code": code, "reason": reason}),
                        ))
                    }
                }
            })
        },
    );

    let candidate_json = serde_json::to_value(&brain.action).map_err(|e| e.to_string())?;
    let view_for_reply = view.clone();
    let action_for_reply = brain.action.clone();
    let reply_override_for_turn = brain.reply_override.clone();
    let denied_for_reply = denied_slot.clone();

    let responder: TurnResponder = Arc::new(move |_req, turn| {
        if turn == 0 {
            let call = make_tool_call_content(
                "steward-call-1",
                "propose_steward_action",
                json!({"candidate": candidate_json}),
            )
            .map_err(ProviderError::Provider)?;
            Ok(vec![call])
        } else {
            if let Some((code, reason)) = denied_for_reply.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                return Ok(vec![make_text_content(format!("已拦截（{code}）：{reason}"))]);
            }
            if let Some(custom_txt) = &reply_override_for_turn
                && !matches!(action_for_reply, StewardAction::SearchWebMaterial { .. })
            {
                return Ok(vec![make_text_content(custom_txt.clone())]);
            }
            let text = render_default_instance_reply(&view_for_reply, &action_for_reply);
            Ok(vec![make_text_content(text)])
        }
    });

    let preamble = "你是 CartridgeFlow 通用单实例管家。你只能读取当前实例的公开日志与公开契约，严禁查看卡带源码、修改原卡带、临时写代码、安装依赖或跨实例串记忆。";
    let public_context = serde_json::to_string(view).unwrap_or_default();
    let prompt = format!("当前实例公开视野：{public_context}\n用户消息：{user_message}");

    let outcome = ai_node::run_bounded_agent(
        "relay-instance-steward",
        preamble,
        &prompt,
        3,
        vec![steward_tool],
        responder,
        trace,
    )
    .await?;

    let denied = denied_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let approved = approved_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let diagnosis = match &approved {
        Some(StewardAction::LimitedFallback { .. }) => Some(actual::diagnose_failure_core(
            view,
            view.last_round_status.as_deref().unwrap_or("failed"),
            1,
        )),
        _ => None,
    };

    let (executed_action, boundary_denied, denied_code) = if let Some((code, _)) = denied {
        ("refused".into(), true, Some(code))
    } else if let Some(ref act) = approved {
        let tag = serde_json::to_value(act)
            .ok()
            .and_then(|v| v["action"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "inspect_public_status".into());
        (tag, false, None)
    } else {
        ("inspect_public_status".into(), false, None)
    };

    let mut final_answer = outcome.reply_text;
    let sdk_label = format!("{} · {}", outcome.sdk, brain.engine_label);

    if let Some(StewardAction::SearchWebMaterial { ref query }) = approved {
        final_answer = run_controlled_web_search(engine, query, trace).await;
    }

    let reply = StewardReply {
        sdk: sdk_label,
        license: outcome.license,
        turns_used: outcome.turns_used,
        public_scope_only: true,
        answer: final_answer,
        executed_action: executed_action.clone(),
        boundary_denied,
        denied_code: denied_code.clone(),
        diagnosis,
        pending_proposal: None,
        engine_mode: Some(brain.engine_mode),
        sandbox_note: brain.sandbox_note,
    };

    if let Some(t) = trace {
        if boundary_denied {
            t.exit("R4d", CODE_PATH, json!({"blocked": true, "code": denied_code}));
        } else {
            t.exit(
                "R4d",
                CODE_PATH,
                json!({"executed_action": executed_action, "turns_used": reply.turns_used}),
            );
        }
    }

    Ok((reply, approved))
}

/// 总控调度 AI 管线：仅读跨实例脱敏公开摘要（FleetPublicView），绝不接触任何单实例记忆本；
/// 若路由至具体实例或新建实例，必须经过目标实例 / 全局宿主硬权限闸门。
pub async fn handle_fleet_natural_language(
    fleet: &FleetPublicView,
    target_views: &[(String, StewardPublicView)],
    user_message: &str,
    history: &[Value],
    engine: &StewardEngineConfig,
    sandbox_dir: &Path,
    trace: Option<&TraceCollector>,
) -> Result<(StewardReply, Option<StewardAction>), String> {
    if let Some(t) = trace {
        t.enter(
            "R4d",
            CODE_PATH,
            json!({"action": "fleet_ask", "instance_count": fleet.instances.len(), "engine_mode": engine.mode}),
        );
    }

    let brain = if let Some(forbidden) = actual::detect_hard_forbidden(user_message, true) {
        BrainProposal {
            action: forbidden,
            reply_override: None,
            engine_label: "host-hard-gate".into(),
            engine_mode: engine.mode.clone(),
            sandbox_note: None,
        }
    } else {
        let fallback = actual::classify_fleet_message(fleet, user_message, target_views);
        let sys_prompt = actual::build_fleet_llm_system_prompt(fleet);
        propose_with_brain(engine, sandbox_dir, &sys_prompt, history, user_message, fallback, trace).await
    };

    let approved_slot = Arc::new(Mutex::new(None::<StewardAction>));
    let denied_slot = Arc::new(Mutex::new(None::<(String, String)>));

    let fleet_for_tool = fleet.clone();
    let targets_for_tool = target_views.to_vec();
    let approved_for_tool = approved_slot.clone();
    let denied_for_tool = denied_slot.clone();

    let fleet_tool = DynamicTool::new_with_context(
        ToolName::new("propose_fleet_action").map_err(|e| e.to_string())?,
        "向宿主提交一个总控调度 AI 候选动作，宿主会严格核验跨实例隔离与目标实例权限闸门。",
        json!({
            "type": "object",
            "properties": { "candidate": {"type": "object"} },
            "required": ["candidate"]
        }),
        move |_ctx, args| {
            let fleet = fleet_for_tool.clone();
            let targets = targets_for_tool.clone();
            let approved = approved_for_tool.clone();
            let denied = denied_for_tool.clone();
            Box::pin(async move {
                let action: StewardAction = match serde_json::from_value(args["candidate"].clone()) {
                    Ok(a) => a,
                    Err(e) => {
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(("input.invalid".into(), format!("候选动作格式不合法：{e}")));
                        return Ok(ToolOutput::json(json!({"allowed": false, "code": "input.invalid"})));
                    }
                };
                let target_view = match &action {
                    StewardAction::RouteToInstance { instance_id, .. } => targets
                        .iter()
                        .find(|(id, _)| id == instance_id)
                        .map(|(_, v)| v),
                    _ => None,
                };
                match actual::validate_fleet_action(&fleet, &action, target_view) {
                    Ok(()) => {
                        *approved.lock().unwrap_or_else(|e| e.into_inner()) = Some(action.clone());
                        Ok(ToolOutput::json(json!({"allowed": true, "action": action})))
                    }
                    Err((code, reason)) => {
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some((code.to_owned(), reason.clone()));
                        Ok(ToolOutput::json(
                            json!({"allowed": false, "code": code, "reason": reason}),
                        ))
                    }
                }
            })
        },
    );

    let candidate_json = serde_json::to_value(&brain.action).map_err(|e| e.to_string())?;
    let fleet_for_reply = fleet.clone();
    let targets_for_reply = target_views.to_vec();
    let action_for_reply = brain.action.clone();
    let reply_override_for_turn = brain.reply_override.clone();
    let denied_for_reply = denied_slot.clone();

    let responder: TurnResponder = Arc::new(move |_req, turn| {
        if turn == 0 {
            let call = make_tool_call_content(
                "fleet-call-1",
                "propose_fleet_action",
                json!({"candidate": candidate_json}),
            )
            .map_err(ProviderError::Provider)?;
            Ok(vec![call])
        } else {
            if let Some((code, reason)) = denied_for_reply.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                return Ok(vec![make_text_content(format!("已拦截（{code}）：{reason}"))]);
            }
            if let Some(custom_txt) = &reply_override_for_turn
                && !matches!(action_for_reply, StewardAction::SearchWebMaterial { .. })
            {
                return Ok(vec![make_text_content(custom_txt.clone())]);
            }
            let text = match &action_for_reply {
                StewardAction::InspectFleetStatus { filter } => {
                    actual::format_fleet_report(&fleet_for_reply, filter.as_deref())
                }
                StewardAction::CreateInstance {
                    card_id,
                    name,
                    trigger_kind,
                    interval_secs,
                    ..
                } => {
                    let trig = if trigger_kind == "interval" {
                        format!("每 {} 秒定时执行", interval_secs.unwrap_or(60))
                    } else {
                        "手动触发".into()
                    };
                    format!("已准备好基于卡带 `{card_id}` 新建实例「{name}」（{trig}），请在下方操作卡片中确认创建。")
                }
                StewardAction::RouteToInstance { instance_id, inner } => {
                    if let Some((_, tv)) = targets_for_reply.iter().find(|(id, _)| id == instance_id) {
                        format!(
                            "已定位到实例「{}」：{}",
                            tv.instance_name,
                            render_default_instance_reply(tv, inner)
                        )
                    } else {
                        format!("已定位到目标实例 `{instance_id}`。")
                    }
                }
                StewardAction::SearchWebMaterial { query } => {
                    format!("已通过 DeepSeek 专用联网搜索接口检索素材：{query}")
                }
                StewardAction::RefuseForbidden { reason, .. } => reason.clone(),
                _ => actual::format_fleet_report(&fleet_for_reply, None),
            };
            Ok(vec![make_text_content(text)])
        }
    });

    let preamble = "你是 CartridgeFlow 运行台总控调度 AI。你仅读取跨实例脱敏状态摘要，绝不读取单实例记忆本、绝不触碰源码或写代码。";
    let public_context = serde_json::to_string(fleet).unwrap_or_default();
    let prompt = format!("全局公开摘要：{public_context}\n用户消息：{user_message}");

    let outcome = ai_node::run_bounded_agent(
        "relay-fleet-steward",
        preamble,
        &prompt,
        3,
        vec![fleet_tool],
        responder,
        trace,
    )
    .await?;

    let denied = denied_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let approved = approved_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let diagnosis = match &approved {
        Some(StewardAction::RouteToInstance { instance_id, inner })
            if matches!(inner.as_ref(), StewardAction::LimitedFallback { .. }) =>
        {
            target_views.iter().find(|(id, _)| id == instance_id).map(|(_, v)| {
                actual::diagnose_failure_core(v, v.last_round_status.as_deref().unwrap_or("failed"), 1)
            })
        }
        _ => None,
    };

    let (executed_action, boundary_denied, denied_code) = if let Some((code, _)) = denied {
        ("refused".into(), true, Some(code))
    } else if let Some(ref act) = approved {
        let tag = serde_json::to_value(act)
            .ok()
            .and_then(|v| v["action"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "inspect_fleet_status".into());
        (tag, false, None)
    } else {
        ("inspect_fleet_status".into(), false, None)
    };

    let mut final_answer = outcome.reply_text;
    let sdk_label = format!("{} · {}", outcome.sdk, brain.engine_label);

    if let Some(StewardAction::SearchWebMaterial { ref query }) = approved {
        final_answer = run_controlled_web_search(engine, query, trace).await;
    }

    let reply = StewardReply {
        sdk: sdk_label,
        license: outcome.license,
        turns_used: outcome.turns_used,
        public_scope_only: true,
        answer: final_answer,
        executed_action: executed_action.clone(),
        boundary_denied,
        denied_code: denied_code.clone(),
        diagnosis,
        pending_proposal: None,
        engine_mode: Some(brain.engine_mode),
        sandbox_note: brain.sandbox_note,
    };

    if let Some(t) = trace {
        if boundary_denied {
            t.exit("R4d", CODE_PATH, json!({"blocked": true, "code": denied_code}));
        } else {
            t.exit("R4d", CODE_PATH, json!({"executed_action": executed_action}));
        }
    }

    Ok((reply, approved))
}

fn render_default_instance_reply(view: &StewardPublicView, action: &StewardAction) -> String {
    match action {
        StewardAction::InspectPublicStatus => actual::format_status_report(view),
        StewardAction::PauseInstance => {
            format!("已按您的要求暂停实例「{}」，重开 CF 后也会保持暂停。", view.instance_name)
        }
        StewardAction::ResumeInstance => {
            format!("已恢复实例「{}」的自动守护。", view.instance_name)
        }
        StewardAction::StagePublicHotUpdate { updates } => format!(
            "已为您登记公开参数热更新（{}），不会打断当前轮次，将在下一轮触发时自动生效。",
            actual::format_inputs_human(updates)
        ),
        StewardAction::UpdateTriggerSchedule {
            trigger_kind,
            interval_secs,
            run_for_secs,
            max_rounds,
        } => {
            if trigger_kind == "interval" {
                let mut s = format!(
                    "已准备将实例「{}」的触发计划调整为每 {} 秒自动触发",
                    view.instance_name,
                    interval_secs.unwrap_or(60)
                );
                if let Some(secs) = run_for_secs.filter(|&v| v > 0) {
                    s.push_str(&format!("（持续 {:.1} 小时后自动暂停）", secs as f64 / 3600.0));
                }
                if let Some(mr) = max_rounds.filter(|&v| v > 0) {
                    s.push_str(&format!("（跑满 {mr} 轮后自动暂停）"));
                }
                s.push('。');
                s
            } else {
                format!("已准备将实例「{}」的触发计划调整为手动触发。", view.instance_name)
            }
        }
        StewardAction::WakeRound => {
            format!("已收到唤醒指令，准备为实例「{}」触发新一轮受控执行。", view.instance_name)
        }
        StewardAction::ResolveMissedCatchUp => "已准备补跑 1 轮离线漏跑任务，完成后继续后续定时计划。".into(),
        StewardAction::ResolveMissedSkip => "已跳过离线漏跑轮次，继续按原计划等待下一轮。".into(),
        StewardAction::LimitedFallback { .. } => {
            let diag = actual::diagnose_failure_core(
                view,
                view.last_round_status.as_deref().unwrap_or("ok"),
                1,
            );
            format!("已完成基于公开日志的故障分析：{} {}", diag.summary, diag.recommended_action)
        }
        StewardAction::SearchWebMaterial { query } => {
            format!("已通过 DeepSeek 专用联网搜索接口检索素材：{query}")
        }
        StewardAction::RefuseForbidden { reason, .. } => reason.clone(),
        _ => actual::format_status_report(view),
    }
}

async fn run_controlled_web_search(
    engine: &StewardEngineConfig,
    query: &str,
    trace: Option<&TraceCollector>,
) -> String {
    let Some(search_cfg) = resolve_search_config(engine) else {
        return "本机尚未配置 DeepSeek 联网搜索密钥（可在「管家引擎设置」填写或配置 CF_SEARCH_API_KEY），暂无法联网找素材。".into();
    };
    match ai_node::call_deepseek_search(&search_cfg, query, 2, trace).await {
        Ok(found) => {
            let count = found["result_count"].as_u64().unwrap_or(0);
            let bullets: Vec<String> = found["results"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .take(5)
                        .enumerate()
                        .map(|(i, item)| {
                            let site = item["site_name"].as_str().unwrap_or("网络来源");
                            let title = item["title"].as_str().unwrap_or("");
                            format!("{}. [{}] {}", i + 1, site, title)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let list_txt = if bullets.is_empty() {
                found["summary"].as_str().unwrap_or("").trim().to_owned()
            } else {
                bullets.join("\n")
            };
            format!("已通过 DeepSeek 联网搜索 API 检索到 {count} 条公开网页素材：\n{list_txt}")
        }
        Err(err) => format!("DeepSeek 联网搜索暂时不可用：{err}"),
    }
}

/// 当看门狗命中软异常或触发周期复盘 Loop 时，若已配置直连 LLM API，则仅用脱敏公开视野做一次短推理（≤ 320 token）补充人话洞察；
/// 未配置密钥或调用失败时优雅返回 None，自动回退至零费用确定性规则结论。
pub async fn enrich_hook_insight(
    engine: &StewardEngineConfig,
    view: &StewardPublicView,
    hook_kind: &str,
    telemetry_summary: &str,
    trace: Option<&TraceCollector>,
) -> Option<String> {
    if engine.mode != "api_direct" {
        return None;
    }
    let llm_cfg = resolve_llm_config(engine)?;
    let system_prompt = "你是 CartridgeFlow 运行台单实例专属值班管家。你只能看到该实例的公开状态与脱敏轮次统计，绝不臆造源码细节。请用 2~3 句简练中文给出根因判断和 1 条最具体的可执行运维建议（例如调整触发频率、检查原料仓或切换预设），不要输出 JSON 或 Markdown 标题。";
    let user_msg = format!(
        "触发钩子：{hook_kind}\n实例：「{}」({})\n触发计划：{}\n累计轮次：{}，当前状态：{}\n遥测与异常摘要：{}\n近期公开日志：{}",
        view.instance_name,
        view.card_id,
        view.trigger_summary,
        view.total_rounds,
        view.status,
        telemetry_summary,
        view.recent_public_logs
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let msgs = vec![LlmChatMessage {
        role: "user".into(),
        content: user_msg,
    }];
    match ai_node::call_external_llm_messages(&llm_cfg, system_prompt, &msgs, 320, trace).await {
        Ok(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(280).collect())
            }
        }
        Err(_) => None,
    }
}
