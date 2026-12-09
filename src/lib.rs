//! CartridgeFlow-Relay 房间式可观测工程 Rust 根模块表。
//! 每个 pub mod 直接指向对应房间的「ports/entry.rs」，房间目录即代码本体。

// === 接口与底座（B 族） ===
#[path = "../platform/strict_json/ports/entry.rs"]
pub mod strict_json;
#[path = "../platform/safe_fs/ports/entry.rs"]
pub mod safe_fs;
#[path = "../platform/telemetry/ports/entry.rs"]
pub mod telemetry;

// === 卡带与创作台（C 族） ===
#[path = "../studio/card_rules/ports/entry.rs"]
pub mod card_rules;
#[path = "../studio/package_hub/pkg_inspect/ports/entry.rs"]
pub mod pkg_inspect;
#[path = "../studio/package_hub/pkg_prepare/ports/entry.rs"]
pub mod pkg_prepare;
#[path = "../studio/package_hub/ports/entry.rs"]
pub mod package_hub;
#[path = "../studio/ports/entry.rs"]
pub mod studio;
#[path = "../studio/author_desk/author_studio/ports/entry.rs"]
pub mod author_studio;
#[path = "../studio/author_desk/author_agent/ports/entry.rs"]
pub mod author_agent;
#[path = "../studio/author_desk/author_trial/ports/entry.rs"]
pub mod author_trial;
#[path = "../studio/author_desk/agent_host/ports/entry.rs"]
pub mod agent_host;
#[path = "../studio/author_desk/ports/entry.rs"]
pub mod author_desk;

// === 运行台（R 族） ===
#[path = "../runtime/bindings/ports/entry.rs"]
pub mod bindings_room;
#[path = "../runtime/vault_hub/artifacts/ports/entry.rs"]
pub mod artifacts_vault;
#[path = "../runtime/vault_hub/records/ports/entry.rs"]
pub mod records_vault;
#[path = "../runtime/vault_hub/ports/entry.rs"]
pub mod vault_hub;
#[path = "../runtime/run_engine/admission/ports/entry.rs"]
pub mod run_admission;
#[path = "../runtime/run_engine/preflight/ports/entry.rs"]
pub mod run_preflight;
#[path = "../runtime/run_engine/executor/ports/entry.rs"]
pub mod run_executor;
#[path = "../runtime/run_engine/cleanup/ports/entry.rs"]
pub mod run_cleanup;
#[path = "../runtime/run_engine/ai_node/ports/entry.rs"]
pub mod ai_node;
#[path = "../runtime/run_engine/ports/entry.rs"]
pub mod run_engine;
#[path = "../runtime/ports/entry.rs"]
pub mod runtime_desk;
#[path = "../runtime/desktop_host/policy/ports/entry.rs"]
pub mod instance_policy;
#[path = "../runtime/desktop_host/instance_store/ports/entry.rs"]
pub mod instance_store;
#[path = "../runtime/desktop_host/scheduler/ports/entry.rs"]
pub mod instance_scheduler;
#[path = "../runtime/desktop_host/steward/ports/entry.rs"]
pub mod instance_steward;
#[path = "../runtime/desktop_host/single_run_session/ports/entry.rs"]
pub mod single_run_session;
#[path = "../runtime/desktop_host/ports/entry.rs"]
pub mod desktop_host;
#[path = "../runtime/client_desk/ports/entry.rs"]
pub mod client_desk;

// === 对外接口（B1 / B2 / B6 / B0） ===
#[path = "../platform/mcp_server/ports/entry.rs"]
pub mod mcp_server;
#[path = "../platform/headless_daemon/ports/entry.rs"]
pub mod headless_daemon;
#[path = "../platform/cli_entry/ports/entry.rs"]
pub mod cli_entry;
#[path = "../platform/ports/entry.rs"]
pub mod platform_hub;

// === 对外保持与原 cartridgeflow-relay 兼容的顶层导出 ===
pub use agent_host::{AgentDriverManifest, AgentHost, AgentUiEvent};
pub use author_desk::AuthorDesk;
pub use bindings_room::Bindings;
pub use card_rules::{CardStore, ValidatedCard, validate_bytes, validate_file};
pub use client_desk::ClientDesk;
pub use desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole};
pub use instance_steward::{
    FleetPublicView, OnDutyBriefing, PendingStewardProposal, PublicInputSpec, StewardAction,
    StewardDiagnosis, StewardEngineConfig, StewardPublicView, StewardReply,
};
pub use mcp_server::{ServeError, serve};
pub use package_hub::{package_inspect, package_prepare};
pub use records_vault::RecordStore;
pub use run_engine::RunManager;
pub use telemetry::{RunEvent, TraceCollector};
