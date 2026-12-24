//! R4b 实例与独立记忆 · 原子落盘持久化、跨轮次独立记忆与管家状态读写核心。

use super::{
    FleetStewardDiskState, InstanceLogEntry, InstanceMemory, InstanceRecord,
    InstanceStewardDiskState, MemoryRoundEntry, now_epoch_secs,
};
use serde::Serialize;
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
const MAX_EVENTS_LOG_BYTES: u64 = 2 * 1024 * 1024;
const KEEP_EVENTS_LOG_LINES: usize = 2_000;

pub struct InstanceStoreCore {
    pub(super) root: PathBuf,
    pub(super) io_lock: Mutex<()>,
}

impl InstanceStoreCore {
    /// 实例档案存放在 runs_root 同级的 `<runs_root>-instances` 目录，绝不混入 R3a 保险库内部结构。
    pub fn open(runs_root: &Path) -> Result<Self, String> {
        let base_name = runs_root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("runs");
        let root = runs_root.with_file_name(format!("{base_name}-instances"));
        fs::create_dir_all(&root).map_err(|e| format!("创建实例根目录失败：{e}"))?;
        Ok(Self {
            root,
            io_lock: Mutex::new(()),
        })
    }

    pub(super) fn instance_dir(&self, id: &str, valid_id: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
        if !valid_id(id) {
            return Err(format!("实例 ID `{id}` 不合法"));
        }
        Ok(self.root.join(id))
    }

