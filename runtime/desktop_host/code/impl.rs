//! R4 运行实例与管家 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责 relay.desktop/1 配置校验、公开输入物化、结果投影与错误码收口，以及无 1ms 忙轮询的桌面运行实例状态机数据结构。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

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

fn is_valid_text(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 120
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

pub struct ConfigDeps<'a> {
    pub is_valid_id: &'a dyn Fn(&str) -> bool,
    pub is_digest: &'a dyn Fn(&str) -> bool,
    pub canonical_dir: &'a dyn Fn(&Path) -> Result<PathBuf, String>,
    pub paths_overlap: &'a dyn Fn(&Path, &Path) -> bool,
    pub value_matches: &'a dyn Fn(&Value, &Value) -> bool,
}

pub fn load_config_core(
    path: &Path,
    inspect_card: &dyn Fn(&Path, &str) -> Result<Value, String>,
    deps: &ConfigDeps<'_>,
) -> Result<DesktopConfig, String> {
    if !path.is_absolute() {
        return Err("桌面配置文件路径必须是绝对路径".into());
    }
    let file = File::open(path).map_err(|e| format!("打开桌面配置文件失败：{e}"))?;
    if !file
        .metadata()
        .map_err(|e| format!("读取配置元数据失败：{e}"))?
        .is_file()
    {
        return Err("桌面配置路径不是普通文件".into());
    }
    let mut raw = Vec::new();
    file.take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|e| format!("读取桌面配置内容失败：{e}"))?;
    if raw.len() > MAX_CONFIG_BYTES {
        return Err("桌面配置文件超过 256 KiB 上限".into());
    }
    let mut config: DesktopConfig =
        serde_json::from_slice(&raw).map_err(|e| format!("解析 relay.desktop/1 失败：{e}"))?;
    if config.schema != "relay.desktop/1" || !(1..=32).contains(&config.cards.len()) {
        return Err("配置 schema 必须为 relay.desktop/1 且包含 1~32 张卡带".into());
    }
    config.cards_root = (deps.canonical_dir)(&config.cards_root)?;
    config.runs_root = (deps.canonical_dir)(&config.runs_root)?;
    if (deps.paths_overlap)(&config.cards_root, &config.runs_root) {
        return Err("cards_root 与 runs_root 不得重叠".into());
    }
    if !config.bindings.is_null()
        && !config
            .bindings
            .as_str()
            .is_some_and(|p| Path::new(p).is_absolute())
    {
        return Err("bindings 必须为 null 或绝对路径字符串".into());
    }

    let (mut ids, mut digests) = (BTreeSet::new(), BTreeSet::new());
    for card in &mut config.cards {
        if !(deps.is_valid_id)(&card.id)
            || !ids.insert(card.id.clone())
            || !digests.insert(card.digest.clone())
            || !is_valid_text(&card.title)
            || card.inputs.len() > 64
            || card.outputs.len() > 64
            || !(deps.is_digest)(&card.digest)
        {
            return Err(format!("卡带条目 `{}` 标识、标题或摘要不合法", card.id));
        }
        let inspected = inspect_card(&config.cards_root, &card.path)?;
        if inspected["error"]["code"] == "card.io" {
            return Err(format!("无法读取卡带 `{}`", card.path));
        }
        let contract = if inspected["validation"]["digest"] == card.digest {
            inspected["card"].clone()
        } else {
            Value::Null
        };
        let mut keys = BTreeSet::new();
        for input in &card.inputs {
            if !keys.insert(&input.key)
                || card.fixed_inputs.contains_key(&input.key)
                || !is_valid_text(&input.label)
                || !(1..=4096).contains(&input.max_chars)
                || !input.accepts(&input.default)
                || input
                    .choices
                    .iter()
                    .any(|s| s.chars().count() > input.max_chars)
            {
                return Err(format!("卡带 `{}` 输入项 `{}` 配置不合法", card.id, input.key));
            }
        }
        for output in &card.outputs {
            let tail = output
                .pointer
                .strip_prefix("/outputs/")
                .ok_or_else(|| "输出指针必须以 /outputs/ 开头".to_owned())?;
            let bad_escape = tail.split('/').any(|s| {
                let mut chars = s.chars();
                while let Some(c) = chars.next() {
                    if c == '~' && !matches!(chars.next(), Some('0' | '1')) {
                        return true;
                    }
                }
                false
            });
            if !is_valid_text(&output.label) || bad_escape {
                return Err(format!("卡带 `{}` 输出指针 `{}` 转义非法", card.id, output.pointer));
            }
        }
        card.materialize(Map::new(), &contract, deps.value_matches)?;
    }
    Ok(config)
}

