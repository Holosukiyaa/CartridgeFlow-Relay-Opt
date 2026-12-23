//! R4 运行实例与管家 · 核心数据结构、请求协议与公开输入物化校验。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;

pub const MAX_CONFIG_BYTES: usize = 262_144;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopRole {
    Author,
    Runtime,
}

impl DesktopRole {
    pub fn as_str(self) -> &'static str {
        match self {
            DesktopRole::Author => "author",
            DesktopRole::Runtime => "runtime",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: &'static str,
}

pub fn api_error(code: &str) -> ApiError {
    ApiError {
        code: match code {
            "run.card" | "run.card_changed" | "card.changed" => "card.changed",
            "run.conflict" => "run.conflict",
            "run.inputs" | "run.arguments" | "run.limit" | "input.invalid" => "input.invalid",
            "run.binding" | "run.denied" => "run.denied",
            "run.integrity" | "record.integrity" => "record.integrity",
            "operation.denied" => "operation.denied",
            "run.cancelled" => "run.cancelled",
            "run.timeout" => "run.timeout",
            "run.cleanup" => "run.cleanup",
            "run.busy" => "run.busy",
            "instance.busy" => "instance.busy",
            "run.capacity" => "run.capacity",
            _ => "run.unavailable",
        },
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopConfig {
    pub schema: String,
    pub cards_root: PathBuf,
    pub runs_root: PathBuf,
    pub bindings: Value,
    pub cards: Vec<DesktopCard>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopCard {
    pub id: String,
    pub path: String,
    pub digest: String,
    pub title: String,
    pub inputs: Vec<DesktopInput>,
    pub fixed_inputs: Map<String, Value>,
    pub outputs: Vec<DesktopOutput>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopInput {
    pub key: String,
    pub label: String,
    pub default: String,
    pub choices: Vec<String>,
    pub max_chars: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopOutput {
    pub label: String,
    pub pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum DesktopRequest {
    Catalog {},
    Inspect {
        card_id: String,
    },
    Start {
        card_id: String,
        request_id: String,
        inputs: Map<String, Value>,
    },
    Read {
        card_id: String,
        request_id: String,
    },
    Cancel {
        card_id: String,
        request_id: String,
    },
    InstanceList {},
    InstanceCreate {
        card_id: String,
        name: String,
        trigger_kind: String,
        interval_secs: Option<u64>,
        #[serde(default)]
        daily_time: Option<String>,
        #[serde(default)]
        tz_offset_mins: Option<i32>,
        inputs: Map<String, Value>,
        missed_ask_threshold: Option<u32>,
        #[serde(default)]
        run_for_secs: Option<u64>,
        #[serde(default)]
        max_rounds: Option<u64>,
        #[serde(default)]
        on_complete_wake_instance_id: Option<String>,
        #[serde(default)]
        auto_wake_on_fresh_count: Option<u64>,
    },
    InstanceUpdateInputs {
        instance_id: String,
        inputs: Map<String, Value>,
    },
    InstanceToggle {
        instance_id: String,
        action: String,
    },
    InstanceWake {
        instance_id: String,
        reason: Option<String>,
    },
    InstanceResolveMissed {
        instance_id: String,
        decision: String,
    },
    InstanceDetail {
        instance_id: String,
    },
    InstanceUpdateTrigger {
        instance_id: String,
        trigger_kind: String,
        interval_secs: Option<u64>,
        #[serde(default)]
        daily_time: Option<String>,
        #[serde(default)]
        tz_offset_mins: Option<i32>,
        #[serde(default)]
        run_for_secs: Option<u64>,
        #[serde(default)]
        max_rounds: Option<u64>,
        #[serde(default)]
        on_complete_wake_instance_id: Option<String>,
        #[serde(default)]
        auto_wake_on_fresh_count: Option<u64>,
    },
    InstanceUpdateWatchdog {
        instance_id: String,
        #[serde(default)]
        enabled: Option<bool>,
        #[serde(default)]
        empty_output_streak_threshold: Option<u32>,
        #[serde(default)]
        duration_spike_multiplier: Option<f64>,
        #[serde(default)]
        reflect_every_n_rounds: Option<u32>,
        #[serde(default)]
        run_for_secs: Option<u64>,
        #[serde(default)]
        max_rounds: Option<u64>,
        #[serde(default)]
        on_complete_wake_instance_id: Option<String>,
        #[serde(default)]
        auto_wake_on_fresh_count: Option<u64>,
        #[serde(default)]
        daily_token_limit: Option<u64>,
        #[serde(default)]
        daily_cost_limit_usd: Option<f64>,
        #[serde(default)]
        budget_warn_pct: Option<u32>,
        #[serde(default)]
        round_token_spike_limit: Option<u64>,
        #[serde(default)]
        budget_pause_on_limit: Option<bool>,
    },
    InstanceRunReflection {
        instance_id: String,
    },
    InstanceDelete {
        instance_id: String,
    },
    UsageOverview {},
    BudgetUpdate {
        scope: String, // "fleet" | "instance"
        #[serde(default)]
        instance_id: Option<String>,
        #[serde(default)]
        daily_token_limit: Option<u64>,
        #[serde(default)]
        daily_cost_limit_usd: Option<f64>,
        #[serde(default)]
        warn_pct: Option<u32>,
        #[serde(default)]
        round_token_spike_limit: Option<u64>,
        #[serde(default)]
        pause_on_limit: Option<bool>,
    },
    CardReleasesList {
        #[serde(default)]
        card_id: Option<String>,
    },
    CardHotReload {},
    CardRollbackRelease {
        card_id: String,
        #[serde(default)]
        target_rev: Option<String>,
        #[serde(default)]
        reason: Option<String>,
    },
    StewardAsk {
        instance_id: String,
        message: String,
        #[serde(default)]
        confirm_policy: Option<String>,
    },
    StewardHistory {
        instance_id: String,
    },
    StewardConfirmProposal {
        scope: String,
        #[serde(default)]
        instance_id: Option<String>,
        proposal_id: String,
        decision: String,
    },
    StewardAckBriefing {
        instance_id: String,
    },
    FleetOverview {},
    FleetAsk {
        message: String,
        #[serde(default)]
        confirm_policy: Option<String>,
    },
    StewardEngineGet {},
    StewardEngineSave {
        config: Value,
    },
    StewardEngineTest {},
}

#[derive(Debug, Clone, Serialize)]
pub struct DesktopPushEvent {
    pub kind: String,
    pub card_id: String,
    pub request_id: String,
    pub step_id: Option<String>,
    pub status: String,
}

pub fn is_valid_instance_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= 80
}

pub fn is_bounded_value(value: &Value) -> bool {
    fn walk(value: &Value, depth: usize) -> bool {
        match value {
            Value::Array(a) => depth < 32 && a.iter().all(|v| walk(v, depth + 1)),
            Value::Object(o) => depth < 32 && o.values().all(|v| walk(v, depth + 1)),
            Value::Number(n) => n
                .as_f64()
                .is_some_and(|n| n.is_finite() && n.abs() <= 9_007_199_254_740_991.0),
            _ => true,
        }
    }
    walk(value, 0) && serde_json::to_vec(value).is_ok_and(|v| v.len() <= MAX_CONFIG_BYTES)
}

impl DesktopInput {
    pub fn accepts(&self, value: &str) -> bool {
        value.chars().count() <= self.max_chars
            && (self.choices.is_empty() || self.choices.iter().any(|s| s == value))
    }
}

impl DesktopCard {
    pub fn materialize(
        &self,
        supplied: Map<String, Value>,
        contract: &Value,
        value_matches: &dyn Fn(&Value, &Value) -> bool,
    ) -> Result<Map<String, Value>, String> {
        if supplied
            .keys()
            .any(|k| !self.inputs.iter().any(|i| &i.key == k))
        {
            return Err("提交了未在公开表单中声明的输入字段".into());
        }
        let mut result = self.fixed_inputs.clone();
        for input in &self.inputs {
            let value = supplied
                .get(&input.key)
                .cloned()
                .unwrap_or_else(|| input.default.clone().into());
            if !value.as_str().is_some_and(|s| input.accepts(s)) {
                return Err(format!("输入项 `{}` 超出长度或不在可选范围", input.key));
            }
            result.insert(input.key.clone(), value);
        }
        if !is_bounded_value(&Value::Object(result.clone())) {
            return Err("展开后的输入对象超出安全上限".into());
        }
        if contract.is_null() {
            return Ok(result);
        }
        if self
            .inputs
            .iter()
            .any(|i| contract["inputs"][&i.key]["type"] != "string")
        {
            return Err("公开桌面表单项必须对应卡带中 string 类型的输入".into());
        }
        for output in &self.outputs {
            let tail = output
                .pointer
                .strip_prefix("/outputs/")
                .ok_or_else(|| "输出指针必须以 /outputs/ 开头".to_owned())?;
            let name = tail
                .split('/')
                .next()
                .ok_or_else(|| "输出指针缺少字段名".to_owned())?
                .replace("~1", "/")
                .replace("~0", "~");
            let output_type = contract["outputs"]
                .get(&name)
                .ok_or_else(|| format!("输出指针引用的 `{name}` 不存在于卡带输出中"))?["type"]
                .as_str();
            if !tail.contains('/') && matches!(output_type, Some("object" | "array")) {
                return Err("公开结果展示只能指向叶子标量值，不能直接暴露整块对象或数组".into());
            }
        }
        let declarations = contract["inputs"]
            .as_object()
            .ok_or_else(|| "卡带缺少 inputs 定义".to_owned())?;
        if result.keys().any(|k| !declarations.contains_key(k)) {
            return Err("固定输入包含卡带未声明的键".into());
        }
        for (name, spec) in declarations {
            let Some(value) = result.get(name) else {
                if spec["required"] == true {
                    return Err(format!("缺少必填输入 `{name}`"));
                }
                continue;
            };
            if !value_matches(value, &spec["type"]) {
                return Err(format!("输入 `{name}` 类型与卡带声明不符"));
            }
        }
        Ok(result)
    }
}
