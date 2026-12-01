# 运行记录库（R3a）

这间房负责把每一笔单次运行（及 MCP `relay_run`）的卡带副本、步骤结果和最终输出封存进 `runs/<sha256(request_id)>/record.json`（遵循 `schema/record.md` 的 32 个永久槽位与防篡改审计契约）：

```
.reserve-* 写完 intent.json 并刷盘 ─▶ 原子 rename 为正式槽位 ─▶ 跑完抢 CommitFence ─▶ record.tmp 无覆盖 hard_link 为 record.json
```

- **原子预留与崩溃清扫**：`reserve()` 先在 `.reserve-*` 暂存目录写完同步 `intent.json` 后再一步重命名并登记内存，失败零槽位泄漏、崩溃不留空目录；`open()` 自动清扫未完成的 `.reserve-*` 暂存目录以及已发布 `record.json` 旁残留的 `record.tmp`，而对已提交槽位的任何字节篡改依然严格 `fail-closed`。
- **F1 并发栅栏与无锁中毒**：发布前必须抢占 `CommitFence`，`write_new_synced` 失败即清理半截 `record.tmp`；所有互斥锁均防锁中毒 panic。