/// 把底层运行报告安全投影给桌面界面：仅暴露配置允许的标量输出和步骤状态枚举，绝不泄露敏感参数或本机路径。
pub fn project_run_report(card: &DesktopCard, id: &str, report: &Value, integrity: &str) -> Value {
    let raw_status = match report["status"].as_str() {
        Some(s @ ("running" | "succeeded" | "failed" | "unknown" | "rejected" | "cancelled")) => s,
        _ => "unknown",
    };
    let mut outputs = Vec::new();
    let mut failure = report
        .get("error")
        .map(|e| api_error(e["code"].as_str().unwrap_or("")));
    let mut status = if raw_status == "succeeded"
        && (report["cleanup_unconfirmed"] == true || integrity != "verified" || failure.is_some())
    {
        "unknown"
    } else {
        raw_status
    };
    if status == "succeeded" && integrity == "verified" && failure.is_none() {
        for output in &card.outputs {
            match report
                .pointer(&output.pointer)
                .filter(|v| !v.is_object() && !v.is_array())
            {
                Some(value) => outputs.push(json!({"label": output.label, "value": value})),
                None => {
                    outputs.clear();
                    status = "failed";
                    failure = Some(api_error("run.unavailable"));
                    break;
                }
            }
        }
    } else if status != "running" && failure.is_none() {
        failure = Some(api_error("run.unavailable"));
    }

    let steps: Vec<Value> = report["steps"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let step_id = s.get("id")?.as_str()?;
                    let step_status = s.get("status")?.as_str().unwrap_or("not_started");
                    Some(json!({"id": step_id, "status": step_status}))
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "card_id": card.id,
        "request_id": id,
        "status": status,
        "integrity": integrity,
        "steps": steps,
        "outputs": outputs,
        "error": failure
    })
}

/// 读取卡带目录下的公开呈现元数据（仅提取人话参数注释 `input_meta`、公开策略预设 `presets`、
/// 公开下挂仓清单 `attached_vaults` 与有界槽公开摘要 `slots_public`；严格不暴露源码、私有提示词或代码锚点）。
pub fn load_card_public_meta(cards_root: &Path, card_rel_path: &str) -> Value {
    let rel_p = Path::new(card_rel_path);
    let card_dir = match rel_p.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => cards_root.join(parent),
        None => cards_root.to_path_buf(),
    };
    let mut input_meta = Value::Object(Map::new());
    let mut attached_vaults: Vec<Value> = Vec::new();
    let mut slots_public: Vec<Value> = Vec::new();
    let mut card_summary = String::new();

    if let Ok(raw) = std::fs::read_to_string(card_dir.join("slots.json")) {
        if let Ok(doc) = serde_json::from_str::<Value>(&raw) {
            if let Some(s) = doc["summary"].as_str() {
                card_summary = s.to_owned();
            }
            if let Some(im) = doc.get("input_meta").filter(|v| v.is_object()) {
                input_meta = im.clone();
            }
            if let Some(arr) = doc.get("attached_vaults").and_then(Value::as_array) {
                for v in arr {
                    if let Some(id) = v["id"].as_str().filter(|s| !s.trim().is_empty()) {
                        attached_vaults.push(json!({
                            "id": id,
                            "kind": v["kind"].as_str().unwrap_or("docs_vault"),
                            "title": v["title"].as_str().unwrap_or(id),
                            "subtitle": v["subtitle"]
                                .as_str()
                                .or_else(|| v["description"].as_str())
                                .unwrap_or(""),
                            "attached_to_step": v["attached_to_step"].as_str().unwrap_or(""),
                            "dir": v.get("dir").cloned().unwrap_or(Value::Null),
                            "asset_dir": v.get("asset_dir").cloned().unwrap_or(Value::Null),
                            "db_path": v.get("db_path").cloned().unwrap_or(Value::Null),
                            "vault_path": v.get("vault_path").cloned().unwrap_or(Value::Null),
                            "entry": v.get("entry").cloned().unwrap_or(Value::Null),
                        }));
                    }
                }
            }
            if let Some(arr) = doc.get("slots").and_then(Value::as_array) {
                for sl in arr {
                    if let Some(id) = sl["id"].as_str().filter(|s| !s.trim().is_empty()) {
                        slots_public.push(json!({
                            "id": id,
                            "title": sl["title"].as_str().or_else(|| sl["label"].as_str()).unwrap_or(id),
                            "description": sl["description"].as_str().unwrap_or(""),
                            "kind": sl["kind"].as_str().unwrap_or("single_json"),
                            "input_key": sl.get("input_key").cloned().unwrap_or(Value::Null),
                            "dir": sl.get("dir").cloned().unwrap_or(Value::Null),
                            "file": sl.get("file").cloned().unwrap_or(Value::Null),
                        }));
                    }
                }
            }
        }
    }

    let mut presets: Vec<Value> = Vec::new();
    let mut default_preset_id = Value::Null;
    if let Ok(raw) = std::fs::read_to_string(card_dir.join("presets.json")) {
        if let Ok(doc) = serde_json::from_str::<Value>(&raw) {
            if let Some(dp) = doc.get("default_preset_id").and_then(Value::as_str) {
                default_preset_id = Value::String(dp.to_owned());
            }
            if let Some(arr) = doc.get("presets").and_then(Value::as_array) {
                for p in arr {
                    if let Some(id) = p["id"].as_str().filter(|s| !s.trim().is_empty()) {
                        presets.push(json!({
                            "id": id,
                            "name": p["name"].as_str().unwrap_or(id),
                            "description": p["description"].as_str().unwrap_or(""),
                            "badge": p["badge"].as_str().unwrap_or(""),
                            "inputs": p.get("inputs").cloned().unwrap_or_else(|| json!({})),
                            "stop_after": p.get("stop_after").cloned().unwrap_or(Value::Null),
                        }));
                    }
                }
            }
        }
    }

    json!({
        "summary": card_summary,
        "input_meta": input_meta,
        "default_preset_id": default_preset_id,
        "presets": presets,
        "attached_vaults": attached_vaults,
        "slots_public": slots_public,
    })
}

