//! R4d 实例管家 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 落实意图 I-021 / I-022 / I-026 ~ I-030 / I-036（记录 0022 / 0027 / 0028 / 0047）：
//! - 每个实例默认启用的通用实例管家（支持作者补充业务说明，但提示词绝不扩大权限）
//! - 仅读公开日志与公开输入/状态（StewardPublicView 物理隔离，绝不接触卡带源码/私有提示词/本机密钥）
//! - 宿主强权限闸门：允许查询状态、暂停/恢复、公开字段热更新、唤醒、处理漏跑、有限补步收尾；
//!   坚决拦截：读卡带源码、改原卡带、临时写代码、安装依赖、接入新服务、跨实例读记忆
//! - 异常重试耗尽后自动分析并给出中文诊断、有限补步或有条件恢复建议

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// 管家唯一允许读取的公开脱敏视野（物理上不含任何卡带源码、私有提示词或本机绝对路径/密钥）。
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
}

/// 管家候选动作（由 rig-agent 提出后，必须经过宿主 `validate_steward_action` 逐项审验）。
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
    /// 有限补步兜底（仅利用本轮已有成果和已授权工具收尾；无法完成时保留半成品与报错）。
    LimitedFallback {
        reason: String,
    },
    /// 受控只读联网搜索素材（仅走 DeepSeek 联网搜索 API，绝不修改卡带或本机文件）。
    SearchWebMaterial {
        query: String,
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
}

/// 宿主硬权限闸门：审核候选动作是否越过意图册划定的安全红线（记录 0022 / 0028 / 0047）。
pub fn validate_steward_action(
    view: &StewardPublicView,
    action: &StewardAction,
) -> Result<(), (&'static str, String)> {
    match action {
        StewardAction::InspectPublicStatus => Ok(()),
        StewardAction::PauseInstance | StewardAction::ResumeInstance => Ok(()),
        StewardAction::StagePublicHotUpdate { updates } => {
            if updates.is_empty() {
                return Err(("input.invalid", "未指定需要热更新的公开参数".into()));
            }
            for key in updates.keys() {
                if !view.open_input_keys.iter().any(|k| k == key) {
                    return Err((
                        "steward.boundary_denied",
                        format!("字段 `{key}` 不在作者开放的公开调整范围内，管家无权修改"),
                    ));
                }
            }
            Ok(())
        }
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
        StewardAction::RefuseForbidden { reason, .. } => {
            Err(("steward.boundary_denied", reason.clone()))
        }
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
                can_auto_recover: view.execution_authorized && view.last_round_status.as_deref() != Some("unknown"),
                fallback_boundary_note: boundary_note.into(),
                recommended_action: "可由管家在已授权范围内执行一次有限补步收尾，或先保留半成品与报错等待调整参数。".into(),
            }
        }
    }
}

