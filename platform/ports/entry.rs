//! B0 接口与底座 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

pub use crate::{cli_entry, headless_daemon, mcp_server, safe_fs, strict_json, telemetry};
pub use actual::platform_summary;
