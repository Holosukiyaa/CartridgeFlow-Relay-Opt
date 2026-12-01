//! R4d 实例管家 · 连接入口：通过 R2e(MIT rig-agent) 驱动有界自然语言与故障诊断循环，
//! 用宿主硬权限闸门把守所有候选动作，仅向 SDK 暴露公开日志与开放参数（StewardPublicView）。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    ai_node::{
        self, DeepSeekSearchConfig, ExternalLlmConfig, TurnResponder, make_text_content,
        make_tool_call_content,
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
use serde_json::json;
use std::sync::{Arc, Mutex};

pub use actual::{
    StewardAction, StewardDiagnosis, StewardPublicView, StewardReply, validate_steward_action,
};

const CODE_PATH: &str = "runtime/desktop_host/steward/code/impl.rs";

/// 从实例档案、独立记忆与日志构造「严格脱敏公开视野」（物理排除卡带源码、私有提示词和本机密钥路径）。
pub fn build_public_view(
    inst: &InstanceRecord,
    policy: &EffectivePolicy,
    open_input_keys: &[String],
    memory: &InstanceMemory,
    logs: &[InstanceLogEntry],
    author_business_note: Option<String>,
) -> StewardPublicView {
    let trigger_summary = match inst.trigger.kind {
        TriggerKind::Manual => "手动 / 外部接口唤醒".to_owned(),
        TriggerKind::Interval => format!("每 {} 秒自动触发", inst.trigger.interval_secs.unwrap_or(60)),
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
                "outputs": r.outputs_summary
            })
        })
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
        t.exit("R4d", CODE_PATH, json!({"can_auto_recover": diag.can_auto_recover, "severity": diag.severity}));
    }
    diag
}

