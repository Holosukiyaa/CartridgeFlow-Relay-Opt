//! R4d 实例管家与总控调度 AI · 故障诊断、值班简报、0 Token 看门狗软异常检测与周期复盘优化 Loop。

use super::{
    BriefingQuickAction, OnDutyBriefing, StewardAction, StewardDiagnosis, StewardPublicView,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// 故障分析与有条件自动恢复判断（仅基于公开视野，绝不触碰私有实现；文案严格如实反映实际重试次数）。
pub fn diagnose_failure_core(
    view: &StewardPublicView,
    error_code: &str,
    attempts_used: u32,
) -> StewardDiagnosis {
    let boundary_note = "有限补步边界：只允许使用本轮已有成果与已授权工具收尾；严禁临时写代码、安装依赖、接入新服务或修改原卡带；若无法完成则诚实保留半成品与报错。";
    let actual_retries = attempts_used.saturating_sub(1);
    match error_code {
        "run.timeout" => StewardDiagnosis {
            severity: "warning".into(),
            summary: format!(
                "实例「{}」在最近一轮触达了运行总超时上限（run.timeout），进程已被有界中止并标记为未知态（unknown）；这通常不是代码报错崩溃，已完成步骤的本地缓存大概率已保留。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "请展开该轮次核对具体中止步骤；若属多模态生图或视频压制正常耗时，建议调大 bindings.json 中的 timeout_ms（最高支持 30 分钟）后手动重跑续接缓存。".into(),
        },
        "unknown" | "run.cancelled" | "run.transport" => StewardDiagnosis {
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
        "succeeded"
        | "ok"
        | "soft_anomaly"
        | "watchdog.duration_spike"
        | "watchdog.empty_output_streak" => StewardDiagnosis {
            severity: "info".into(),
            summary: format!(
                "实例「{}」最近一轮已正常执行成功（succeeded），产线并未中断；当前仅针对看门狗软提示复核节拍与耗时健康度。",
                view.instance_name
            ),
            can_auto_recover: false,
            fallback_boundary_note: boundary_note.into(),
            recommended_action: "只要单轮耗时显著小于触发间隔且无漏跑积压，即属真干活重轮的正常耗时，可保持当前频率继续值班。".into(),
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
                can_auto_recover: view.execution_authorized
                    && view.last_round_status.as_deref() != Some("unknown"),
                fallback_boundary_note: boundary_note.into(),
                recommended_action: "可由管家在已授权范围内执行一次有限补步收尾，或先保留半成品与报错等待调整参数。".into(),
            }
        }
    }
}

/// 构造自动值班诊断简报（供实例对话流置顶与 B6 QQ 邮箱通知共用）。
pub fn build_on_duty_briefing(
    view: &StewardPublicView,
    trigger_event: &str,
    error_code: &str,
    attempts_used: u32,
    now_epoch: u64,
) -> OnDutyBriefing {
    let briefing_id = format!("brief-{}-{now_epoch}", view.instance_id);
    if trigger_event == "missed_threshold" {
        let mut actions = Vec::new();
        if view.execution_authorized && view.last_round_status.as_deref() != Some("unknown") {
            actions.push(BriefingQuickAction {
                label: "补跑 1 轮".into(),
                prompt: "补跑一轮".into(),
                style: "primary".into(),
            });
        }
        actions.push(BriefingQuickAction {
            label: "跳过漏跑，等下一轮".into(),
            prompt: "跳过漏跑".into(),
            style: "soft".into(),
        });
        actions.push(BriefingQuickAction {
            label: "暂停守护".into(),
            prompt: "暂停守护".into(),
            style: "default".into(),
        });
        return OnDutyBriefing {
            briefing_id,
            generated_at_epoch: now_epoch,
            instance_id: view.instance_id.clone(),
            instance_name: view.instance_name.clone(),
            card_id: view.card_id.clone(),
            trigger_event: "missed_threshold".into(),
            severity: "warning".into(),
            error_code: format!("missed_{}_rounds", view.missed_pending_count),
            attempts_used: 0,
            summary: format!(
                "实例「{}」离线期间累计漏跑 {} 轮（已达询问阈值 {} 轮），管家已暂停自动补跑，等待您确认是否补跑 1 轮或直接跳过。",
                view.instance_name, view.missed_pending_count, view.missed_ask_threshold
            ),
            recommended_action: "确认无需补跑历史批次可点「跳过漏跑」；需要补发 1 轮可点「补跑 1 轮」。".into(),
            fallback_boundary_note: "离线漏跑不自动批量重放，防止外部工具产生意外重复副作用。".into(),
            can_auto_recover: false,
            suggested_quick_actions: actions,
            acknowledged: false,
        };
    }

    let diag = diagnose_failure_core(view, error_code, attempts_used.max(1));
    let mut actions = vec![BriefingQuickAction {
        label: "巡检状态与公开日志".into(),
        prompt: "巡检当前实例状态".into(),
        style: "soft".into(),
    }];
    if diag.can_auto_recover {
        actions.push(BriefingQuickAction {
            label: "唤醒重跑 1 轮".into(),
            prompt: "立刻跑一轮".into(),
            style: "primary".into(),
        });
    }
    actions.push(BriefingQuickAction {
        label: "暂停守护".into(),
        prompt: "暂停守护".into(),
        style: "default".into(),
    });
    OnDutyBriefing {
        briefing_id,
        generated_at_epoch: now_epoch,
        instance_id: view.instance_id.clone(),
        instance_name: view.instance_name.clone(),
        card_id: view.card_id.clone(),
        trigger_event: trigger_event.to_owned(),
        severity: diag.severity,
        error_code: error_code.to_owned(),
        attempts_used: attempts_used.max(1),
        summary: diag.summary,
        recommended_action: diag.recommended_action,
        fallback_boundary_note: diag.fallback_boundary_note,
        can_auto_recover: diag.can_auto_recover,
        suggested_quick_actions: actions,
        acknowledged: false,
    }
}

/// 供看门狗哨兵与周期复盘 Loop 使用的轻量轮次遥测快照（零跨房依赖、零源码泄露）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundTelemetrySnap {
    pub round_id: String,
    pub status: String,
    pub duration_ms: Option<u64>,
    pub outputs_summary: Value,
}

/// 0 Token 确定性看门狗检测到的软异常信号。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftAnomalySignal {
    pub code: String,
    pub title: String,
    pub summary: String,
    pub recommended_action: String,
}