    #[cfg(windows)]
    fn atomic_replace_file(from: &Path, to: &Path) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let src: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } == 0 {
            let os_err = std::io::Error::last_os_error();
            return Err(format!("原子替换落盘失败：{os_err}"));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    fn atomic_replace_file(from: &Path, to: &Path) -> Result<(), String> {
        fs::rename(from, to).map_err(|e| format!("原子落盘重命名失败：{e}"))
    }

    pub(super) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let parent = path.parent().ok_or("缺少父目录")?;
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(
            ".{}.tmp-{}-{seq}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
            std::process::id()
        ));
        {
            let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败：{e}"))?;
            f.write_all(bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
            f.sync_all().map_err(|e| format!("刷盘临时文件失败：{e}"))?;
        }
        if let Err(err) = Self::atomic_replace_file(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    pub(super) fn atomic_write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!("序列化失败：{e}"))?;
        Self::atomic_write_bytes(path, &bytes)
    }

    pub(super) fn load_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let raw = fs::read(dir.join("instance.json"))
            .map_err(|e| format!("读取实例 `{id}` 状态失败：{e}"))?;
        let rec: InstanceRecord =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例 `{id}` 状态失败：{e}"))?;
        if rec.schema != "relay.instance/1" || rec.id != id {
            return Err(format!("实例 `{id}` 档案校验不通过"));
        }
        Ok(rec)
    }

    fn read_memory_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("memory.json");
        if !path.is_file() {
            return Ok(InstanceMemory {
                schema: "relay.instance-memory/1".into(),
                instance_id: id.to_owned(),
                rounds: Vec::new(),
                facts: BTreeMap::new(),
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取实例记忆失败：{e}"))?;
        let mem: InstanceMemory =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例记忆失败：{e}"))?;
        if mem.instance_id != id {
            return Err("实例记忆归属 ID 不匹配".into());
        }
        Ok(mem)
    }

    fn rotate_events_log_if_needed(path: &Path) {
        if !fs::metadata(path).is_ok_and(|m| m.len() > MAX_EVENTS_LOG_BYTES) {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        let start = lines.len().saturating_sub(KEEP_EVENTS_LOG_LINES);
        let mut rotated = lines[start..].join("\n");
        if !rotated.is_empty() {
            rotated.push('\n');
        }
        let _ = Self::atomic_write_bytes(path, rotated.as_bytes());
    }

    fn append_log_unlocked(
        &self,
        id: &str,
        kind: &str,
        message: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let dir = self.instance_dir(id, valid_id)?;
        let entry = InstanceLogEntry {
            timestamp_epoch: now_epoch_secs(),
            kind: kind.to_owned(),
            message: message.to_owned(),
        };
        let line = serde_json::to_string(&entry).map_err(|e| e.to_string())?;
        let log_path = dir.join("events.jsonl");
        {
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .map_err(|e| format!("写入实例日志失败：{e}"))?;
            writeln!(f, "{line}").map_err(|e| format!("追加实例日志失败：{e}"))?;
        }
        Self::rotate_events_log_if_needed(&log_path);
        Ok(())
    }

    pub fn create(
        &self,
        record: &InstanceRecord,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(&record.id, valid_id)?;
        if dir.exists() {
            return Err(format!("实例 `{}` 已存在", record.id));
        }
        fs::create_dir_all(&dir).map_err(|e| format!("创建实例目录失败：{e}"))?;
        Self::atomic_write_json(&dir.join("instance.json"), record)?;
        let memory = InstanceMemory {
            schema: "relay.instance-memory/1".into(),
            instance_id: record.id.clone(),
            rounds: Vec::new(),
            facts: BTreeMap::new(),
        };
        Self::atomic_write_json(&dir.join("memory.json"), &memory)?;
        self.append_log_unlocked(&record.id, "created", &format!("创建长期实例「{}」", record.name), valid_id)?;
        Ok(())
    }

    pub fn save(
        &self,
        record: &InstanceRecord,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(&record.id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{}` 目录不存在", record.id));
        }
        Self::atomic_write_json(&dir.join("instance.json"), record)
    }

    /// 在互斥锁内原子执行“读取最新实例状态 -> 局部合并修改 -> 原子写回”，避免并发暂停/热更新被旧快照覆盖。
    pub fn update<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceRecord, String>
    where
        F: FnOnce(&mut InstanceRecord),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let mut rec = self.load_unlocked(id, valid_id)?;
        mutate(&mut rec);
        Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
        Ok(rec)
    }

    pub fn load(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.load_unlocked(id, valid_id)
    }

    pub fn load_all(&self, valid_id: &dyn Fn(&str) -> bool) -> Result<Vec<InstanceRecord>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        let entries = fs::read_dir(&self.root).map_err(|e| format!("读取实例目录失败：{e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.path().is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !valid_id(&name) || !entry.path().join("instance.json").is_file() {
                continue;
            }
            if let Ok(rec) = self.load_unlocked(&name, valid_id) {
                out.push(rec);
            }
        }
        out.sort_by_key(|r| r.created_at_epoch);
        Ok(out)
    }

    /// 登记参数热更新草稿（全流程在互斥锁内完成，不干扰当前运行中的轮次，下一轮开始时自动生效）。
    pub fn stage_hot_update(
        &self,
        id: &str,
        new_inputs: Map<String, Value>,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceRecord, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut rec = self.load_unlocked(id, valid_id)?;
        rec.pending_inputs = Some(new_inputs);
        rec.updated_at_epoch = now_epoch_secs();
        rec.notice = Some("已保存参数热更新，将在下一轮执行时自动生效。".into());
        Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
        self.append_log_unlocked(id, "hot_update_staged", "已登记公开参数热更新（下一轮生效）", valid_id)?;
        Ok(rec)
    }

    /// 在新一轮启动瞬间在互斥锁内原子提交待生效热更新，返回本轮实际使用的 inputs 与是否发生了热更新。
    pub fn commit_inputs_for_round(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(InstanceRecord, Map<String, Value>, bool), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut rec = self.load_unlocked(id, valid_id)?;
        let hot_applied = if let Some(pending) = rec.pending_inputs.take() {
            rec.active_inputs = pending;
            rec.updated_at_epoch = now_epoch_secs();
            Self::atomic_write_json(&dir.join("instance.json"), &rec)?;
            self.append_log_unlocked(id, "hot_update_applied", "待生效的参数热更新已在本轮自动生效", valid_id)?;
            true
        } else {
            false
        };
        let inputs = rec.active_inputs.clone();
        Ok((rec, inputs, hot_applied))
    }

    pub fn read_memory(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_memory_unlocked(id, valid_id)
    }

    pub fn append_memory_round(
        &self,
        id: &str,
        entry: MemoryRoundEntry,
        max_entries: usize,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceMemory, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let mut mem = self.read_memory_unlocked(id, valid_id)?;
        mem.schema = "relay.instance-memory/1".into();
        mem.instance_id = id.to_owned();
        mem.facts.insert("last_round_id".into(), Value::String(entry.round_id.clone()));
        mem.facts.insert("last_status".into(), Value::String(entry.status.clone()));
        mem.facts.insert("last_outputs".into(), entry.outputs_summary.clone());
        mem.rounds.push(entry);
        let cap = max_entries.max(1);
        if mem.rounds.len() > cap {
            let excess = mem.rounds.len() - cap;
            mem.rounds.drain(0..excess);
        }
        Self::atomic_write_json(&dir.join("memory.json"), &mem)?;
        Ok(mem)
    }

    pub fn append_log(
        &self,
        id: &str,
        kind: &str,
        message: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.append_log_unlocked(id, kind, message, valid_id)
    }

    pub fn read_recent_logs(
        &self,
        id: &str,
        limit: usize,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<InstanceLogEntry>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("events.jsonl");
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("读取实例日志失败：{e}"))?;
        let mut logs: Vec<InstanceLogEntry> = text
            .lines()
            .filter_map(|line| serde_json::from_str::<InstanceLogEntry>(line).ok())
            .collect();
        if logs.len() > limit {
            logs = logs.split_off(logs.len() - limit);
        }
        Ok(logs)
    }

    /// 返回专供可选外部 Agent CLI 驱动使用的物理空沙箱目录（与卡带目录及存证库彻底隔绝）。
    pub fn steward_sandbox_dir(&self) -> PathBuf {
        let dir = self.root.join("_steward_sandbox");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn read_steward_state_unlocked(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceStewardDiskState, String> {
        let dir = self.instance_dir(id, valid_id)?;
        let path = dir.join("steward_state.json");
        if !path.is_file() {
            return Ok(InstanceStewardDiskState {
                schema: "relay.instance-steward-state/1".into(),
                instance_id: id.to_owned(),
                messages: Vec::new(),
                pending_proposals: Vec::new(),
                latest_briefing: None,
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取实例管家状态失败：{e}"))?;
        let mut st: InstanceStewardDiskState =
            serde_json::from_slice(&raw).map_err(|e| format!("解析实例管家状态失败：{e}"))?;
        if !st.instance_id.is_empty() && st.instance_id != id {
            return Err("实例管家状态归属 ID 不匹配".into());
        }
        st.schema = "relay.instance-steward-state/1".into();
        st.instance_id = id.to_owned();
        Ok(st)
    }

    pub fn read_steward_state(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
    ) -> Result<InstanceStewardDiskState, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_steward_state_unlocked(id, valid_id)
    }

    pub fn update_steward_state<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceStewardDiskState, String>
    where
        F: FnOnce(&mut InstanceStewardDiskState),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let mut st = self.read_steward_state_unlocked(id, valid_id)?;
        mutate(&mut st);
        st.schema = "relay.instance-steward-state/1".into();
        st.instance_id = id.to_owned();
        if st.messages.len() > 40 {
            let excess = st.messages.len() - 40;
            st.messages.drain(0..excess);
        }
        if st.pending_proposals.len() > 12 {
            let excess = st.pending_proposals.len() - 12;
            st.pending_proposals.drain(0..excess);
        }
        Self::atomic_write_json(&dir.join("steward_state.json"), &st)?;
        Ok(st)
    }

    fn read_fleet_steward_unlocked(&self) -> Result<FleetStewardDiskState, String> {
        let path = self.root.join("_fleet_steward.json");
        if !path.is_file() {
            return Ok(FleetStewardDiskState {
                schema: "relay.fleet-steward-state/1".into(),
                messages: Vec::new(),
                pending_proposals: Vec::new(),
            });
        }
        let raw = fs::read(&path).map_err(|e| format!("读取总控调度 AI 状态失败：{e}"))?;
        let mut st: FleetStewardDiskState =
            serde_json::from_slice(&raw).map_err(|e| format!("解析总控调度 AI 状态失败：{e}"))?;
        st.schema = "relay.fleet-steward-state/1".into();
        Ok(st)
    }

    pub fn read_fleet_steward_state(&self) -> Result<FleetStewardDiskState, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_fleet_steward_unlocked()
    }

    pub fn update_fleet_steward_state<F>(&self, mutate: F) -> Result<FleetStewardDiskState, String>
    where
        F: FnOnce(&mut FleetStewardDiskState),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = self.read_fleet_steward_unlocked()?;
        mutate(&mut st);
        st.schema = "relay.fleet-steward-state/1".into();
        if st.messages.len() > 40 {
            let excess = st.messages.len() - 40;
            st.messages.drain(0..excess);
        }
        if st.pending_proposals.len() > 12 {
            let excess = st.pending_proposals.len() - 12;
            st.pending_proposals.drain(0..excess);
        }
        Self::atomic_write_json(&self.root.join("_fleet_steward.json"), &st)?;
        Ok(st)
    }

    pub fn read_steward_engine_raw(&self) -> Result<Option<Value>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.root.join("_steward_engine.json");
        if !path.is_file() {
            return Ok(None);
        }
        let raw = fs::read(&path).map_err(|e| format!("读取管家引擎配置失败：{e}"))?;
        let val: Value =
            serde_json::from_slice(&raw).map_err(|e| format!("解析管家引擎配置失败：{e}"))?;
        Ok(Some(val))
    }

    pub fn save_steward_engine_raw(&self, val: &Value) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        Self::atomic_write_json(&self.root.join("_steward_engine.json"), val)
    }

    pub fn update_memory_facts<F>(
        &self,
        id: &str,
        valid_id: &dyn Fn(&str) -> bool,
        mutate: F,
    ) -> Result<InstanceMemory, String>
    where
        F: FnOnce(&mut BTreeMap<String, Value>),
    {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 目录不存在"));
        }
        let path = dir.join("memory.json");
        let mut mem = if path.is_file() {
            let raw = fs::read(&path).map_err(|e| format!("读取实例记忆失败：{e}"))?;
            serde_json::from_slice::<InstanceMemory>(&raw)
                .map_err(|e| format!("解析实例记忆失败：{e}"))?
        } else {
            InstanceMemory {
                schema: "relay.instance-memory/1".into(),
                instance_id: id.to_owned(),
                rounds: Vec::new(),
                facts: BTreeMap::new(),
            }
        };
        mutate(&mut mem.facts);
        mem.schema = "relay.instance-memory/1".into();
        mem.instance_id = id.to_owned();
        Self::atomic_write_json(&path, &mem)?;
        Ok(mem)
    }

    pub fn delete(&self, id: &str, valid_id: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.instance_dir(id, valid_id)?;
        if !dir.is_dir() {
            return Err(format!("实例 `{id}` 不存在"));
        }
        fs::remove_dir_all(&dir).map_err(|e| format!("删除实例目录失败：{e}"))
    }
}
