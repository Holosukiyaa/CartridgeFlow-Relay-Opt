//! R4a 轻量策略层 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 落实意图 I-033 / 0042：取代旧 AGF，把策略明确拆为三层：
//! 1. 默认配置层（平台给安全默认值与允许范围，作者/实例在范围内覆盖）
//! 2. 资源权限层（仅由使用者本机 bindings.json 决定，作者绝不可扩权）
//! 3. 业务要求层（作者定义公开表单、允许值与热更新边界，客户仅在开放范围内调整）

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// 平台基础策略边界（全局安全护栏）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasePolicyBounds {
    pub default_max_auto_retries: u32,
    pub max_auto_retries_limit: u32,
    pub default_missed_ask_threshold: u32,
    pub min_missed_ask_threshold: u32,
    pub max_missed_ask_threshold: u32,
    pub min_interval_secs: u64,
    pub max_interval_secs: u64,
    pub default_memory_max_entries: usize,
    pub max_memory_entries_limit: usize,
}

impl Default for BasePolicyBounds {
    fn default() -> Self {
        Self {
            default_max_auto_retries: 1,
            max_auto_retries_limit: 5,
            default_missed_ask_threshold: 3,
            min_missed_ask_threshold: 2,
            max_missed_ask_threshold: 30,
            min_interval_secs: 5,
            max_interval_secs: 86_400 * 30,
            default_memory_max_entries: 100,
            max_memory_entries_limit: 500,
        }
    }
}

/// 作者或实例配置提出的默认项覆盖请求（仅可覆盖允许范围内的默认配置，不可碰资源权限）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolicyOverrides {
    pub max_auto_retries: Option<u32>,
    pub missed_ask_threshold: Option<u32>,
    pub memory_max_entries: Option<usize>,
}

/// 三层合成后的生效策略（清晰标明每一项归属与权限边界）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EffectivePolicy {
    pub max_auto_retries: u32,
    pub missed_ask_threshold: u32,
    pub memory_max_entries: usize,
    pub min_interval_secs: u64,
    pub max_interval_secs: u64,
    pub resource_execution_authorized: bool,
    pub hot_update_scope: String,
    pub division_summary: Value,
}

pub fn resolve_policy_core(
    base: &BasePolicyBounds,
    overrides: &PolicyOverrides,
    user_execution_authorized: bool,
    open_input_keys: &[String],
) -> Result<EffectivePolicy, String> {
    let max_auto_retries = match overrides.max_auto_retries {
        Some(v) if v <= base.max_auto_retries_limit => v,
        Some(v) => {
            return Err(format!(
                "自动重试次数 {v} 超出平台基础上限 {}",
                base.max_auto_retries_limit
            ));
        }
        None => base.default_max_auto_retries,
    };

    let missed_ask_threshold = match overrides.missed_ask_threshold {
        Some(v) if (base.min_missed_ask_threshold..=base.max_missed_ask_threshold).contains(&v) => v,
        Some(v) => {
            return Err(format!(
                "连续漏跑询问阈值 {v} 超出允许范围 {}..={}",
                base.min_missed_ask_threshold, base.max_missed_ask_threshold
            ));
        }
        None => base.default_missed_ask_threshold,
    };

    let memory_max_entries = match overrides.memory_max_entries {
        Some(v) if (10..=base.max_memory_entries_limit).contains(&v) => v,
        Some(v) => {
            return Err(format!(
                "实例独立记忆条数上限 {v} 超出允许范围 10..={}",
                base.max_memory_entries_limit
            ));
        }
        None => base.default_memory_max_entries,
    };

    let hot_update_scope = if open_input_keys.is_empty() {
        "无开放公开输入项（仅按固定配置运行）".to_owned()
    } else {
        format!("仅允许下一轮热更新公开字段：{}", open_input_keys.join("、"))
    };

    let division_summary = json!({
        "default_config": {
            "owner": "平台基础默认值 + 允许范围内覆盖",
            "max_auto_retries": max_auto_retries,
            "missed_ask_threshold": missed_ask_threshold,
            "memory_max_entries": memory_max_entries
        },
        "resource_authority": {
            "owner": "仅由本机使用者 bindings.json 决定",
            "execution_authorized": user_execution_authorized
        },
        "business_requirement": {
            "owner": "卡带作者定义公开范围，客户仅调开放项",
            "open_inputs": open_input_keys
        }
    });

    Ok(EffectivePolicy {
        max_auto_retries,
        missed_ask_threshold,
        memory_max_entries,
        min_interval_secs: base.min_interval_secs,
        max_interval_secs: base.max_interval_secs,
        resource_execution_authorized: user_execution_authorized,
        hot_update_scope,
        division_summary,
    })
}

pub fn validate_interval_secs(base: &BasePolicyBounds, interval_secs: u64) -> Result<(), String> {
    if !(base.min_interval_secs..=base.max_interval_secs).contains(&interval_secs) {
        return Err(format!(
            "定时间隔 {interval_secs} 秒超出允许范围 {}..={} 秒",
            base.min_interval_secs, base.max_interval_secs
        ));
    }
    Ok(())
}
