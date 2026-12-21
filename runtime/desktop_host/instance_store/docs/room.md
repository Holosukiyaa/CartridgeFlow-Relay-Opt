# 实例与独立记忆（R4b）

这间房给每一个长期运行实例发一间独立的“个人档案柜”（`<runs_root>-instances/<实例ID>/`），里面放着三样东西：

```
<runs_root>-instances/
  ├── _steward_engine.json   ← 运行台管家全局引擎配置（默认轻量直连 API / 可选沙箱 Agent / 确认策略）
  ├── _fleet_steward.json    ← 总控调度 AI 独立对话流与全局待确认提案（绝不存储单实例记忆本）
  ├── _fleet_budget.json     ← 全局机队单日 Token / 费用预算与黄线告警/超限软停阈值配置
  ├── _fleet_usage.jsonl     ← 机队总控侧资源消耗追加账本
  ├── _steward_sandbox/      ← 专供可选外部 Agent CLI 使用的物理空沙箱目录
  └── <实例ID>/
        ├── instance.json      ← 生命周期状态、触发计划（Manual / Interval / DailyAt）、限时/定量/预算阈值看门狗（WatchdogConfig）、当前生效参数 & 下一轮热更新草稿
        ├── memory.json        ← 仅属于这个实例的跨轮次记忆（含每轮校验态 `integrity`、`record_path`、资源消耗 `usage` 与生效版本槽 `release_rev`）
        ├── usage.jsonl        ← 本实例每轮 Token / 图像 / 音频 / 费用消耗追加明细账本（支持今日/24h/7日多维度聚合）
        ├── steward_state.json ← 仅属于这个实例的管家对话流、待确认操作卡片与置顶值班诊断简报
        └── events.jsonl       ← 专属运行日志（谁改了参数、哪轮生效、为何触发、预算告警与版本热切换记录）
```

提供受互斥锁 `io_lock` 全覆盖保护的读写、热更新草稿与提交、记忆追加与日志追加接口，以及原子 `update(id, |inst| ...)`（读最新 → 局部合并 → 刷盘并原子替换），彻底消除并发竞态与旧快照覆盖：
- **严格实例 ID 安全闸门**：因目录名直接拼接实例 ID，入口层除基础字符校验外，额外严禁 `.`、`..`、尾随 `.`/空格及 Windows 保留设备名（如 `CON`/`NUL`/`AUX`）。
- **真正原子替换落盘**：临时文件采用 `PID + 原子序号` 避免并发冲突，Windows 下通过 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` 原子替换，消除“先删后改名”导致的 `NotFound` 窗口与掉电半写风险。
