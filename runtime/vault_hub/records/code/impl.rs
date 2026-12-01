//! R3a 运行记录库：OS 排他锁、执行前落 intent.json、先抢 CommitFence 再原子落盘 record.json（修补原 F1 竞争缺口）、读回全量复验。

use cap_std::{ambient_authority, fs::{Dir, OpenOptions}};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    time::UNIX_EPOCH,
};

pub const MAX_RECORD_BYTES: usize = 4_194_304;
pub const MAX_SLOTS: usize = 32;

/// 取消与持久化提交之间的原子线性化栅栏。
/// 0=空闲, 1=已取消, 2=提交中, 3=已提交, 4=提交失败
#[derive(Default)]
pub struct CommitFence(AtomicU8);

impl CommitFence {
    /// true 表示成功阻止了提交；false 表示提交已经获胜。
    pub fn cancel(&self) -> bool {
        loop {
            match self.0.load(Ordering::Acquire) {
                0 => {
                    if self.0.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                        return true;
                    }
                }
                1 | 4 => return true,
                _ => return false,
            }
        }
    }

    pub fn committing(&self) -> bool { self.0.load(Ordering::Acquire) == 2 }
    pub fn committed(&self) -> bool { self.0.load(Ordering::Acquire) == 3 }
    pub fn is_cancelled(&self) -> bool { self.0.load(Ordering::Acquire) == 1 }

    pub fn begin(&self) -> Result<(), &'static str> {
        self.0
            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| "cancelled_before_commit")
    }

    pub fn mark_committed(&self) {
        self.0.store(3, Ordering::Release);
    }

    pub fn mark_failed(&self) {
        let _ = self.0.compare_exchange(2, 4, Ordering::AcqRel, Ordering::Acquire);
    }
}

#[derive(Debug, Clone)]
pub enum PublishFailure {
    CancelledBeforeCommit,
    Storage(String),
}

#[derive(Clone)]
struct Entry {
    intent: Value,
    report: Value,
    published: bool,
    interrupted: bool,
    poisoned: bool,
}

pub struct RecordDeps<'a> {
    pub parse_record_json: &'a dyn Fn(&[u8]) -> Result<Value, String>,
    pub canonical_digest: &'a dyn Fn(&Value) -> Result<String, String>,
    pub sha256_hex: &'a dyn Fn(&[u8]) -> String,
    pub is_hex: &'a dyn Fn(&str) -> bool,
    pub is_digest: &'a dyn Fn(&Value) -> bool,
    pub check_exact: &'a dyn Fn(&Value, &[&str], &[&str]) -> Result<(), String>,
    pub valid_id: &'a dyn Fn(&str) -> bool,
    pub validate_card_bytes: &'a dyn Fn(&[u8]) -> Value,
    pub value_matches: &'a dyn Fn(&Value, &Value) -> bool,
    pub check_value_bounds: &'a dyn Fn(&Value) -> Result<usize, String>,
    pub verify_artifacts: &'a dyn Fn(&Dir, &[Value]) -> Result<(), String>,
    pub dir_names: &'a dyn Fn(&Dir) -> Result<Vec<String>, String>,
    pub ordinary: &'a dyn Fn(&Dir, &str, bool) -> Result<(), String>,
    pub exists: &'a dyn Fn(&Dir, &str) -> Result<bool, String>,
    pub write_new_synced: &'a dyn Fn(&Dir, &str, &[u8]) -> Result<(), String>,
    pub sync_dir: &'a dyn Fn(&Dir) -> Result<(), String>,
}

struct StoreEntries {
    map: BTreeMap<String, Entry>,
    order: VecDeque<String>,
}

pub struct RecordStoreCore {
    root: Dir,
    _lock: File,
    runs: Dir,
    rolling_limit: Option<usize>,
    entries: Mutex<StoreEntries>,
}

const ROLLING_ORDER_FILE: &str = "rolling_order.json";

fn is_transient_run_dir(name: &str) -> bool {
    name.starts_with(".reserve-") || name.starts_with(".evict-")
}

