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
    },
    InstanceRunReflection {
        instance_id: String,
    },
    InstanceDelete {
        instance_id: String,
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