/// 周期复盘优化 Loop 的结构化结论（同时落盘至 memory.facts 并推送至实例房间对话流）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReflectionOutcome {
    pub reflection_id: String,
    pub generated_at_epoch: u64,
    pub analyzed_rounds: usize,
    pub succeeded_rounds: usize,
    pub failed_rounds: usize,
    pub success_rate_pct: u32,
    pub avg_duration_ms: u64,
    pub empty_output_rounds: usize,
    pub summary: String,
    pub recommended_action: String,
    pub ai_enhanced: bool,
    pub facts_patch: Map<String, Value>,
    pub suggested_action: Option<StewardAction>,
}

fn is_zero_or_empty_scalar(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => {
            let t = s.trim();
            t.is_empty() || t == "0" || t == "0.0" || t == "无" || t == "null" || t == "[]"
        }
        Value::Number(n) => n.as_f64().is_some_and(|x| x == 0.0),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Bool(b) => !*b,
    }
}

/// 通用判定：本轮虽返回 succeeded，但公开产出为空或全部为 0（如采集 0 条 / 空成片）。
pub fn is_empty_or_zero_outputs(outputs: &Value) -> bool {
    match outputs {
        Value::Null => true,
        Value::Array(arr) => {
            if arr.is_empty() {
                return true;
            }
            arr.iter().all(|item| {
                if let Some(val) = item.get("value") {
                    is_zero_or_empty_scalar(val)
                } else {
                    is_zero_or_empty_scalar(item)
                }
            })
        }
        Value::Object(map) => map.is_empty() || map.values().all(is_zero_or_empty_scalar),
        other => is_zero_or_empty_scalar(other),
    }
}

