//! C3e 代理驱动与会话宿主 · 核心实现（纯内部实现，严禁引用其他房间）。
//! 职责：
//! 1. 定义开放驱动契约 `relay.agent-driver/1` 与内置预设（cf-builtin / antigravity / claude-code / codex / gemini）及自定义驱动读写；
//! 2. 管理与 R3a 物理隔离的 `<runs_root>-sessions/` 会话账本（按卡带持久化、断线恢复、分支分叉、跨引擎交接单）；
//! 3. 生成一跳 JSON 认知索引、CF 适配特调护栏与零污染会话级配置文件（绝不改写用户全局 CLI 配置）；
//! 4. 零新增 Rust 依赖实现 ACP v1 双向 JSON-RPC 客户端、NDJSON 流式驱动、极简内置兜底驱动与外弹特调 CLI 启动器。

#[path = "types.rs"]
mod types;
#[path = "drivers.rs"]
mod drivers;
#[path = "ledger.rs"]
mod ledger;
#[path = "cf_index.rs"]
mod cf_index;
#[path = "acp_client.rs"]
mod acp_client;
#[path = "acp_ops.rs"]
mod acp_ops;
#[path = "stream_and_builtin.rs"]
mod stream_and_builtin;
#[path = "slash_and_utils.rs"]
mod slash_and_utils;
#[path = "checkpoints.rs"]
mod checkpoints;

pub use acp_client::{AcpLiveMeta, AcpLiveSession};
pub use cf_index::*;
pub use checkpoints::*;
pub use drivers::*;
pub use ledger::*;
pub use slash_and_utils::*;
pub use stream_and_builtin::*;
pub use types::*;
