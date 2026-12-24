# 实例与独立记忆（R4b）

为每个长期实例分配独立目录（`<runs_root>-instances/<ID>/`），全局与单实例物理隔离：

```text
<runs_root>-instances/
  ├── _steward_engine.json / _fleet_steward.json / _steward_sandbox/
  ├── _fleet_budget.json   / _fleet_usage.jsonl
  └── <ID>/ { instance.json, memory.json, usage.jsonl, steward_state.json, events.jsonl }
```

- **并发与原子落盘**：`io_lock` 全覆盖读写追加与 `update(id, fn)` 局部合并；临时文件带 `PID + 序号`，Windows 走 `MoveFileExW` 原子替换。
- **ID 闸门**：严禁 `.`、`..`、尾点/空格及 Windows 保留设备名。
- **24h 耐久**：`WatchdogConfig.paused_by_budget` 支持次日自动复工；`events.jsonl`（>2MiB 留 2000 行）与 `usage.jsonl`（>2MiB 留 90 天/5000 行）自动原子轮转。
