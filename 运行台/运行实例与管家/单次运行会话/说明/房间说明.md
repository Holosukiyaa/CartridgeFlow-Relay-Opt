# 单次运行会话（R4e）

- **职责**：专管桌面端「单次运行」的槽位表（`RunSlot`）、准入串行锁、同 `request_id` 幂等重放、取消广播与关窗 7 秒排空。
- **输入 / 输出**：接收 `SessionCardSpec`、请求号与外部回调，经大门协作 `C1` / `R2` / `R3a` / `B4` / `B5`，输出投影后的单次运行状态与 `SessionPushEvent`。
- **拆房依据（O-001）**：将单次运行的异步槽位状态机从 `R4` 长期实例总控中解耦，避免 `HostInner` 同时纠缠两套并发状态机。
- **雷区**：
  1. `start` 必须在 `admission` 异步锁内检查 `closed` 与同号冲突，绝不可先释放锁再插槽位；
  2. `shutdown` 必须先广播全部 `cancel` 与 `manager.notify_eof()`，再在 7 秒上限内等待 `owner` 协程收口；
  3. 保持单向依赖（`R4 -> R4e`），本房禁止反向引用 `desktop_host`。