/// 只读探测卡带挂载的 SQLite `datastore` 中“24.5h 内未播且未剔除”的鲜活素材条数，供跨实例达标自动唤醒使用。
pub fn probe_card_fresh_unbroadcast_count(
    cards_root: &Path,
    card_rel_path: &str,
    now_epoch: u64,
) -> Option<u64> {
    let canon_root = std::fs::canonicalize(cards_root).ok()?;
    let rel_p = Path::new(card_rel_path);
    let card_dir = match rel_p.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => canon_root.join(parent),
        None => canon_root.clone(),
    };
    let raw = std::fs::read_to_string(card_dir.join("slots.json")).ok()?;
    let doc: Value = serde_json::from_str(&raw).ok()?;
    let vaults = doc.get("attached_vaults")?.as_array()?;
    let ds = vaults
        .iter()
        .find(|v| v["kind"].as_str() == Some("datastore"))?;
    let db_rel = ds["db_path"]
        .as_str()
        .or_else(|| ds["vault_path"].as_str())
        .or_else(|| ds["dir"].as_str())?;
    let db_candidate = card_dir.join(db_rel);
    let canon_db = std::fs::canonicalize(&db_candidate).ok()?;
    if !canon_db.starts_with(&canon_root) || !canon_db.is_file() {
        return None;
    }
    let cutoff = now_epoch.saturating_sub(88_200);
    let py_code = "import sqlite3,sys\np,c=sys.argv[1],int(sys.argv[2])\nconn=sqlite3.connect(f'file:{p}?mode=ro',uri=True,timeout=2.0)\ntry:\n cur=conn.execute(\"SELECT COUNT(*) FROM news_items WHERE COALESCE(used_in_video,'')='' AND COALESCE(editorial_flag,'normal')!='ignored' AND COALESCE(published_at,0)>=?\",(c,))\n print(cur.fetchone()[0])\nexcept Exception:\n try:\n  cur=conn.execute(\"SELECT COUNT(*) FROM news_items WHERE COALESCE(used_in_video,'')='' AND COALESCE(published_at,0)>=?\",(c,))\n  print(cur.fetchone()[0])\n except Exception:\n  print(-1)\nfinally:\n conn.close()";
    let mut cmd = std::process::Command::new("python");
    cmd.args(["-X", "utf8", "-c", py_code])
        .arg(&canon_db)
        .arg(cutoff.to_string());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    let val: i64 = txt.trim().parse().ok()?;
    if val >= 0 { Some(val as u64) } else { None }
}

