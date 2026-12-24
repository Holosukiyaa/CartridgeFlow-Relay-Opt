//! R4c 触发与恢复调度 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 落实意图 I-018 / I-019 / I-037 / I-038（记录 0049 / 0050 / 0052）：
//! - 重开 CF 后自动恢复活跃实例调度（用户主动暂停的保持暂停）
//! - 上一轮结果为 unknown 时绝不盲目重放外部副作用，标记待人工/管家确认
//! - 单次漏跑自动补做 1 轮并给出明确提醒
//! - 连续多次漏跑（达到策略可配阈值，绝不写死为一周）默认不补做，挂起待用户/管家确认

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RecoveryDecision {
    /// 用户主动暂停的实例，重开后保持暂停。
    KeepPaused,
    /// 此前已因故障或待确认挂起的实例，重开后保持待确认，绝不静默复活。
    KeepNeedsAttention,
    /// 手动/接口唤醒实例处于就绪态，无需定时补偿。
    ReadyManual,
    /// 上一轮存在未知外部副作用（unknown），绝不自动重放，交由用户/管家核查。
    HoldUnknownSideEffect { message: String },
    /// 活跃定时实例尚未过期，自动恢复下一次触发倒计时。
    ResumeSchedule { next_due_epoch: u64 },
    /// 离线期间漏跑 1 次（或未达连续多次询问阈值），自动补做 1 轮并留下提醒。
    AutoCatchUpOnce {
        missed_count: u32,
        next_due_epoch: u64,
        reminder: String,
    },
    /// 离线期间连续漏跑达到可配阈值，默认不补做，先询问用户（补跑一轮 / 跳过等下一轮）。
    AskUserBeforeCatchUp {
        missed_count: u32,
        threshold: u32,
        prompt: String,
    },
}

pub struct RecoveryInput<'a> {
    pub is_paused: bool,
    pub is_needs_attention: bool,
    pub is_interval: bool,
    pub interval_secs: Option<u64>,
    pub daily_time: Option<&'a str>,
    pub tz_offset_mins: Option<i32>,
    pub next_due_epoch: Option<u64>,
    pub last_round_status: Option<&'a str>,
    pub missed_ask_threshold: u32,
    pub now_epoch: u64,
}

pub fn compute_next_due_after(now_epoch: u64, interval_secs: u64) -> u64 {
    now_epoch.saturating_add(interval_secs.max(1))
}

/// 校验并规范化每日定点时刻（"HH:MM"，00:00..=23:59）。
pub fn parse_daily_hhmm(raw: &str) -> Option<(u32, u32, String)> {
    let trimmed = raw.trim();
    let (h_str, m_str) = trimmed.split_once(':')?;
    if h_str.is_empty() || h_str.len() > 2 || m_str.len() != 2 {
        return None;
    }
    let h: u32 = h_str.parse().ok()?;
    let m: u32 = m_str.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some((h, m, format!("{h:02}:{m:02}")))
}

/// 计算下一次本地每日定点 `"HH:MM"` 对应的 Unix 秒时间戳（默认 UTC+8 = +480 分钟，可按用户本地时区传入）。
pub fn compute_next_daily_due(now_epoch: u64, hhmm: &str, tz_offset_mins: i32) -> Option<u64> {
    let (h, m, _) = parse_daily_hhmm(hhmm)?;
    let offset_secs = (tz_offset_mins.clamp(-720, 840) as i64) * 60;
    let local_now = (now_epoch as i64).saturating_add(offset_secs);
    let day_start_local = local_now.div_euclid(86_400) * 86_400;
    let mut target_local = day_start_local + (h as i64) * 3600 + (m as i64) * 60;
    if target_local <= local_now {
        target_local += 86_400;
    }
    let due_utc = target_local - offset_secs;
    Some(due_utc.max((now_epoch as i64) + 1) as u64)
}

pub fn evaluate_recovery_core(input: &RecoveryInput<'_>) -> RecoveryDecision {
    if input.is_paused {
        return RecoveryDecision::KeepPaused;
    }
    if input.last_round_status == Some("unknown") {
        return RecoveryDecision::HoldUnknownSideEffect {
            message: "上一轮运行状态为未知（外部工具可能已产生副作用），重开后已自动挂起，绝不盲目重放，请先核查后再决定是否发起新单。".into(),
        };
    }
    if input.is_needs_attention {
        return RecoveryDecision::KeepNeedsAttention;
    }
    if !input.is_interval {
        return RecoveryDecision::ReadyManual;
    }
    let interval = input.interval_secs.unwrap_or(60).max(1);
    let compute_next = || -> u64 {
        if let Some(hhmm) = input.daily_time {
            let tz = input.tz_offset_mins.unwrap_or(480);
            if let Some(d) = compute_next_daily_due(input.now_epoch, hhmm, tz) {
                return d;
            }
        }
        compute_next_due_after(input.now_epoch, interval)
    };
    let due = input.next_due_epoch.unwrap_or_else(&compute_next);

    if input.now_epoch < due {
        return RecoveryDecision::ResumeSchedule { next_due_epoch: due };
    }

    let elapsed = input.now_epoch.saturating_sub(due);
    let missed_u64 = (elapsed / interval).saturating_add(1);
    let missed_count = u32::try_from(missed_u64).unwrap_or(u32::MAX);
    let threshold = input.missed_ask_threshold.max(2);
    let next_due = compute_next();

    if missed_count >= threshold {
        RecoveryDecision::AskUserBeforeCatchUp {
            missed_count,
            threshold,
            prompt: format!(
                "离线期间连续漏跑 {missed_count} 轮（已达询问阈值 {threshold} 轮），默认未自动补做。请确认：补跑一轮，还是跳过并继续等待下一轮？"
            ),
        }
    } else if missed_count == 1 {
        RecoveryDecision::AutoCatchUpOnce {
            missed_count: 1,
            next_due_epoch: next_due,
            reminder: "离线期间漏跑 1 轮，重新打开后已自动补做 1 轮并恢复定时计划。".into(),
        }
    } else {
        RecoveryDecision::AutoCatchUpOnce {
            missed_count,
            next_due_epoch: next_due,
            reminder: format!(
                "离线期间漏跑 {missed_count} 轮（未达连续询问阈值 {threshold} 轮），已合并自动补做 1 轮并恢复定时计划。"
            ),
        }
    }
}

pub fn is_interval_due(is_active: bool, is_interval: bool, next_due_epoch: Option<u64>, now_epoch: u64) -> bool {
    is_active && is_interval && next_due_epoch.is_some_and(|due| now_epoch >= due)
}
