# 运行记录库（R3a）

将每笔运行单的卡带副本、步骤结果、产物清单与最终输出封存到 `runs/<sha256(request_id)>/record.json`：

- **双模式槽位**：`RecordStore::open` 严格执行 `schema/record.md` 的 32 永久槽位（`MAX_SLOTS`、不淘汰、防篡改 `fail-closed`），服务单次运行与 MCP；`RecordStore::open_rolling` 服务长期实例滚动库（`<runs_root>-instance-records`），落盘 `intent.json`/`record.json` 并将 FIFO 顺序原子持久化到 `rolling_order.json`（`ordered_ids()`）。
- **原子预留与锁安全淘汰**：`reserve()` 在 `.reserve-*` 刷盘后原子 `rename` 成正式槽位；滚动淘汰仅回收 `published` 与重开遗留的 `interrupted` 槽位（绝不淘汰本进程在途槽位），先原子 `rename` 到 `.evict-*` 再尽力删除，遇句柄占用则完整保留并跳过尝试下一最早槽位；`open()` 自动清扫 `.reserve-*`/`.evict-*` 孤儿目录与残留 `record.tmp`。
- **F1 并发栅栏**：发布前必须抢占 `CommitFence`，全部互斥锁防锁中毒 panic。
