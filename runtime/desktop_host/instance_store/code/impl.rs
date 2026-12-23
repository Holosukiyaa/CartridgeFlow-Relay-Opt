//! R4b 实例与独立记忆 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责每个长期运行实例的独立目录持久化、独立跨轮次记忆本（同卡带多实例绝不串记忆）、
//! 公开参数“下一轮生效”热更新草稿与提交、以及实例专属运行日志（events.jsonl）。

#[path = "types.rs"]
mod types;
#[path = "usage.rs"]
mod usage;
#[path = "store.rs"]
mod store;

pub use store::*;
pub use types::*;
pub use usage::*;
