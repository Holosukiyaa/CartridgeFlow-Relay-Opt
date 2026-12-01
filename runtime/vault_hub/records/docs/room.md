# 运行记录库（R3a）

这间房负责把每一笔运行单的卡带副本、步骤结果、产物清单和最终输出封存进 `runs/<sha256(request_id)>/record.json`：

- **双模式支持**：`RecordStore::open` 严格遵循 `schema/record.md` 的 32 个永久槽位（通过入口导出 `MAX_SLOTS`，不淘汰、防篡改 `fail-closed`），服务单次运行与 MCP `relay_run`；`RecordStore::open_rolling` 面向长期实例独立存证目录（`<runs_root>-instance-records`），每轮真实落盘 `intent.json / record.json` 与产物，并把跨重启 FIFO 顺序原子持久化到 `rolling_order.json`（通过 `ordered_ids()` 暴露），重启后仍严格按时间顺序淘汰最早槽位。
- **原子预留、锁安全淘汰与崩溃清扫**：`reserve()` 先在 `.reserve-*` 暂存目录写完刷盘再原子 `rename` 成正式槽位，一旦 `rename` 成功必同步登记内存（`sync_dir` 失败仅告警不分裂状态）；滚动淘汰严格区分“重开读回的崩溃中断槽位（`interrupted`）与已发布槽位（`published`）可按 FIFO 淘汰”和“本进程内在途槽位绝不淘汰”，且采用“先原子 `rename` 到 `.evict-*` 再尽力删除”策略，若旧槽位被外部句柄占用无法 `rename` 则完整保留不留半删目录并自动跳过尝试下一个最早槽位，锁释放后下次自动清扫恢复；`open()` 自动清扫 `.reserve-*` / `.evict-*` 孤儿目录及已发布槽位旁残留的 `record.tmp`。
- **F1 并发栅栏与防锁中毒**：发布前必须抢占 `CommitFence`，所有互斥锁均免于锁中毒 panic。
