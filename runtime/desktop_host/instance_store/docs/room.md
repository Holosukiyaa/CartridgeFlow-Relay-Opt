# 实例与独立记忆（R4b）

为每个长期运行实例分配独立档案目录（`<runs_root>-instances/<实例ID>/`），全局与单实例物理隔离：

```text
<runs_root>-instances/
  ├── _steward_engine.json / _fleet_steward.json  （全局管家配置与总控对话）
  ├── _fleet_budget.json   / _fleet_usage.jsonl   （全局预算与消耗账本）
  ├── _steward_sandbox/                           （外部 Agent 空沙箱）
  └── <实例ID>/
        ├── instance.json / memory.json / usage.jsonl
        └── steward_state.json / events.jsonl
```

- **并发一致**：`io_lock` 全覆盖读写追加，提供 `update(id, fn)` 原子局部合并，杜绝并发竞态与旧快照覆写。
- **ID 闸门**：严禁 `.`、`..`、尾随点/空格及 Windows 保留设备名（`CON`/`NUL`/`AUX` 等）。
- **原子落盘**：临时文件带 `PID + 原子序号`，Windows 经 `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)` 原子替换防掉电半写。
