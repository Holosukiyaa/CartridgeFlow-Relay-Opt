//! B5 运行事件与轨迹 · 连接入口。

#[path = "../代码/实际.rs"]
mod actual;

pub use actual::{RunEvent, TraceCollector, TraceError, TraceRecord};
