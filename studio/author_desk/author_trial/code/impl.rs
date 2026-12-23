//! C3d 节点试跑实验室 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 职责：
//! 1. 管理与 R3a 物理隔离的 `<runs_root>-trials/` 草稿试跑仓（trial-NNNN / pinned.json / annotations.json / changelog.jsonl）；
//! 2. 使用与 R1/R2 完全一致的子进程参数与干净环境变量真实拉起外部 MCP 工具，额外捕获完整 stderr 与退出码且不脱敏；
//! 3. 支持单步试跑、上游锁定/最近结果继承、downstream 向下级联、sweep 批量参数扫频、预览图提取与 Base64 编码；
//! 4. 支持人类框选批注读写与一键转正锁定（写 pinned.json + CHANGELOG.md）。

#[path = "live_mcp.rs"]
mod live_mcp;
#[path = "planning.rs"]
mod planning;
#[path = "runner.rs"]
mod runner;
#[path = "store.rs"]
mod store;

pub use planning::*;
pub use runner::*;
pub use store::*;