/// 通过 R2e(MIT rig-agent) 有界循环处理自然语言指令：
/// SDK 先提出候选动作工具调用 -> 宿主工具执行硬权限闸门校验 -> 返回经审核的动作方案与中文回复。
pub async fn handle_natural_language(
    view: &StewardPublicView,
    user_message: &str,
    trace: Option<&TraceCollector>,
) -> Result<(StewardReply, Option<StewardAction>), String> {
    if let Some(t) = trace {
        t.enter("R4d", CODE_PATH, json!({"action": "steward_ask", "instance_id": view.instance_id}));
    }

    let approved_slot = Arc::new(Mutex::new(None::<StewardAction>));
    let denied_slot = Arc::new(Mutex::new(None::<(String, String)>));

    let view_for_tool = view.clone();
    let approved_for_tool = approved_slot.clone();
    let denied_for_tool = denied_slot.clone();

    // 向 MIT rig-agent 注册唯一受宿主强校验的候选动作提交工具
    let steward_tool = DynamicTool::new_with_context(
        ToolName::new("propose_steward_action").map_err(|e| e.to_string())?,
        "向宿主提交一个实例管家候选动作，宿主会严格核验公开视野与权限边界。",
        json!({
            "type": "object",
            "properties": {
                "candidate": {"type": "object"}
            },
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
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) = Some(("input.invalid".into(), format!("候选动作格式不合法：{e}")));
                        return Ok(ToolOutput::json(json!({"allowed": false, "code": "input.invalid"})));
                    }
                };
                match actual::validate_steward_action(&view, &action) {
                    Ok(()) => {
                        *approved.lock().unwrap_or_else(|e| e.into_inner()) = Some(action.clone());
                        Ok(ToolOutput::json(json!({"allowed": true, "action": action})))
                    }
                    Err((code, reason)) => {
                        *denied.lock().unwrap_or_else(|e| e.into_inner()) = Some((code.to_owned(), reason.clone()));
                        Ok(ToolOutput::json(json!({"allowed": false, "code": code, "reason": reason})))
                    }
                }
            })
        },
    );

    let candidate_action = actual::classify_user_message(view, user_message);
    let candidate_json = serde_json::to_value(&candidate_action).map_err(|e| e.to_string())?;
    let view_for_reply = view.clone();
    let action_for_reply = candidate_action.clone();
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
            let text = match &action_for_reply {
                StewardAction::InspectPublicStatus => actual::format_status_report(&view_for_reply),
                StewardAction::PauseInstance => {
                    format!("已按您的要求暂停实例「{}」，重开 CF 后也会保持暂停。", view_for_reply.instance_name)
                }
                StewardAction::ResumeInstance => {
                    format!("已恢复实例「{}」的自动守护。", view_for_reply.instance_name)
                }
                StewardAction::StagePublicHotUpdate { updates } => {
                    format!(
                        "已为您登记公开参数热更新（{}），不会打断当前轮次，将在下一轮触发时自动生效。",
                        actual::format_inputs_human(updates)
                    )
                }
                StewardAction::WakeRound => {
                    format!("已收到唤醒指令，正在为实例「{}」触发新一轮受控执行。", view_for_reply.instance_name)
                }
                StewardAction::ResolveMissedCatchUp => "已确认补跑 1 轮离线漏跑任务，完成后继续后续定时计划。".into(),
                StewardAction::ResolveMissedSkip => "已跳过离线漏跑轮次，继续按原计划等待下一轮。".into(),
                StewardAction::LimitedFallback { .. } => {
                    let diag = actual::diagnose_failure_core(
                        &view_for_reply,
                        view_for_reply.last_round_status.as_deref().unwrap_or("ok"),
                        1,
                    );
                    format!("已完成基于公开日志的故障分析：{} {}", diag.summary, diag.recommended_action)
                }
                StewardAction::SearchWebMaterial { query } => {
                    format!("已通过 DeepSeek 专用联网搜索接口检索素材：{query}")
                }
                StewardAction::RefuseForbidden { reason, .. } => reason.clone(),
            };
            Ok(vec![make_text_content(text)])
        }
    });

    let preamble = "你是 CartridgeFlow 通用实例管家。你只能读取当前实例的公开日志与公开信息，严禁查看卡带源码、修改原卡带、临时写代码或安装依赖。";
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

    // 若宿主批准了受控联网搜索动作，则仅用 DeepSeek 专用搜索 Key 检索真实网络素材
    let mut search_context: Option<serde_json::Value> = None;
    let mut final_answer = outcome.reply_text;
    let mut sdk_label = outcome.sdk;

    if let Some(StewardAction::SearchWebMaterial { ref query }) = approved {
        if let Some(search_cfg) = DeepSeekSearchConfig::from_env() {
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
                    final_answer = format!("已通过 DeepSeek 联网搜索 API 检索到 {count} 条公开网页素材：\n{list_txt}");
                    search_context = Some(json!({
                        "result_count": count,
                        "top_results": bullets
                    }));
                }
                Err(err) => {
                    final_answer = format!("DeepSeek 联网搜索暂时不可用：{err}");
                }
            }
        } else {
            final_answer = "本机尚未配置 CF_SEARCH_API_KEY（DeepSeek 联网搜索专用密钥），暂无法联网找素材。".into();
        }
    }

    // 若未触发硬红线拦截，且本机配置了外部 LLM（如 gpt-6.1-sol），则以公开视野 + 动作结果生成鲜活中文回复
    if !boundary_denied {
        if let Some(llm_cfg) = ExternalLlmConfig::from_env() {
            let sys = "你是 CartridgeFlow 默认实例管家，说话像靠谱的真人运营搭档，简洁直接、不啰嗦。你只能基于提供的公开视野和搜索素材回复，绝不编造内部源码或虚构执行结果。";
            let mut llm_prompt = format!(
                "【实例公开摘要】名称={}，状态={}，已跑={}轮，当前参数={:?}，待生效热更新={:?}\n【用户原话】{}\n【宿主已核准执行结果】{}",
                view.instance_name,
                view.status,
                view.total_rounds,
                view.active_public_inputs,
                view.pending_public_inputs,
                user_message,
                final_answer
            );
            if let Some(ref sc) = search_context {
                llm_prompt.push_str(&format!("\n【DeepSeek联网搜索素材】{}", sc));
            }
            llm_prompt.push_str("\n请用 2~4 句自然、有活人感的中文向用户汇报重点，如含搜索素材请点出 2~3 个真实热点与切入角度。");
            if let Ok(live_reply) = ai_node::call_external_llm(&llm_cfg, sys, &llm_prompt, 1600, trace).await {
                final_answer = live_reply;
                sdk_label = format!("{sdk_label} · {}", llm_cfg.model);
            }
        }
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
    };

    if let Some(t) = trace {
        if boundary_denied {
            t.exit(
                "R4d",
                CODE_PATH,
                json!({"blocked": true, "code": denied_code}),
            );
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