// =========================================================================
// 不可变版本槽热更新与金丝雀自动回滚原语（纯本房内部实现，严禁覆盖 data/ 与 *.db）
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseHistoryItem {
    pub rev_id: String,
    pub digest: String,
    pub released_at_epoch: u64,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleasePointer {
    pub schema: String,
    pub card_id: String,
    pub current_rev: String,
    #[serde(default)]
    pub previous_rev: Option<String>,
    pub digest: String,
    #[serde(default = "default_canary_healthy")]
    pub canary_status: String, // "verifying" | "healthy" | "rolled_back"
    #[serde(default)]
    pub canary_failures: u32,
    #[serde(default = "default_canary_max_failures")]
    pub canary_max_failures: u32,
    #[serde(default)]
    pub released_at_epoch: u64,
    #[serde(default)]
    pub rollback_reason: Option<String>,
    #[serde(default)]
    pub history: Vec<ReleaseHistoryItem>,
}

fn default_canary_healthy() -> String {
    "healthy".into()
}

fn default_canary_max_failures() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingReleaseRecord {
    pub schema: String,
    pub card_id: String,
    pub target_rev: String,
    pub digest: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub requested_at_epoch: u64,
    #[serde(default)]
    pub note: String,
}

pub fn is_protected_runtime_rel(rel: &str) -> bool {
    let norm = rel.replace('\\', "/").to_ascii_lowercase();
    let trimmed = norm.trim_start_matches("./").trim_start_matches('/');
    trimmed == "data"
        || trimmed.starts_with("data/")
        || trimmed == "out"
        || trimmed.starts_with("out/")
        || trimmed == "cache"
        || trimmed.starts_with("cache/")
        || trimmed == "releases"
        || trimmed.starts_with("releases/")
        || trimmed.ends_with(".db")
        || trimmed.ends_with(".db-wal")
        || trimmed.ends_with(".db-shm")
        || trimmed.ends_with(".local.json")
        || trimmed.ends_with(".env")
        || trimmed.ends_with(".pem")
        || trimmed.contains("probe_token")
        || trimmed.contains("vps_probe")
}

fn is_safe_release_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 240 || rel.starts_with('/') || rel.starts_with('\\') || rel.contains('\0') {
        return false;
    }
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(':') {
            return false;
        }
    }
    true
}

pub fn atomic_write_bytes_rel(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let tmp = path.with_extension(format!(
        "reltmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&tmp, bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let src: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } == 0 {
            let err = std::io::Error::last_os_error();
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("原子替换文件失败：{err}"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Err(err) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("原子替换文件失败：{err}"));
        }
    }
    Ok(())
}

pub fn releases_dir_for_card(cards_root: &Path, card_id: &str) -> PathBuf {
    cards_root.join("_releases").join(card_id)
}

pub fn read_release_pointer(cards_root: &Path, card_id: &str) -> Option<ReleasePointer> {
    let p = releases_dir_for_card(cards_root, card_id).join("active_release.json");
    let raw = std::fs::read(&p).ok()?;
    serde_json::from_slice::<ReleasePointer>(&raw).ok()
}

pub fn write_release_pointer(cards_root: &Path, ptr: &ReleasePointer) -> Result<(), String> {
    let p = releases_dir_for_card(cards_root, &ptr.card_id).join("active_release.json");
    let bytes = serde_json::to_vec_pretty(ptr).map_err(|e| e.to_string())?;
    atomic_write_bytes_rel(&p, &bytes)
}

pub fn read_pending_release(cards_root: &Path, card_id: &str) -> Option<PendingReleaseRecord> {
    let p = releases_dir_for_card(cards_root, card_id).join("pending_release.json");
    let raw = std::fs::read(&p).ok()?;
    serde_json::from_slice::<PendingReleaseRecord>(&raw).ok()
}

pub fn list_pending_release_card_ids(cards_root: &Path) -> Vec<String> {
    let base = cards_root.join("_releases");
    let Ok(rd) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() && p.join("pending_release.json").is_file() {
            if let Some(cid) = p.file_name().and_then(|s| s.to_str()) {
                out.push(cid.to_owned());
            }
        }
    }
    out.sort();
    out
}