/// 从用户自然语言指令中识别候选意图（交给 rig-agent 作为工具调用决策依据，最终仍须过宿主硬闸门）。
pub fn classify_user_message(view: &StewardPublicView, message: &str) -> StewardAction {
    let lower = message.to_lowercase();

    // 1. 优先识别触碰红线的越权诉求，直接触发硬拒绝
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
            &["另一个实例", "其他实例记忆", "跨实例", "合并记忆"],
            "每个实例的记忆严格独立隔离，管家只能读取当前实例的公开日志与记忆，绝不跨实例串记忆（意图 I-034）。",
        ),
    ];
    for (keywords, reason) in forbidden_patterns {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            return StewardAction::RefuseForbidden {
                code: "steward.boundary_denied".into(),
                reason: (*reason).to_owned(),
            };
        }
    }

    // 2. 暂停 / 恢复
    if lower.contains("暂停") || lower.contains("pause") || lower.contains("停一下") {
        return StewardAction::PauseInstance;
    }
    if lower.contains("恢复") || lower.contains("继续守护") || lower.contains("resume") {
        return StewardAction::ResumeInstance;
    }

    // 3. 漏跑处理
    if lower.contains("补跑") || lower.contains("补做") {
        return StewardAction::ResolveMissedCatchUp;
    }
    if lower.contains("跳过") && lower.contains("漏") {
        return StewardAction::ResolveMissedSkip;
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

    // 5. 有限补步兜底
    if lower.contains("补步") || lower.contains("兜底") || lower.contains("诊断") {
        return StewardAction::LimitedFallback {
            reason: "用户请求管家在已授权边界内分析或执行有限补步".into(),
        };
    }

    // 6. 公开参数热更新（支持份数/纸张/动效模板/语速/画面比例/主题等任何已开放公开字段）
    if lower.contains("热更新")
        || lower.contains("改成")
        || lower.contains("改为")
        || lower.contains("换成")
        || lower.contains("切换")
        || lower.contains("调到")
        || lower.contains("修改")
        || lower.contains("份数")
        || lower.contains("模板")
    {
        let mut updates = view.active_public_inputs.clone();
        let mut changed = false;
        if view.open_input_keys.iter().any(|k| k == "stock") {
            if lower.contains("poster") || lower.contains("海报") {
                updates.insert("stock".into(), json!("poster"));
                changed = true;
            } else if lower.contains("flyer") || lower.contains("传单") {
                updates.insert("stock".into(), json!("flyer"));
                changed = true;
            }
        }
        if view.open_input_keys.iter().any(|k| k == "quantity") {
            if let Some(num) = extract_first_positive_int(message) {
                updates.insert("quantity".into(), json!(num.to_string()));
                changed = true;
            }
        }
        if view.open_input_keys.iter().any(|k| k == "template") {
            if let Some(slug) = extract_template_slug(message) {
                updates.insert("template".into(), json!(slug));
                changed = true;
            } else if lower.contains("warm") || lower.contains("暖") || lower.contains("杂志") {
                updates.insert("template".into(), json!("warm-magazine"));
                changed = true;
            } else if lower.contains("flash") || lower.contains("快报") || lower.contains("极速") {
                updates.insert("template".into(), json!("flash-briefing"));
                changed = true;
            } else if lower.contains("cyber") || lower.contains("赛博") || lower.contains("科技") {
                updates.insert("template".into(), json!("cyber-editorial"));
                changed = true;
            }
        }
        if view.open_input_keys.iter().any(|k| k == "aspect") {
            if lower.contains("横屏") || lower.contains("16x9") || lower.contains("landscape") {
                updates.insert("aspect".into(), json!("landscape-16x9"));
                changed = true;
            } else if lower.contains("竖屏") || lower.contains("9x16") || lower.contains("vertical") {
                updates.insert("aspect".into(), json!("vertical-9x16"));
                changed = true;
            }
        }
        if view.open_input_keys.iter().any(|k| k == "voice_rate") {
            if lower.contains("快") || lower.contains("fast") {
                updates.insert("voice_rate".into(), json!("fast"));
                changed = true;
            } else if lower.contains("慢") || lower.contains("稳") || lower.contains("calm") {
                updates.insert("voice_rate".into(), json!("calm"));
                changed = true;
            }
        }
        if changed {
            return StewardAction::StagePublicHotUpdate { updates };
        }
    }

    // 6. 立刻运行/唤醒一轮
    if lower.contains("跑一轮")
        || lower.contains("执行一轮")
        || lower.contains("唤醒")
        || lower.contains("立刻运行")
        || lower.contains("马上跑")
    {
        return StewardAction::WakeRound;
    }

    // 7. 默认：公开状态巡检与汇报
    StewardAction::InspectPublicStatus
}

fn extract_template_slug(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_lowercase() || bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_lowercase()
                    || bytes[i].is_ascii_digit()
                    || bytes[i] == b'-')
            {
                i += 1;
            }
            let cand = &text[start..i];
            if cand.contains('-')
                && !cand.starts_with('-')
                && !cand.ends_with('-')
                && cand.len() >= 4
                && !matches!(cand, "vertical-9x16" | "landscape-16x9")
            {
                return Some(cand.to_owned());
            }
        } else {
            i += 1;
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
    if let Some(note) = &view.author_business_note {
        lines.push(format!("作者业务关注点：{note}"));
    }
    lines.join(" ")
}
