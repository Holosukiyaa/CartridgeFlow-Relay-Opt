//! R4 运行实例与管家 · 配置加载、运行报告安全投影与卡带公开元数据探测。

use super::{DesktopCard, DesktopConfig, MAX_CONFIG_BYTES, api_error};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

fn is_valid_text(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 120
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
    if config.schema != "relay.desktop/1" || config.cards.len() > 32 {
        return Err("配置 schema 必须为 relay.desktop/1 且最多包含 32 张卡带".into());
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
    let canon_lossy = canon_db.to_string_lossy();
    let clean_db = canon_lossy
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .unwrap_or_else(|| canon_lossy.trim_start_matches(r"\\?\").to_owned());
    let py_code = "import pathlib,sqlite3,sys\np,c=sys.argv[1],int(sys.argv[2])\nuri=pathlib.Path(p).resolve().as_uri()+'?mode=ro'\nconn=sqlite3.connect(uri,uri=True,timeout=2.0)\ntry:\n cur=conn.execute(\"SELECT COUNT(*) FROM news_items WHERE COALESCE(used_in_video,'')='' AND COALESCE(editorial_flag,'normal')!='ignored' AND COALESCE(published_at,0)>=?\",(c,))\n print(cur.fetchone()[0])\nexcept Exception:\n try:\n  cur=conn.execute(\"SELECT COUNT(*) FROM news_items WHERE COALESCE(used_in_video,'')='' AND COALESCE(published_at,0)>=?\",(c,))\n  print(cur.fetchone()[0])\n except Exception:\n  print(-1)\nfinally:\n conn.close()";
    for py_bin in ["python3", "python"] {
        let mut cmd = std::process::Command::new(py_bin);
        cmd.args(["-X", "utf8", "-c", py_code])
            .arg(&clean_db)
            .arg(cutoff.to_string());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        if let Ok(out) = cmd.output()
            && out.status.success()
            && let Ok(val) = String::from_utf8_lossy(&out.stdout).trim().parse::<i64>()
        {
            return if val >= 0 { Some(val as u64) } else { None };
        }
    }
    None
}
