//! B0 接口与底座 · 连接入口。

#[path = "../代码/实际.rs"]
mod actual;

pub use crate::{cli_entry, mcp_server, safe_fs, strict_json, telemetry};
pub use actual::platform_summary;
