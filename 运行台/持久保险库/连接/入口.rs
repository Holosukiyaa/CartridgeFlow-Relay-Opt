//! R3 持久保险库 · 连接入口。

#[path = "../代码/实际.rs"]
mod actual;

pub use crate::artifacts_vault;
pub use crate::records_vault::{self, CommitFence, PublishFailure, RecordStore};
pub use actual::describe_vault;