/// 第一层看门狗哨兵（0 Token 确定性检测）：检测静默空产出、耗时飙升与近期高频失败。
pub fn evaluate_soft_anomaly(
    rounds: &[RoundTelemetrySnap],
    empty_streak_threshold: u32,
    spike_multiplier: f64,
) -> Option<SoftAnomalySignal> {
    evaluate_soft_anomaly_with_budget(rounds, empty_streak_threshold, spike_multiplier, None)
}

/// 带排程周期预算感知的看门狗哨兵：区分「秒级空转跳过轻轮」与「真实干活重轮」，且单轮耗时充裕处于排程预算内时不误报积压。
pub fn evaluate_soft_anomaly_with_budget(
    rounds: &[RoundTelemetrySnap],
    empty_streak_threshold: u32,
    spike_multiplier: f64,
    interval_secs: Option<u64>,
) -> Option<SoftAnomalySignal> {
    if rounds.is_empty() {
        return None;
    }

    // 1. 连续静默空产出 / 0 产出哨兵
    if empty_streak_threshold > 0 {
        let mut streak: u32 = 0;
        for r in rounds.iter().rev() {
            if r.status == "succeeded" && is_empty_or_zero_outputs(&r.outputs_summary) {
                streak += 1;
            } else {
                break;
            }
        }
        if streak >= empty_streak_threshold {
            return Some(SoftAnomalySignal {
                code: "watchdog.empty_output_streak".into(),
                title: format!("连续 {streak} 轮静默空产出预警"),
                summary: format!(
                    "实例最近连续 {streak} 轮虽未报错退出，但公开产出为空或全为 0（常见于上游原料断供、目标源限流或筛选条件过严）。"
                ),
                recommended_action: "建议先点开本房间「原料与素材仓」核查库存是否有新增，或通过管家切备用预设 / 放宽触发频率后复测。".into(),
            });
        }
    }

    // 2. 慢轮次 / 耗时异常飙升哨兵（至少 3 轮历史样本，且本轮 ≥ 15 秒；区分轻轮与重轮，并结合排程周期预算避免误报）
    if spike_multiplier > 1.0 && rounds.len() >= 4 {
        let latest = rounds.last().unwrap();
        if latest.status == "succeeded"
            && let Some(cur_ms) = latest.duration_ms
            && cur_ms >= 15_000
        {
            let within_safe_schedule_budget = interval_secs
                .filter(|&iv| iv >= 30)
                .is_some_and(|iv| cur_ms < 65_000 && (cur_ms as f64) < (iv as f64 * 1000.0 * 0.65));

            if !within_safe_schedule_budget {
                let prev_durs: Vec<u64> = rounds[..rounds.len() - 1]
                    .iter()
                    .rev()
                    .filter(|r| r.status == "succeeded")
                    .filter_map(|r| r.duration_ms)
                    .take(10)
                    .collect();
                if prev_durs.len() >= 3 {
                    let heavy_prev: Vec<u64> = prev_durs.iter().copied().filter(|&d| d >= 6_000).collect();
                    let baseline_opt: Option<f64> = if heavy_prev.len() >= 2 {
                        Some(heavy_prev.iter().sum::<u64>() as f64 / heavy_prev.len() as f64)
                    } else if interval_secs.is_some() {
                        // 此前几乎全是 <6s 的静默跳过轻轮，仅在本轮逼近定时周期上限（≥75%）时才提示积压风险
                        let iv_ms = interval_secs.unwrap_or(180) as f64 * 1000.0;
                        if (cur_ms as f64) >= iv_ms * 0.75 {
                            Some(prev_durs.iter().sum::<u64>() as f64 / prev_durs.len() as f64)
                        } else {
                            None
                        }
                    } else {
                        Some(prev_durs.iter().sum::<u64>() as f64 / prev_durs.len() as f64)
                    };

                    if let Some(avg_ms) = baseline_opt
                        && avg_ms >= 500.0
                        && (cur_ms as f64) >= avg_ms * spike_multiplier
                    {
                        return Some(SoftAnomalySignal {
                            code: "watchdog.duration_spike".into(),
                            title: "单轮执行耗时异常飙升".into(),
                            summary: format!(
                                "本轮耗时 {:.1} 秒，是同类轮次均值（{:.1} 秒）的 {:.1} 倍，可能存在外部 API 抖动或积压风险。",
                                cur_ms as f64 / 1000.0,
                                avg_ms / 1000.0,
                                cur_ms as f64 / avg_ms
                            ),
                            recommended_action: "建议关注下一轮耗时趋势；若逼近定时周期上限，可让管家放宽定时频率避免轮次堆积。".into(),
                        });
                    }
                }
            }
        }
    }

    // 3. 近期高频失败哨兵（近 4 轮内 ≥ 2 次非成功）
    if rounds.len() >= 3 {
        let recent = &rounds[rounds.len().saturating_sub(4)..];
        let bad = recent
            .iter()
            .filter(|r| r.status == "failed" || r.status == "unknown")
            .count();
        if bad >= 2 {
            return Some(SoftAnomalySignal {
                code: "watchdog.failure_rate".into(),
                title: "近期失败率偏高预警".into(),
                summary: format!(
                    "最近 {} 轮中已有 {} 轮异常（失败或未知），产线稳定性下降。",
                    recent.len(),
                    bad
                ),
                recommended_action: "建议让管家诊断近期日志并先暂停高频触发，确认外部依赖或密钥恢复后再继续。".into(),
            });
        }
    }

    None
}

