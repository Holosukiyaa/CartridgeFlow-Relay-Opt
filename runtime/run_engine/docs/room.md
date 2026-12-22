# 单轮执行引擎（R2）

这是整台机器的“发动机车间”，拆成四道工序依次流转：

```
请求 ─▶ R2a 准入与幂等 ─▶ R2b 预检与进程监管 ─▶ R2c 按步执行器 ─▶ R2d 取消与有界清理 ─▶ R3a 落盘存证
```

- 提供 `new_persistent`（单次运行与 MCP，严格 32 永久槽落盘）与 `new_rolling_persistent`（长期实例专用：绑定滚动落盘 `RecordStore::open_rolling`，启动时按 `RecordStore::ordered_ids()` 恢复跨重启真实 FIFO 顺序，每轮真实落盘存证与导入产物，且支持无限轮次滚动淘汰）。
- 无论失败、超时或取消，一律经 `R2d` 收干净子进程；所有内部互斥锁均免疫锁中毒 panic。
- **热路径 `.unwrap()` 收口（`v1.0.0-beta.2`）**：清理 `ports/entry.rs` 中 `Arc::get_mut` / `eof` / `io` / `stopped` / `request_id` 与锁中毒 `.unwrap()`，全部改为显式错误返回或安全分支。
