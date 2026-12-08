# 单次运行会话（R4e）

- **职责**：专管桌面端「单次运行」的槽位表（`RunSlot`）、准入串行锁、同 `request_id` 幂等重放、取消广播与关窗 7 秒排空。
- **输入 / 输出**：接收 `SessionCardSpec`、请求号与回调，经大门协作 `C1` / `R2` / `R3a` / `B4` / `B5`，输出投影后的单次运行状态（支持主保险库与长期实例滚动存证库双库复验读回）与 `SessionPushEvent`。
- **雷区**：
  1. `start` 必须在 `admission` 异步锁内检查 `closed` 与同号冲突；
  2. `shutdown` 必须先广播全部 `cancel` 与 `manager.notify_eof()`，再在 7 秒上限内排空 `owner`；
  3. 所有内部互斥锁均防锁中毒 panic，保持单向依赖（`R4 -> R4e`）。