pub fn build_soft_anomaly_briefing(
    view: &StewardPublicView,
    sig: &SoftAnomalySignal,
    now_epoch: u64,
    ai_insight: Option<&str>,
) -> OnDutyBriefing {
    let summary = match ai_insight.map(str::trim).filter(|s| !s.is_empty()) {
        Some(extra) => format!("{} AI 深度研判：{}", sig.summary, extra),
        None => sig.summary.clone(),
    };
    let mut actions = vec![
        BriefingQuickAction {
            label: "让管家深度巡检".into(),
            prompt: format!("看门狗触发了「{}」，请结合最近几轮产出和日志给我排查建议", sig.title),
            style: "primary".into(),
        },
        BriefingQuickAction {
            label: "暂停守护排查".into(),
            prompt: "先暂停守护，我核查一下原料仓和参数后再恢复".into(),
            style: "soft".into(),
        },
    ];
    if view.trigger_kind == "interval" {
        let cur = view.interval_secs.unwrap_or(3600);
        let relaxed = (cur.saturating_mul(2)).min(view.max_interval_secs.max(cur));
        if relaxed > cur {
            actions.push(BriefingQuickAction {
                label: format!("放宽至每 {} 分钟", (relaxed / 60).max(1)),
                prompt: format!("把定时频率放宽到每 {} 秒自动跑一次", relaxed),
                style: "soft".into(),
            });
        }
    }
    OnDutyBriefing {
        briefing_id: format!("wd-{}-{now_epoch}", view.instance_id),
        generated_at_epoch: now_epoch,
        instance_id: view.instance_id.clone(),
        instance_name: view.instance_name.clone(),
        card_id: view.card_id.clone(),
        trigger_event: "soft_anomaly".into(),
        severity: "warning".into(),
        error_code: sig.code.clone(),
        attempts_used: 1,
        summary,
        recommended_action: sig.recommended_action.clone(),
        fallback_boundary_note: "看门狗哨兵仅观察公开产出与耗时，命中异常才会按需唤醒 AI 管家；绝不擅自修改源码或静默篡改高风险排程。".into(),
        can_auto_recover: false,
        suggested_quick_actions: actions,
        acknowledged: false,
    }
}

