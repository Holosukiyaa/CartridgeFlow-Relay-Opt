//! R4d 实例管家与总控调度 AI · 引擎密钥解析、连通性测试、LLM/沙箱 Agent 大脑调度、受控联网搜索与钩子洞察增强。

use super::actual::{self, StewardAction, StewardEngineConfig, StewardPublicView};
use crate::{
    ai_node::{self, DeepSeekSearchConfig, ExternalLlmConfig, LlmChatMessage},
    telemetry::TraceCollector,
};
use serde_json::{Value, json};
use std::path::Path;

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

pub(super) struct BrainProposal {
    pub(super) action: StewardAction,
    pub(super) reply_override: Option<String>,
    pub(super) engine_label: String,
    pub(super) engine_mode: String,
    pub(super) sandbox_note: Option<String>,
}

/// 驱动选定大脑（默认轻量模型直连 / 可选空沙箱外部 Agent CLI / 离线零付费契约引擎）提出候选动作。
/// 无论采用哪种大脑，前置红线检测与后续宿主硬权限闸门一律强制生效。
pub(super) async fn propose_with_brain(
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

pub(super) async fn run_controlled_web_search(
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