fn load_rolling_order(root: &Dir) -> Vec<String> {
    let Ok(file) = root.open(ROLLING_ORDER_FILE) else {
        return Vec::new();
    };
    let mut raw = Vec::new();
    if file.take(262_144).read_to_end(&mut raw).is_err() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_slice::<Value>(&raw) else {
        return Vec::new();
    };
    if val["schema"] != "relay.rolling-order/1" {
        return Vec::new();
    }
    val["order"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn save_rolling_order(root: &Dir, order: &VecDeque<String>) {
    static ORDER_SEQ: AtomicU64 = AtomicU64::new(1);
    let body = json!({
        "schema": "relay.rolling-order/1",
        "order": order.iter().cloned().collect::<Vec<_>>(),
    });
    let Ok(bytes) = serde_json::to_vec(&body) else {
        return;
    };
    let tmp = format!(
        ".rolling_order.tmp-{}-{}",
        std::process::id(),
        ORDER_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let write_ok = (|| -> std::io::Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        let mut f = root.open_with(&tmp, &opts)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        if root.rename(&tmp, root, ROLLING_ORDER_FILE).is_err() {
            let _ = root.remove_file(ROLLING_ORDER_FILE);
            root.rename(&tmp, root, ROLLING_ORDER_FILE)?;
        }
        Ok(())
    })();
    if write_ok.is_err() {
        let _ = root.remove_file(&tmp);
    }
}

fn sweep_transient_dirs(runs: &Dir, deps: &RecordDeps<'_>, include_evict: bool) {
    if let Ok(names) = (deps.dir_names)(runs) {
        for name in names {
            let should_sweep = name.starts_with(".reserve-")
                || (include_evict && name.starts_with(".evict-"));
            if should_sweep {
                let _ = runs.remove_dir_all(&name);
            }
        }
    }
}

fn load_json(dir: &Dir, name: &str, deps: &RecordDeps<'_>) -> Result<Value, String> {
    (deps.ordinary)(dir, name, false)?;
    let file = dir.open(name).map_err(|e| format!("打开 `{name}` 失败：{e}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err(format!("`{name}` 不是普通文件"));
    }
    let mut bytes = Vec::new();
    file.take((MAX_RECORD_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("读取 `{name}` 失败：{e}"))?;
    (deps.parse_record_json)(&bytes)
}

fn make_envelope(schema: &str, payload: Value, deps: &RecordDeps<'_>) -> Result<Value, String> {
    Ok(json!({
        "schema": schema,
        "digest": (deps.canonical_digest)(&payload)?,
        "payload": payload
    }))
}

fn unwrap_envelope(value: Value, schema: &str, deps: &RecordDeps<'_>) -> Result<Value, String> {
    (deps.check_exact)(&value, &["schema", "payload", "digest"], &[])?;
    if value["schema"] != schema
        || !(deps.is_digest)(&value["digest"])
        || value["digest"] != (deps.canonical_digest)(&value["payload"])?
    {
        return Err(format!("信封 `{schema}` 校验或摘要不匹配"));
    }
    Ok(value["payload"].clone())
}

fn encode_record(value: &Value, deps: &RecordDeps<'_>) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    (deps.parse_record_json)(&bytes)?;
    Ok(bytes)
}

fn check_layout(dir: &Dir, deps: &RecordDeps<'_>) -> Result<(), String> {
    for name in (deps.dir_names)(dir)? {
        match name.as_str() {
            "intent.json" | "record.json" | "record.tmp" => (deps.ordinary)(dir, &name, false)?,
            "artifacts" => {
                (deps.ordinary)(dir, &name, true)?;
                let files = dir.open_dir(&name).map_err(|e| e.to_string())?;
                for file in (deps.dir_names)(&files)? {
                    let stem = file
                        .strip_suffix(".bin")
                        .or_else(|| file.strip_suffix(".tmp"))
                        .ok_or_else(|| format!("artifacts 目录中存在非法文件 `{file}`"))?;
                    if stem.len() != 4
                        || !stem.bytes().all(|b| b.is_ascii_digit())
                        || !(1..=16).contains(&stem.parse::<usize>().map_err(|_| "非法编号")?)
                    {
                        return Err(format!("产物文件名编号非法：`{file}`"));
                    }
                    (deps.ordinary)(&files, &file, false)?;
                }
            }
            other => return Err(format!("运行目录中存在未预期文件 `{other}`")),
        }
    }
    Ok(())
}

fn validate_intent(intent: &Value, key: &str, deps: &RecordDeps<'_>) -> Result<(), String> {
    (deps.check_exact)(intent, &["request_id", "card_digest", "input_digest", "card", "plan"], &[])?;
    if !(deps.is_digest)(&intent["input_digest"]) {
        return Err("intent.input_digest 非法".into());
    }
    let id = intent["request_id"].as_str().ok_or("intent.request_id 缺失")?;
    let bytes = serde_json::to_vec(&intent["card"]).map_err(|e| e.to_string())?;
    let validation = (deps.validate_card_bytes)(&bytes);
    if !(deps.valid_id)(id)
        || (deps.sha256_hex)(id.as_bytes()) != key
        || validation["valid"] != true
        || validation["digest"] != intent["card_digest"]
        || validation["plan"] != intent["plan"]
    {
        return Err("intent 内卡带快照、摘要或计划一致性校验失败".into());
    }
    Ok(())
}

fn interrupted_report(intent: &Value) -> Value {
    let steps: Vec<Value> = intent["plan"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| json!({"id": id, "status": "unknown"}))
        .collect();
    json!({
        "request_id": intent["request_id"],
        "card_digest": intent["card_digest"],
        "input_digest": intent["input_digest"],
        "status": "unknown",
        "artifacts": [],
        "steps": steps,
        "error": {
            "code": "run.interrupted",
            "path": "$",
            "message": "Run was interrupted; effects may have occurred."
        }
    })
}

fn validate_report(intent: &Value, report: &Value, terminal: bool, deps: &RecordDeps<'_>) -> Result<(), String> {
    (deps.check_exact)(
        report,
        &["request_id", "card_digest", "input_digest", "status", "steps"],
        &["artifacts", "record_path", "outputs", "error", "cleanup_unconfirmed"],
    )?;
    if ["request_id", "card_digest", "input_digest"].iter().any(|k| report[k] != intent[k]) {
        return Err("report 标识与 intent 不一致".into());
    }
    let steps = report["steps"].as_array().ok_or("report.steps 不是数组")?;
    let plan = intent["plan"].as_array().ok_or("intent.plan 不是数组")?;
    if steps.len() != plan.len() {
        return Err("report.steps 长度与 plan 不一致".into());
    }
    for (step, id) in steps.iter().zip(plan) {
        (deps.check_exact)(step, &["id", "status"], &[])?;
        let st = step["status"].as_str();
        if step["id"] != *id
            || !matches!(st, Some("not_started" | "running" | "succeeded" | "failed" | "unknown"))
            || (terminal && st == Some("running"))
        {
            return Err("report 步骤状态非法".into());
        }
    }
    if !terminal {
        return Ok(());
    }
    let files = report["artifacts"].as_array().ok_or("终态报告缺少 artifacts 数组")?;
    if files.iter().any(|f| {
        steps
            .iter()
            .find(|s| s["id"] == f["step_id"])
            .is_none_or(|s| !matches!(s["status"].as_str(), Some("succeeded" | "failed")))
    }) {
        return Err("产物引用了未完成或不存在的步骤".into());
    }
    let req_id = intent["request_id"].as_str().ok_or("缺少 request_id")?;
    let expected_path = format!("runs/{}/record.json", (deps.sha256_hex)(req_id.as_bytes()));
    if report["record_path"] != expected_path
        || report.get("cleanup_unconfirmed").is_some_and(|v| !v.is_boolean())
    {
        return Err("record_path 或 cleanup_unconfirmed 字段非法".into());
    }
    if report["status"] == "succeeded" {
        let outputs = report["outputs"].as_object().ok_or("成功报告缺少 outputs")?;
        let specs = intent["card"]["outputs"].as_object().ok_or("卡带 outputs 缺失")?;
        if report.get("error").is_some()
            || report["cleanup_unconfirmed"] == true
            || steps.iter().any(|s| s["status"] != "succeeded")
            || outputs.len() != specs.len()
        {
            return Err("成功报告字段与终态约束矛盾".into());
        }
        for (k, spec) in specs {
            let val = outputs.get(k).ok_or_else(|| format!("缺少输出 `{k}`"))?;
            if !(deps.value_matches)(val, &spec["type"]) || (deps.check_value_bounds)(val).is_err() {
                return Err(format!("输出 `{k}` 不满足卡带类型或边界要求"));
            }
        }
    } else {
        if !matches!(report["status"].as_str(), Some("failed" | "unknown" | "cancelled"))
            || report.get("outputs").is_some()
        {
            return Err("非成功终态报告状态非法或残留 outputs".into());
        }
        (deps.check_exact)(&report["error"], &["code", "path", "message"], &[])?;
        let code_ok = report["error"]["code"].as_str().is_some_and(|s| s.starts_with("run.") && s.len() > 4);
        let path_ok = report["error"]["path"].as_str().is_some_and(|s| s.starts_with('$'));
        let msg_ok = report["error"]["message"].as_str().is_some_and(|s| !s.is_empty());
        if !code_ok || !path_ok || !msg_ok {
            return Err("错误对象字段格式非法".into());
        }
    }
    Ok(())
}

pub fn mark_storage_failure(report: &mut Value) {
    if report.get("artifacts").is_none() {
        report["artifacts"] = json!([]);
    }
    report["status"] = "failed".into();
    report["error"] = json!({"code": "run.storage", "path": "$", "message": "Unable to store the run."});
    if let Some(obj) = report.as_object_mut() {
        obj.remove("outputs");
        obj.remove("record_path");
    }
}

impl RecordStoreCore {
    pub fn open(path: &Path, deps: &RecordDeps<'_>) -> Result<Self, String> {
        Self::open_with_limit(path, None, deps)
    }

    pub fn open_rolling(path: &Path, max_slots: usize, deps: &RecordDeps<'_>) -> Result<Self, String> {
        Self::open_with_limit(path, Some(max_slots.max(1)), deps)
    }

    fn open_with_limit(
        path: &Path,
        rolling_limit: Option<usize>,
        deps: &RecordDeps<'_>,
    ) -> Result<Self, String> {
        let is_rolling = rolling_limit.is_some();
        let is_allowed_root_entry = |name: &str| -> bool {
            if matches!(name, "lock" | "store.json" | "runs") {
                return true;
            }
            is_rolling && (name == ROLLING_ORDER_FILE || name.starts_with(".rolling_order.tmp-"))
        };

        let root = Dir::open_ambient_dir(path, ambient_authority())
            .map_err(|e| format!("无法打开存储根目录：{e}"))?;
        let before = (deps.dir_names)(&root)?;
        if !before.is_empty() && before.iter().any(|n| !is_allowed_root_entry(n)) {
            return Err("存储目录既不为空，也不是合法的 relay.store/1 结构".into());
        }
        if !before.is_empty()
            && !["lock", "store.json", "runs"]
                .iter()
                .all(|req| before.iter().any(|n| n == req))
        {
            return Err("存储目录既不为空，也不是合法的 relay.store/1 结构".into());
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(before.is_empty());
        #[cfg(windows)]
        {
            use cap_std::fs::OpenOptionsExt;
            options.share_mode(3);
        }
        let lock = root
            .open_with("lock", &options)
            .map_err(|e| format!("打开排他锁文件失败：{e}"))?
            .into_std();
        lock.try_lock().map_err(|_| "另一个进程已占用该运行记录目录排他锁")?;

        if before.is_empty() {
            if (deps.dir_names)(&root)? != ["lock"] {
                return Err("初始化空目录时检测到并发写入".into());
            }
            root.create_dir("runs").map_err(|e| format!("创建 runs 目录失败：{e}"))?;
            (deps.write_new_synced)(&root, "store.json", br#"{"schema":"relay.store/1"}"#)?;
            (deps.sync_dir)(&root)?;
        }

        if is_rolling {
            for name in (deps.dir_names)(&root)? {
                if name.starts_with(".rolling_order.tmp-") {
                    let _ = root.remove_file(&name);
                }
            }
        }

        let after = (deps.dir_names)(&root)?;
        if after.iter().any(|n| !is_allowed_root_entry(n))
            || !["lock", "store.json", "runs"]
                .iter()
                .all(|req| after.iter().any(|n| n == req))
        {
            return Err("存储根目录项不合法".into());
        }
        (deps.ordinary)(&root, "lock", false)?;
        if lock.metadata().map_err(|e| e.to_string())?.len() != 0 {
            return Err("lock 文件必须为空".into());
        }
        (deps.ordinary)(&root, "runs", true)?;
        if load_json(&root, "store.json", deps)? != json!({"schema": "relay.store/1"}) {
            return Err("store.json 版本标识不匹配".into());
        }

        let runs = root.open_dir("runs").map_err(|e| e.to_string())?;
        let raw_keys = (deps.dir_names)(&runs)?;
        let mut keys = Vec::new();
        for key in raw_keys {
            // 仅自动清理未原子发布完成的 .reserve-* 暂存目录，以及滚动模式下待删除的 .evict-* 目录。
            // 若某个 .evict-* 仍被外部句柄占用，忽略清理失败，绝不阻塞 open()。
            if key.starts_with(".reserve-") || (is_rolling && key.starts_with(".evict-")) {
                let _ = runs.remove_dir_all(&key);
                continue;
            }
            keys.push(key);
        }
        let slot_cap = rolling_limit.unwrap_or(MAX_SLOTS);
        if keys.len() > slot_cap {
            return Err(format!("已保存运行记录超过 {slot_cap} 槽上限"));
        }
        let mut map = BTreeMap::new();
        let mut fallback_mtimes: BTreeMap<String, u128> = BTreeMap::new();
        for key in keys {
            if !(deps.is_hex)(&key) {
                return Err(format!("非法运行子目录名 `{key}`"));
            }
            (deps.ordinary)(&runs, &key, true)?;
            let dir = runs.open_dir(&key).map_err(|e| e.to_string())?;
            check_layout(&dir, deps)?;
            let intent_mtime = dir
                .metadata("intent.json")
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.into_std().duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let intent = unwrap_envelope(load_json(&dir, "intent.json", deps)?, "relay.intent/1", deps)?;
            validate_intent(&intent, &key, deps)?;
            let mut entry = Entry {
                report: interrupted_report(&intent),
                intent,
                published: false,
                interrupted: true,
                poisoned: false,
            };
            if (deps.exists)(&dir, "record.json")? {
                entry.report = Self::read_terminal(&dir, &entry.intent, deps)?["payload"]["result"].clone();
                entry.published = true;
                entry.interrupted = false;
                // 若上次在 hard_link 后、remove_file 前崩溃，此处自动清扫残留的 record.tmp。
                if (deps.exists)(&dir, "record.tmp")? {
                    let _ = dir.remove_file("record.tmp");
                }
            }
            let req_id = entry.intent["request_id"].as_str().ok_or("缺少 request_id")?.to_owned();
            fallback_mtimes.insert(req_id.clone(), intent_mtime);
            map.insert(req_id, entry);
        }

        // 重建跨重启严格保序的 FIFO 淘汰队列：优先按 rolling_order.json，缺失尾项按 intent 修改时间兜底。
        let mut order = VecDeque::new();
        let mut seen = BTreeSet::new();
        if is_rolling {
            for id in load_rolling_order(&root) {
                if map.contains_key(&id) && seen.insert(id.clone()) {
                    order.push_back(id);
                }
            }
        }
        let mut remaining: Vec<(u128, String)> = map
            .keys()
            .filter(|id| !seen.contains(*id))
            .map(|id| (*fallback_mtimes.get(id).unwrap_or(&0), id.clone()))
            .collect();
        remaining.sort();
        for (_, id) in remaining {
            order.push_back(id);
        }
        if is_rolling {
            save_rolling_order(&root, &order);
        }

        Ok(Self {
            root,
            _lock: lock,
            runs,
            rolling_limit,
            entries: Mutex::new(StoreEntries { map, order }),
        })
    }

    fn read_terminal(dir: &Dir, intent: &Value, deps: &RecordDeps<'_>) -> Result<Value, String> {
        let record = load_json(dir, "record.json", deps)?;
        let body = unwrap_envelope(record.clone(), "relay.record/1", deps)?;
        (deps.check_exact)(&body, &["card", "result"], &[])?;
        if body["card"] != intent["card"] {
            return Err("record 中的卡带快照与 intent 不一致".into());
        }
        validate_report(intent, &body["result"], true, deps)?;
        let artifacts = body["result"]["artifacts"].as_array().ok_or("缺少 artifacts")?;
        (deps.verify_artifacts)(dir, artifacts)?;
        Ok(record)
    }

    pub fn reports(&self) -> BTreeMap<String, Value> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .iter()
            .map(|(id, e)| (id.clone(), e.report.clone()))
            .collect()
    }

    pub fn ordered_ids(&self) -> Vec<String> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .order
            .iter()
            .cloned()
            .collect()
    }

    pub fn run_dir(&self, id: &str, deps: &RecordDeps<'_>) -> Result<Arc<Dir>, String> {
        if !(deps.valid_id)(id) {
            return Err("非法 request_id".into());
        }
        let key = (deps.sha256_hex)(id.as_bytes());
        (deps.ordinary)(&self.runs, &key, true)?;
        self.runs.open_dir(key).map(Arc::new).map_err(|e| e.to_string())
    }

    pub fn reserve(&self, card: &Value, report: &Value, deps: &RecordDeps<'_>) -> Result<(), String> {
        static RESERVE_SEQ: AtomicU64 = AtomicU64::new(1);
        static EVICT_SEQ: AtomicU64 = AtomicU64::new(1);

        let id = report["request_id"].as_str().ok_or("缺少 request_id")?;
        let plan: Vec<Value> = report["steps"]
            .as_array()
            .ok_or("缺少 steps")?
            .iter()
            .map(|s| s["id"].clone())
            .collect();
        let intent = json!({
            "request_id": id,
            "card_digest": report["card_digest"],
            "input_digest": report["input_digest"],
            "card": card,
            "plan": plan
        });
        let key = (deps.sha256_hex)(id.as_bytes());
        validate_intent(&intent, &key, deps)?;
        validate_report(&intent, report, false, deps)?;
        let bytes = encode_record(&make_envelope("relay.intent/1", intent.clone(), deps)?, deps)?;

        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if entries.map.contains_key(id) {
            return Err("槽位已满或 request_id 已被占用".into());
        }

        // 若启用滚动淘汰模式：
        // 1) 先顺手清理此前未能删掉的 .evict-* 残余目录（外部锁释放后自动回收）；
        // 2) 淘汰旧槽位时绝不直接 remove_dir_all 原目录，而是先原子 rename 成 .evict-*；
        //    若 rename 因外部文件锁失败，则保留原槽位完整不动，跳过尝试下一个最早已终结槽位，
        //    绝不制造“半删坏目录”导致下次 open() 失败。
        if let Some(limit) = self.rolling_limit {
            sweep_transient_dirs(&self.runs, deps, true);
            let mut evicted_any = false;
            let mut skip_locked = BTreeSet::new();
            while entries.map.len() >= limit {
                // 仅允许淘汰已终结槽位：已发布（published）或重开读回的崩溃中断槽位（interrupted）；
                // 本进程内刚预留、仍在途的槽位（!published && !interrupted）绝不淘汰。
                let candidate_pos = entries.order.iter().position(|old_id| {
                    !skip_locked.contains(old_id)
                        && entries
                            .map
                            .get(old_id)
                            .is_some_and(|e| e.published || e.interrupted)
                });
                let Some(pos) = candidate_pos else {
                    break;
                };
                let old_id = entries.order[pos].clone();
                let old_key = (deps.sha256_hex)(old_id.as_bytes());
                let evict_name = format!(
                    ".evict-{}-{}",
                    std::process::id(),
                    EVICT_SEQ.fetch_add(1, Ordering::Relaxed)
                );
                match self.runs.rename(&old_key, &self.runs, &evict_name) {
                    Ok(()) => {
                        entries.order.remove(pos);
                        entries.map.remove(&old_id);
                        evicted_any = true;
                        let _ = self.runs.remove_dir_all(&evict_name);
                    }
                    Err(_) => {
                        // Windows 上被外部句柄锁定导致 rename 失败：原目录一字节未动，标记跳过并尝试下一旧槽。
                        skip_locked.insert(old_id);
                    }
                }
            }
            if evicted_any {
                save_rolling_order(&self.root, &entries.order);
            }
        }

        let slot_cap = self.rolling_limit.unwrap_or(MAX_SLOTS);
        let committed_dirs = (deps.dir_names)(&self.runs)?
            .into_iter()
            .filter(|n| !is_transient_run_dir(n))
            .count();
        if entries.map.len() >= slot_cap || committed_dirs >= slot_cap {
            return Err("槽位已满或旧槽位被外部占用无法淘汰".into());
        }
        if (deps.exists)(&self.runs, &key)? {
            return Err("目标运行槽目录已存在".into());
        }

        // 原子预留：先在 .reserve-* 暂存目录写完并同步 intent.json，再一步 rename 为正式槽位。
        let seq = RESERVE_SEQ.fetch_add(1, Ordering::Relaxed);
        let stage_name = format!(".reserve-{}-{seq}", std::process::id());
        let _ = self.runs.remove_dir_all(&stage_name);
        self.runs
            .create_dir(&stage_name)
            .map_err(|e| format!("创建预留暂存目录失败：{e}"))?;
        let stage_rename = (|| -> Result<(), String> {
            let stage_dir = self
                .runs
                .open_dir(&stage_name)
                .map_err(|e| format!("打开预留暂存目录失败：{e}"))?;
            (deps.write_new_synced)(&stage_dir, "intent.json", &bytes)?;
            (deps.sync_dir)(&stage_dir)?;
            drop(stage_dir);
            self.runs
                .rename(&stage_name, &self.runs, &key)
                .map_err(|e| format!("原子发布运行槽目录失败：{e}"))?;
            Ok(())
        })();
        if let Err(err) = stage_rename {
            let _ = self.runs.remove_dir_all(&stage_name);
            return Err(err);
        }

        // 一旦 rename 已经把正式目录落盘，必须同步登记到内存，避免 sync_dir 失败导致磁盘与内存分裂。
        entries.order.push_back(id.into());
        entries.map.insert(
            id.into(),
            Entry {
                intent,
                report: report.clone(),
                published: false,
                interrupted: false,
                poisoned: false,
            },
        );
        if self.rolling_limit.is_some() {
            save_rolling_order(&self.root, &entries.order);
        }
        if let Err(err) = (deps.sync_dir)(&self.runs) {
            eprintln!("records.reserve_sync_dir_warning({id}): {err}");
        }
        Ok(())
    }

    fn verify_current(&self, id: &str, entry: &Entry, deps: &RecordDeps<'_>) -> Result<Option<Value>, String> {
        if entry.poisoned {
            return Err("该运行槽因回滚失败已标记为 poisoned".into());
        }
        let dir = self.run_dir(id, deps)?;
        check_layout(&dir, deps)?;
        let intent = unwrap_envelope(load_json(&dir, "intent.json", deps)?, "relay.intent/1", deps)?;
        if intent != entry.intent {
            return Err("磁盘 intent 与内存记录不一致".into());
        }
        if (deps.exists)(&dir, "record.json")? {
            return Self::read_terminal(&dir, &intent, deps).map(Some);
        }
        if entry.published {
            return Err("已发布记录在磁盘上丢失".into());
        }
        if let Some(files) = entry.report.get("artifacts") {
            let list = files.as_array().ok_or("artifacts 不是数组")?;
            (deps.verify_artifacts)(&dir, list)?;
        }
        Ok(None)
    }

    pub fn replay(&self, id: &str, deps: &RecordDeps<'_>) -> Result<Value, String> {
        let entry = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .get(id)
            .cloned()
            .ok_or("未找到该运行记录")?;
        Ok(self
            .verify_current(id, &entry, deps)?
            .map(|r| r["payload"]["result"].clone())
            .unwrap_or(entry.report))
    }

    pub fn read(&self, id: &str, live: Option<Value>, deps: &RecordDeps<'_>) -> Value {
        let entry = self
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .get(id)
            .cloned();
        let outcome: Result<Option<Value>, String> = (|| {
            let Some(entry) = entry else {
                let key = (deps.sha256_hex)(id.as_bytes());
                return if (deps.exists)(&self.runs, &key)? {
                    Err("磁盘存在未登记的运行目录".into())
                } else {
                    Ok(None)
                };
            };
            if let Some(record) = self.verify_current(id, &entry, deps)? {
                return Ok(Some(json!({
                    "record_path": record["payload"]["result"]["record_path"],
                    "record": record,
                    "integrity": "verified"
                })));
            }
            let (report, integrity) = match live.filter(|r| !entry.interrupted && r["status"] == "running") {
                Some(report) => {
                    validate_report(&entry.intent, &report, false, deps)?;
                    (report, "running")
                }
                None => (interrupted_report(&entry.intent), "interrupted"),
            };
            let env = make_envelope("relay.record/1", json!({"card": entry.intent["card"], "result": report}), deps)?;
            Ok(Some(json!({"record": env, "integrity": integrity})))
        })();
        match outcome {
            Ok(Some(v)) => v,
            Ok(None) => json!({"valid": false, "error": {"code": "record.not_found", "path": "$", "message": "Record was not found."}}),
            Err(_) => json!({"valid": false, "error": {"code": "record.integrity", "path": "$", "message": "Record integrity verification failed."}}),
        }
    }

    pub fn rollback(&self, id: &str, dir: &Dir) -> Result<(), String> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .get_mut(id)
            .ok_or("缺少槽位")?
            .poisoned = true;
        dir.remove_file("record.json").map_err(|e| format!("回滚删除 record.json 失败：{e}"))?;
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map
            .get_mut(id)
            .ok_or("缺少槽位")?
            .poisoned = false;
        Ok(())
    }

    /// 原子发布终态记录：先抢占 CommitFence 栅栏，再写 record.tmp 并 hard_link，彻底消除 F1 竞争窗口。
    pub fn publish(
        &self,
        card: &Value,
        report: &mut Value,
        cancel: &CommitFence,
        deps: &RecordDeps<'_>,
    ) -> Result<(), PublishFailure> {
        let id = report["request_id"]
            .as_str()
            .ok_or_else(|| PublishFailure::Storage("缺少 request_id".into()))?
            .to_owned();
        let outcome: Result<(), PublishFailure> = (|| {
            let entry = self
                .entries
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .map
                .get(&id)
                .cloned()
                .ok_or_else(|| PublishFailure::Storage("未找到已预留的 intent".into()))?;
            if entry.published
                || entry.interrupted
                || card != &entry.intent["card"]
                || self.verify_current(&id, &entry, deps).map_err(PublishFailure::Storage)?.is_some()
            {
                return Err(PublishFailure::Storage("记录已发布或现状校验不通过".into()));
            }
            let dir = self.run_dir(&id, deps).map_err(PublishFailure::Storage)?;
            if report.get("artifacts").is_none() {
                report["artifacts"] = json!([]);
            }
            let key = (deps.sha256_hex)(id.as_bytes());
            report["record_path"] = format!("runs/{key}/record.json").into();

            let mut record = make_envelope("relay.record/1", json!({"card": card, "result": report}), deps)
                .map_err(PublishFailure::Storage)?;
            let bytes = match encode_record(&record, deps) {
                Ok(b) => b,
                Err(_) => {
                    mark_storage_failure(report);
                    report["record_path"] = format!("runs/{key}/record.json").into();
                    record = make_envelope("relay.record/1", json!({"card": card, "result": report}), deps)
                        .map_err(PublishFailure::Storage)?;
                    encode_record(&record, deps).map_err(PublishFailure::Storage)?
                }
            };
            validate_report(&entry.intent, report, true, deps).map_err(PublishFailure::Storage)?;
            let artifacts = report["artifacts"].as_array().ok_or_else(|| PublishFailure::Storage("缺少 artifacts".into()))?;
            (deps.verify_artifacts)(&dir, artifacts).map_err(PublishFailure::Storage)?;

            // 关键修复（F1）：在落盘任何暂存文件前先通过 CAS 抢占提交权！
            // 若取消已先胜出，直接干净返回 CancelledBeforeCommit，不留 record.tmp，不误标为 run.storage。
            if cancel.begin().is_err() {
                if let Some(obj) = report.as_object_mut() {
                    obj.remove("record_path");
                }
                return Err(PublishFailure::CancelledBeforeCommit);
            }

            if let Err(e) = (deps.write_new_synced)(&dir, "record.tmp", &bytes) {
                let _ = dir.remove_file("record.tmp");
                return Err(PublishFailure::Storage(e));
            }
            if let Err(e) = (deps.sync_dir)(&dir) {
                let _ = dir.remove_file("record.tmp");
                return Err(PublishFailure::Storage(e));
            }
            if let Err(e) = dir.hard_link("record.tmp", &dir, "record.json") {
                let _ = dir.remove_file("record.tmp");
                return Err(PublishFailure::Storage(format!("无覆盖发布 record.json 失败：{e}")));
            }
            if let Err(e) = (deps.sync_dir)(&dir) {
                let _ = self.rollback(&id, &dir);
                let _ = dir.remove_file("record.tmp");
                return Err(PublishFailure::Storage(e));
            }
            let _ = dir.remove_file("record.tmp");
            let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            let entry = entries
                .map
                .get_mut(&id)
                .ok_or_else(|| PublishFailure::Storage("槽位消失".into()))?;
            entry.published = true;
            entry.report = report.clone();
            drop(entries);
            cancel.mark_committed();
            Ok(())
        })();

        if let Err(PublishFailure::Storage(_)) = &outcome {
            cancel.mark_failed();
            mark_storage_failure(report);
            if let Some(entry) = self
                .entries
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .map
                .get_mut(&id)
            {
                if entry.poisoned {
                    report["status"] = "unknown".into();
                    report["cleanup_unconfirmed"] = true.into();
                }
                entry.report = report.clone();
            }
        }
        outcome
    }
}
