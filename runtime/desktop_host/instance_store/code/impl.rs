//! R4b 实例与独立记忆 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责每个长期运行实例的独立目录持久化、独立跨轮次记忆本（同卡带多实例绝不串记忆）、
//! 公开参数“下一轮生效”热更新草稿与提交、以及实例专属运行日志（events.jsonl）。

use serde::{Deserialize, Serialize};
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
    time::{SystemTime, UNIX_EPOCH},
};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstanceStatus {
    Active,
    Paused,
    NeedsAttention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Manual,
    Interval,
    DailyAt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerSpec {
    pub kind: TriggerKind,
    pub interval_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_mins: Option<i32>,
    pub last_run_at_epoch: Option<u64>,
    pub next_due_epoch: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyOverrideSnap {
    pub max_auto_retries: Option<u32>,
    pub missed_ask_threshold: Option<u32>,
    pub memory_max_entries: Option<usize>,
}

impl Default for PolicyOverrideSnap {
    fn default() -> Self {
        Self {
            max_auto_retries: None,
            missed_ask_threshold: None,
            memory_max_entries: None,
        }
    }
}

/// 实例看门狗、寿命配额与跨房供料联动配置（0 Token 确定性哨兵先检测，命中异常再唤醒 AI 深度分析）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchdogConfig {
    #[serde(default = "default_watchdog_enabled")]
    pub enabled: bool,
    /// 连续多少轮“执行成功但产出为空或关键计数为 0”时触发软异常告警（0 表示关闭该项）
    #[serde(default = "default_empty_output_streak")]
    pub empty_output_streak_threshold: u32,
    /// 本轮耗时超过历史均值多少倍且 ≥ 15 秒时触发慢轮次预警（0.0 表示关闭该项）
    #[serde(default = "default_duration_spike_multiplier")]
    pub duration_spike_multiplier: f64,
    /// 每跑满多少轮自动触发一次管家周期复盘优化 Loop（0 表示关闭自动复盘）
    #[serde(default = "default_reflect_every_n")]
    pub reflect_every_n_rounds: u32,
    /// 限时自动停机截止时间戳（Unix 秒；到点自动切 Paused 并可选联动唤醒下游实例）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pause_at_epoch: Option<u64>,
    /// 限轮定量自动停机剩余轮数（每跑完 1 轮减 1；归零自动切 Paused 并可选联动唤醒下游实例）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rounds_remaining: Option<u64>,
    /// 跨实例流水线联动目标：当本实例限时/限轮任务完成停机（或库存达标）时，自动唤醒下游实例 ID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_complete_wake_instance_id: Option<String>,
    /// 库存达标自动联动阈值：共享数据仓中 24h 内未播鲜活新料 ≥ 该条数时自动唤醒下游实例（None 或 0 表示关闭）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_wake_on_fresh_count: Option<u64>,
}

fn default_watchdog_enabled() -> bool {
    true
}

fn default_empty_output_streak() -> u32 {
    2
}

fn default_duration_spike_multiplier() -> f64 {
    3.0
}

fn default_reflect_every_n() -> u32 {
    5
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            enabled: default_watchdog_enabled(),
            empty_output_streak_threshold: default_empty_output_streak(),
            duration_spike_multiplier: default_duration_spike_multiplier(),
            reflect_every_n_rounds: default_reflect_every_n(),
            auto_pause_at_epoch: None,
            max_rounds_remaining: None,
            on_complete_wake_instance_id: None,
            auto_wake_on_fresh_count: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceRecord {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub card_id: String,
    pub card_digest: String,
    pub status: InstanceStatus,
    pub trigger: TriggerSpec,
    pub active_inputs: Map<String, Value>,
    pub pending_inputs: Option<Map<String, Value>>,
    pub policy_overrides: PolicyOverrideSnap,
    #[serde(default)]
    pub watchdog: WatchdogConfig,
    pub missed_pending_count: u32,
    pub total_rounds: u64,
    pub last_round_id: Option<String>,
    pub last_round_status: Option<String>,
    pub notice: Option<String>,
    pub created_at_epoch: u64,
    pub updated_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRoundEntry {
    pub round_id: String,
    pub timestamp_epoch: u64,
    pub trigger_reason: String,
    pub status: String,
    pub inputs_used: Map<String, Value>,
    pub outputs_summary: Value,
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstanceMemory {
    pub schema: String,
    pub instance_id: String,
    #[serde(default)]
    pub rounds: Vec<MemoryRoundEntry>,
    #[serde(default)]
    pub facts: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceLogEntry {
    pub timestamp_epoch: u64,
    pub kind: String,
    pub message: String,
}

/// 单实例专属管家状态（物理存放在 `<runs_root>-instances/<id>/steward_state.json`，同卡带多实例绝不串话）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstanceStewardDiskState {
    pub schema: String,
    pub instance_id: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(default)]
    pub pending_proposals: Vec<Value>,
    #[serde(default)]
    pub latest_briefing: Option<Value>,
}

/// 运行台总控调度 AI 独立状态（物理存放在 `_fleet_steward.json`，绝不存储任何单实例私有记忆本）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetStewardDiskState {
    pub schema: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(default)]
    pub pending_proposals: Vec<Value>,
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub struct InstanceStoreCore {
    root: PathBuf,
    io_lock: Mutex<()>,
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

    fn instance_dir(&self, id: &str, valid_id: &dyn Fn(&str) -> bool) -> Result<PathBuf, String> {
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

    fn atomic_write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
        let parent = path.parent().ok_or("缺少父目录")?;
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!("序列化失败：{e}"))?;
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(
            ".{}.tmp-{}-{seq}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
            std::process::id()
        ));
        {
            let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败：{e}"))?;
            f.write_all(&bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
            f.sync_all().map_err(|e| format!("刷盘临时文件失败：{e}"))?;
        }
        if let Err(err) = Self::atomic_replace_file(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }

    fn load_unlocked(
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
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("events.jsonl"))
            .map_err(|e| format!("写入实例日志失败：{e}"))?;
        writeln!(f, "{line}").map_err(|e| format!("追加实例日志失败：{e}"))?;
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