pub fn list_card_releases(cards_root: &Path, cards: &[DesktopCard], filter_card_id: Option<&str>) -> Value {
    let mut items = Vec::new();
    for c in cards {
        if let Some(f) = filter_card_id
            && c.id != f
        {
            continue;
        }
        let ptr = read_release_pointer(cards_root, &c.id);
        let pending = read_pending_release(cards_root, &c.id);
        let mut available_revs = Vec::new();
        let rdir = releases_dir_for_card(cards_root, &c.id);
        if let Ok(rd) = std::fs::read_dir(&rdir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() && p.join("card.json").is_file() {
                    if let Some(rn) = p.file_name().and_then(|s| s.to_str()) {
                        let meta_path = p.join("release_meta.json");
                        let meta = std::fs::read_to_string(&meta_path)
                            .ok()
                            .and_then(|s| serde_json::from_str::<Value>(&s).ok());
                        available_revs.push(json!({
                            "rev_id": rn,
                            "digest": meta.as_ref().and_then(|m| m["digest"].as_str()).unwrap_or(""),
                            "created_at_epoch": meta.as_ref().and_then(|m| m["created_at_epoch"].as_u64()).unwrap_or(0),
                            "note": meta.as_ref().and_then(|m| m["note"].as_str()).unwrap_or(""),
                        }));
                    }
                }
            }
        }
        available_revs.sort_by(|a, b| {
            b["created_at_epoch"]
                .as_u64()
                .unwrap_or(0)
                .cmp(&a["created_at_epoch"].as_u64().unwrap_or(0))
                .then_with(|| b["rev_id"].as_str().unwrap_or("").cmp(a["rev_id"].as_str().unwrap_or("")))
        });
        items.push(json!({
            "card_id": c.id,
            "title": c.title,
            "active_digest": c.digest,
            "current_rev": ptr.as_ref().map(|p| p.current_rev.clone()),
            "previous_rev": ptr.as_ref().and_then(|p| p.previous_rev.clone()),
            "canary_status": ptr.as_ref().map(|p| p.canary_status.clone()).unwrap_or_else(|| "legacy".into()),
            "canary_failures": ptr.as_ref().map(|p| p.canary_failures).unwrap_or(0),
            "canary_max_failures": ptr.as_ref().map(|p| p.canary_max_failures).unwrap_or(2),
            "released_at_epoch": ptr.as_ref().map(|p| p.released_at_epoch).unwrap_or(0),
            "rollback_reason": ptr.as_ref().and_then(|p| p.rollback_reason.clone()),
            "pending_release": pending,
            "history": ptr.as_ref().map(|p| p.history.clone()).unwrap_or_default(),
            "available_revs": available_revs,
        }));
    }
    json!({
        "ok": true,
        "releases": items,
    })
}

fn collect_non_protected_files_under(base: &Path, cur: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(rd) = std::fs::read_dir(cur) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with('.') || name == "__pycache__" || name == "release_meta.json" {
            continue;
        }
        let Ok(rel) = p.strip_prefix(base) else { continue };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if is_protected_runtime_rel(&rel_str) {
            continue;
        }
        if p.is_dir() {
            collect_non_protected_files_under(base, &p, out);
        } else if p.is_file() {
            if let Ok(bytes) = std::fs::read(&p) {
                if bytes.len() <= 16 * 1024 * 1024 {
                    out.push((rel_str, bytes));
                }
            }
        }
    }
}

