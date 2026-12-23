//! R4d 实例管家与总控调度 AI · 公开契约类型、脱敏视野、动作风险分级、操作确认卡片与宿主硬权限闸门。

use super::format_inputs_human;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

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
    #[serde(default)]
    pub memory_facts: Map<String, Value>,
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
    /// 修改实例触发计划（manual / interval + 秒数，可选附带限时 run_for_secs 或定量 max_rounds）。
    UpdateTriggerSchedule {
        trigger_kind: String,
        #[serde(default)]
        interval_secs: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run_for_secs: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_rounds: Option<u64>,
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
            run_for_secs,
            max_rounds,
        } => {
            let mut new_desc = if trigger_kind == "interval" {
                format!("每 {} 秒自动触发", interval_secs.unwrap_or(60))
            } else {
                "手动 / 外部接口唤醒".into()
            };
            if let Some(secs) = run_for_secs.filter(|&s| s > 0) {
                new_desc.push_str(&format!("（持续 {:.1} 小时自动停机）", secs as f64 / 3600.0));
            }
            if let Some(mr) = max_rounds.filter(|&n| n > 0) {
                new_desc.push_str(&format!("（跑满 {mr} 轮自动停机）"));
            }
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

pub(super) fn value_as_compact(v: &Value) -> String {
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
            run_for_secs,
            max_rounds,
        } => {
            if let Some(s) = run_for_secs
                && *s > 86_400 * 30
            {
                return Err(("input.invalid", "限时自动停机时长不得超过 30 天".into()));
            }
            if let Some(r) = max_rounds
                && *r > 10_000
            {
                return Err(("input.invalid", "定量轮次上限不得超过 10000 轮".into()));
            }
            match trigger_kind.as_str() {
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
            }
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
