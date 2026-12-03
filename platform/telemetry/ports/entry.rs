//! B5 运行事件与轨迹 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

pub use actual::{RunEvent, TraceCollector, TraceError, TraceRecord, record_failure, write_operator_diag};