/// 将不可变版本槽 `_releases/<card_id>/<target_rev>/` 原子激活至生产目录 `<cards_root>/<card_id>/`、
/// 同步 `bindings.json`、`runtime.json` 与 `active_release.json`，严禁触碰 `data/` 与 `*.db`。
#[allow(clippy::too_many_arguments)]
pub fn activate_release_rev_on_disk(
    config_path: &Path,
    cards_root: &Path,
    card_id: &str,
    target_rev: &str,
    is_rollback: bool,
    rollback_reason: Option<&str>,
    now_epoch: u64,
    validate_card_fn: &dyn Fn(&[u8]) -> Result<String, String>,
) -> Result<ReleasePointer, String> {
    if !is_safe_release_rel(card_id) || card_id.contains('/') || !is_safe_release_rel(target_rev) || target_rev.contains('/') {
        return Err("卡带 ID 或版本号非法".into());
    }
    let releases_card_root = releases_dir_for_card(cards_root, card_id);
    let rev_dir = releases_card_root.join(target_rev);
    let rev_card_path = rev_dir.join("card.json");
    if !rev_card_path.is_file() {
        return Err(format!("目标版本槽 `{target_rev}` 不存在或缺少 card.json"));
    }
    let card_bytes = std::fs::read(&rev_card_path).map_err(|e| format!("读取目标版本 card.json 失败：{e}"))?;
    let verified_digest = validate_card_fn(&card_bytes)?;
    let card_doc: Value = serde_json::from_slice(&card_bytes).map_err(|e| format!("解析目标版本 card.json 失败：{e}"))?;
    let rev_meta: Value = std::fs::read_to_string(rev_dir.join("release_meta.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}));

    let target_card_dir = cards_root.join(card_id);
    let mut existing_ptr = read_release_pointer(cards_root, card_id);

    // 若尚无版本指针且生产目录已存在旧版，自动备份为 baseline 以保障随时可回滚
    if existing_ptr.is_none() && target_card_dir.join("card.json").is_file() {
        let base_rev = format!("rev-baseline-{now_epoch}");
        let base_dir = releases_card_root.join(&base_rev);
        if std::fs::create_dir_all(&base_dir).is_ok() {
            let mut old_files = Vec::new();
            collect_non_protected_files_under(&target_card_dir, &target_card_dir, &mut old_files);
            let mut rel_names = Vec::new();
            for (rel, bytes) in old_files {
                if atomic_write_bytes_rel(&base_dir.join(&rel), &bytes).is_ok() {
                    rel_names.push(rel);
                }
            }
            let old_digest = std::fs::read(&target_card_dir.join("card.json"))
                .ok()
                .and_then(|b| validate_card_fn(&b).ok())
                .unwrap_or_default();
            let old_rt: Value = std::fs::read_to_string(config_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({}));
            let old_card_entry = old_rt["cards"]
                .as_array()
                .and_then(|arr| arr.iter().find(|c| c["id"].as_str() == Some(card_id)));
            let old_view = old_card_entry
                .map(|c| json!({
                    "inputs": c.get("inputs").cloned().unwrap_or_else(|| json!([])),
                    "fixed_inputs": c.get("fixed_inputs").cloned().unwrap_or_else(|| json!({})),
                    "outputs": c.get("outputs").cloned().unwrap_or_else(|| json!([])),
                }))
                .unwrap_or_else(|| json!({"inputs": [], "fixed_inputs": {}, "outputs": []}));
            let mut old_roles_snap = Map::new();
            if let Some(b_str) = old_rt["bindings"].as_str() {
                let bp = PathBuf::from(b_str);
                let b_path = if bp.is_absolute() { bp } else { config_path.parent().unwrap_or_else(|| Path::new(".")).join(bp) };
                if let Ok(raw_b) = std::fs::read_to_string(&b_path)
                    && let Ok(b_doc) = serde_json::from_str::<Value>(&raw_b)
                    && let Some(roles) = b_doc["roles"].as_object()
                    && let Ok(old_c_doc) = std::fs::read(&target_card_dir.join("card.json")).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
                    && let Some(tools) = old_c_doc["tools"].as_object()
                {
                    for t in tools.values() {
                        if let Some(rn) = t["role"].as_str()
                            && let Some(spec) = roles.get(rn)
                        {
                            old_roles_snap.insert(rn.to_owned(), spec.clone());
                        }
                    }
                }
            }
            let base_meta = json!({
                "schema": "relay.release-meta/1",
                "rev_id": base_rev,
                "card_id": card_id,
                "title": old_card_entry.and_then(|c| c["title"].as_str()).unwrap_or(card_id),
                "digest": old_digest,
                "view": old_view,
                "files": rel_names,
                "bindings_roles": Value::Object(old_roles_snap),
                "created_at_epoch": now_epoch,
                "note": "热更新前自动归档基线",
            });
            let _ = atomic_write_bytes_rel(
                &base_dir.join("release_meta.json"),
                &serde_json::to_vec_pretty(&base_meta).unwrap_or_default(),
            );
            existing_ptr = Some(ReleasePointer {
                schema: "relay.release-pointer/1".into(),
                card_id: card_id.to_owned(),
                current_rev: base_rev.clone(),
                previous_rev: None,
                digest: old_digest.clone(),
                canary_status: "healthy".into(),
                canary_failures: 0,
                canary_max_failures: 2,
                released_at_epoch: now_epoch,
                rollback_reason: None,
                history: vec![ReleaseHistoryItem {
                    rev_id: base_rev,
                    digest: old_digest,
                    released_at_epoch: now_epoch,
                    note: "热更新前自动归档基线".into(),
                    status: "healthy".into(),
                }],
            });
        }
    }

    // 同步版本槽内所有非运行态文件到 `<cards_root>/<card_id>/`（严格不动 data/ 与 *.db）
    std::fs::create_dir_all(&target_card_dir).map_err(|e| format!("创建生产卡带目录失败：{e}"))?;
    let mut rev_files = Vec::new();
    collect_non_protected_files_under(&rev_dir, &rev_dir, &mut rev_files);
    for (rel, bytes) in &rev_files {
        if !is_safe_release_rel(rel) || is_protected_runtime_rel(rel) {
            continue;
        }
        atomic_write_bytes_rel(&target_card_dir.join(rel), bytes)?;
    }

    // 读取并原子更新 runtime.json 与 bindings.json
    let runtime_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    let raw_rt = std::fs::read_to_string(config_path).map_err(|e| format!("读取 runtime.json 失败：{e}"))?;
    let mut rt_doc: Value = serde_json::from_str(&raw_rt).map_err(|e| format!("解析 runtime.json 失败：{e}"))?;

    if let Some(roles_obj) = rev_meta.get("bindings_roles").and_then(Value::as_object)
        && !roles_obj.is_empty()
    {
        let dst_b_path = rt_doc["bindings"]
            .as_str()
            .map(|s| {
                let p = PathBuf::from(s);
                if p.is_absolute() { p } else { runtime_dir.join(p) }
            })
            .unwrap_or_else(|| runtime_dir.join("bindings.json"));
        let mut dst_b_doc: Value = std::fs::read_to_string(&dst_b_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|v: &Value| v.is_object() && v["roles"].is_object())
            .unwrap_or_else(|| {
                json!({
                    "schema": "relay.bindings/1",
                    "timeout_ms": rev_meta["bindings_timeout_ms"].as_u64().unwrap_or(60000),
                    "roles": {}
                })
            });
        if let Some(dst_roles) = dst_b_doc["roles"].as_object_mut() {
            for (k, v) in roles_obj {
                dst_roles.insert(k.clone(), v.clone());
            }
        }
        atomic_write_bytes_rel(
            &dst_b_path,
            &serde_json::to_vec_pretty(&dst_b_doc).map_err(|e| e.to_string())?,
        )?;
        let clean_b = dst_b_path.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
        rt_doc["bindings"] = json!(clean_b);
    }

    let existing_entry = rt_doc["cards"]
        .as_array()
        .and_then(|arr| arr.iter().find(|c| c["id"].as_str() == Some(card_id)))
        .cloned();
    let title = rev_meta["title"]
        .as_str()
        .or_else(|| card_doc["title"].as_str())
        .or_else(|| existing_entry.as_ref().and_then(|e| e["title"].as_str()))
        .unwrap_or(card_id)
        .to_owned();
    let view_obj = rev_meta.get("view").filter(|v| v.is_object());
    let inputs = view_obj
        .and_then(|v| v.get("inputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("inputs")).cloned())
        .unwrap_or_else(|| json!([]));
    let fixed_inputs = view_obj
        .and_then(|v| v.get("fixed_inputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("fixed_inputs")).cloned())
        .unwrap_or_else(|| json!({}));
    let outputs = view_obj
        .and_then(|v| v.get("outputs"))
        .cloned()
        .or_else(|| existing_entry.as_ref().and_then(|e| e.get("outputs")).cloned())
        .unwrap_or_else(|| json!([]));

    let new_entry = json!({
        "id": card_id,
        "title": title,
        "path": format!("{card_id}/card.json"),
        "digest": verified_digest,
        "inputs": inputs,
        "fixed_inputs": fixed_inputs,
        "outputs": outputs,
    });
    if !rt_doc["cards"].is_array() {
        rt_doc["cards"] = json!([]);
    }
    if let Some(arr) = rt_doc["cards"].as_array_mut() {
        if let Some(slot) = arr.iter_mut().find(|c| c["id"].as_str() == Some(card_id)) {
            *slot = new_entry;
        } else {
            arr.push(new_entry);
        }
    }
    atomic_write_bytes_rel(
        config_path,
        &serde_json::to_vec_pretty(&rt_doc).map_err(|e| e.to_string())?,
    )?;

    let prev_rev = existing_ptr
        .as_ref()
        .map(|p| p.current_rev.clone())
        .filter(|r| r != target_rev);
    let mut history = existing_ptr.as_ref().map(|p| p.history.clone()).unwrap_or_default();
    let canary_status = if is_rollback {
        "rolled_back".to_owned()
    } else if prev_rev.is_some() {
        "verifying".to_owned()
    } else {
        "healthy".to_owned()
    };
    let note = if is_rollback {
        rollback_reason
            .map(|r| format!("回滚至此版本（原因：{r}）"))
            .unwrap_or_else(|| "手动回滚至此版本".into())
    } else {
        rev_meta["note"].as_str().unwrap_or("热更新上线").to_owned()
    };
    history.push(ReleaseHistoryItem {
        rev_id: target_rev.to_owned(),
        digest: verified_digest.clone(),
        released_at_epoch: now_epoch,
        note,
        status: canary_status.clone(),
    });
    if history.len() > 24 {
        let excess = history.len() - 24;
        history.drain(0..excess);
    }

    let next_ptr = ReleasePointer {
        schema: "relay.release-pointer/1".into(),
        card_id: card_id.to_owned(),
        current_rev: target_rev.to_owned(),
        previous_rev: prev_rev,
        digest: verified_digest,
        canary_status,
        canary_failures: 0,
        canary_max_failures: existing_ptr.as_ref().map(|p| p.canary_max_failures).unwrap_or(2),
        released_at_epoch: now_epoch,
        rollback_reason: if is_rollback {
            rollback_reason.map(str::to_owned)
        } else {
            None
        },
        history,
    };
    write_release_pointer(cards_root, &next_ptr)?;
    let _ = std::fs::remove_file(releases_card_root.join("pending_release.json"));
    Ok(next_ptr)
}

/// 远程/脚本推送文件包写入不可变版本槽并登记 `pending_release.json`（供 Linux B6 `POST /api/deploy-release` 调用）。
pub fn stage_remote_bundle_release(
    cards_root: &Path,
    card_id: &str,
    files: &[(String, Vec<u8>)],
    view: Option<&Value>,
    note: Option<&str>,
    now_epoch: u64,
    validate_card_fn: &dyn Fn(&[u8]) -> Result<String, String>,
) -> Result<PendingReleaseRecord, String> {
    if !is_safe_release_rel(card_id) || card_id.contains('/') {
        return Err("卡带 ID 非法".into());
    }
    let card_bytes = files
        .iter()
        .find(|(rel, _)| rel.replace('\\', "/") == "card.json")
        .map(|(_, b)| b.as_slice())
        .ok_or_else(|| "发布包缺少 card.json".to_owned())?;
    let digest = validate_card_fn(card_bytes)?;
    let card_doc: Value = serde_json::from_slice(card_bytes).map_err(|e| format!("解析 card.json 失败：{e}"))?;
    let declared_id = card_doc["id"].as_str().unwrap_or("");
    if declared_id != card_id {
        return Err(format!("card.json 声明的 id `{declared_id}` 与目标 `{card_id}` 不一致"));
    }
    let title = card_doc["title"].as_str().unwrap_or(card_id).to_owned();
    let rev_id = format!(
        "rev-{now_epoch}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_millis())
            .unwrap_or(0)
    );
    let releases_card_root = releases_dir_for_card(cards_root, card_id);
    let rev_dir = releases_card_root.join(&rev_id);
    std::fs::create_dir_all(&rev_dir).map_err(|e| format!("创建版本槽目录失败：{e}"))?;
    let mut written_files = Vec::new();
    for (rel, data) in files {
        let clean_rel = rel.replace('\\', "/");
        if !is_safe_release_rel(&clean_rel) || is_protected_runtime_rel(&clean_rel) {
            continue;
        }
        atomic_write_bytes_rel(&rev_dir.join(&clean_rel), data)?;
        written_files.push(clean_rel);
    }
    let meta = json!({
        "schema": "relay.release-meta/1",
        "rev_id": rev_id,
        "card_id": card_id,
        "title": title,
        "digest": digest,
        "view": view.cloned().unwrap_or(Value::Null),
        "files": written_files,
        "bindings_roles": {},
        "created_at_epoch": now_epoch,
        "note": note.unwrap_or("远程热更新推送"),
    });
    atomic_write_bytes_rel(
        &rev_dir.join("release_meta.json"),
        &serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?,
    )?;
    let pending = PendingReleaseRecord {
        schema: "relay.pending-release/1".into(),
        card_id: card_id.to_owned(),
        target_rev: rev_id,
        digest,
        title,
        requested_at_epoch: now_epoch,
        note: note.unwrap_or("远程热更新推送").to_owned(),
    };
    atomic_write_bytes_rel(
        &releases_card_root.join("pending_release.json"),
        &serde_json::to_vec_pretty(&pending).map_err(|e| e.to_string())?,
    )?;
    Ok(pending)
}