/// 周期复盘优化 Loop：汇总最近轮次稳定性、耗时与产出质量，沉淀至 memory.facts，并按需产出优化建议。
pub fn compute_reflection_outcome(
    view: &StewardPublicView,
    rounds: &[RoundTelemetrySnap],
    now_epoch: u64,
    ai_insight: Option<&str>,
) -> ReflectionOutcome {
    let window = &rounds[rounds.len().saturating_sub(12)..];
    let analyzed = window.len();
    let succeeded = window.iter().filter(|r| r.status == "succeeded").count();
    let failed = window
        .iter()
        .filter(|r| r.status == "failed" || r.status == "unknown")
        .count();
    let empty_out = window
        .iter()
        .filter(|r| r.status == "succeeded" && is_empty_or_zero_outputs(&r.outputs_summary))
        .count();
    let success_rate_pct = if analyzed == 0 {
        100
    } else {
        ((succeeded * 100) / analyzed) as u32
    };
    let durs: Vec<u64> = window.iter().filter_map(|r| r.duration_ms).collect();
    let avg_duration_ms = if durs.is_empty() {
        0
    } else {
        durs.iter().sum::<u64>() / durs.len() as u64
    };

    let mut suggested_action = None;
    let base_rec = if analyzed == 0 {
        "当前实例尚未积累历史轮次，先运行 1~2 轮后管家即可给出基于真实数据的节拍与参数优化建议。".to_owned()
    } else if empty_out >= 2 {
        if view.trigger_kind == "interval" {
            let cur = view.interval_secs.unwrap_or(3600);
            let next_secs = (cur.saturating_mul(2)).clamp(view.min_interval_secs, view.max_interval_secs);
            if next_secs > cur {
                suggested_action = Some(StewardAction::UpdateTriggerSchedule {
                    trigger_kind: "interval".into(),
                    interval_secs: Some(next_secs),
                    run_for_secs: None,
                    max_rounds: None,
                });
            }
        }
        format!(
            "近 {analyzed} 轮中有 {empty_out} 轮成功但产出为空/0，建议检查本房间原料仓更新频率，并适当拉长定时周期减少空转。"
        )
    } else if failed > 0 && success_rate_pct < 80 {
        format!(
            "近 {analyzed} 轮成功率为 {success_rate_pct}%（失败 {failed} 轮），建议先查看异常日志或切换更稳妥的场景预设。"
        )
    } else {
        format!(
            "近 {analyzed} 轮运行健康（成功率 {success_rate_pct}%，平均耗时 {:.1} 秒），当前节奏与参数组合稳定，可继续保持值班。",
            avg_duration_ms as f64 / 1000.0
        )
    };

    let (summary, ai_enhanced) = match ai_insight.map(str::trim).filter(|s| !s.is_empty()) {
        Some(extra) => (
            format!(
                "【周期复盘】近 {analyzed} 轮：成功 {succeeded} / 异常 {failed} / 空产出 {empty_out}（成功率 {success_rate_pct}%，均耗 {:.1}s）。AI 管家洞察：{extra}",
                avg_duration_ms as f64 / 1000.0
            ),
            true,
        ),
        None => (
            format!(
                "【周期复盘】近 {analyzed} 轮：成功 {succeeded} / 异常 {failed} / 空产出 {empty_out}（成功率 {success_rate_pct}%，均耗 {:.1}s）。",
                avg_duration_ms as f64 / 1000.0
            ),
            false,
        ),
    };

    let mut facts_patch = Map::new();
    facts_patch.insert("last_reflection_epoch".into(), json!(now_epoch));
    facts_patch.insert("last_reflection_summary".into(), json!(summary.clone()));
    facts_patch.insert("last_reflection_recommendation".into(), json!(base_rec.clone()));
    facts_patch.insert("recent_success_rate_pct".into(), json!(success_rate_pct));
    facts_patch.insert("recent_avg_duration_ms".into(), json!(avg_duration_ms));
    facts_patch.insert("recent_empty_output_rounds".into(), json!(empty_out));

    ReflectionOutcome {
        reflection_id: format!("refl-{}-{now_epoch}", view.instance_id),
        generated_at_epoch: now_epoch,
        analyzed_rounds: analyzed,
        succeeded_rounds: succeeded,
        failed_rounds: failed,
        success_rate_pct,
        avg_duration_ms,
        empty_output_rounds: empty_out,
        summary,
        recommended_action: base_rec,
        ai_enhanced,
        facts_patch,
        suggested_action,
    }
}
