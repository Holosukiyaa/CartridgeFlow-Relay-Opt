//! CartridgeFlow-Relay 房间式可观测工程 Rust 根模块表。
//! 每个 pub mod 直接指向对应房间的「连接/入口.rs」，房间目录即代码本体。

// === 接口与底座（B 族） ===
#[path = "../接口与底座/严格JSON与摘要/连接/入口.rs"]
pub mod strict_json;
#[path = "../接口与底座/安全路径与系统原语/连接/入口.rs"]
pub mod safe_fs;
#[path = "../接口与底座/运行事件与轨迹/连接/入口.rs"]
pub mod telemetry;

// === 卡带与创作台（C 族） ===
#[path = "../卡带与创作台/卡带规则校验/连接/入口.rs"]
pub mod card_rules;
#[path = "../卡带与创作台/目录卡带管理/整包检查/连接/入口.rs"]
pub mod pkg_inspect;
#[path = "../卡带与创作台/目录卡带管理/本机准备/连接/入口.rs"]
pub mod pkg_prepare;
#[path = "../卡带与创作台/目录卡带管理/连接/入口.rs"]
pub mod package_hub;
#[path = "../卡带与创作台/连接/入口.rs"]
pub mod studio;
#[path = "../卡带与创作台/作者开发台/卡带编排与导出/连接/入口.rs"]
pub mod author_studio;
#[path = "../卡带与创作台/作者开发台/连接/入口.rs"]
pub mod author_desk;

// === 运行台（R 族） ===
#[path = "../运行台/本机授权与绑定/连接/入口.rs"]
pub mod bindings_room;
#[path = "../运行台/持久保险库/文件产物库/连接/入口.rs"]
pub mod artifacts_vault;
#[path = "../运行台/持久保险库/运行记录库/连接/入口.rs"]
pub mod records_vault;
#[path = "../运行台/持久保险库/连接/入口.rs"]
pub mod vault_hub;
#[path = "../运行台/单轮执行引擎/准入与幂等/连接/入口.rs"]
pub mod run_admission;
#[path = "../运行台/单轮执行引擎/预检与进程监管/连接/入口.rs"]
pub mod run_preflight;
#[path = "../运行台/单轮执行引擎/按步执行器/连接/入口.rs"]
pub mod run_executor;
#[path = "../运行台/单轮执行引擎/取消与有界清理/连接/入口.rs"]
pub mod run_cleanup;
#[path = "../运行台/单轮执行引擎/AI节点适配器/连接/入口.rs"]
pub mod ai_node;
#[path = "../运行台/单轮执行引擎/连接/入口.rs"]
pub mod run_engine;
#[path = "../运行台/连接/入口.rs"]
pub mod runtime_desk;
#[path = "../运行台/运行实例与管家/轻量策略层/连接/入口.rs"]
pub mod instance_policy;
#[path = "../运行台/运行实例与管家/实例与独立记忆/连接/入口.rs"]
pub mod instance_store;
#[path = "../运行台/运行实例与管家/触发与恢复调度/连接/入口.rs"]
pub mod instance_scheduler;
#[path = "../运行台/运行实例与管家/实例管家/连接/入口.rs"]
pub mod instance_steward;
#[path = "../运行台/运行实例与管家/单次运行会话/连接/入口.rs"]
pub mod single_run_session;
#[path = "../运行台/运行实例与管家/连接/入口.rs"]
pub mod desktop_host;
#[path = "../运行台/客户运行台/连接/入口.rs"]
pub mod client_desk;

// === 对外接口（B1 / B2 / B0） ===
#[path = "../接口与底座/MCP服务端/连接/入口.rs"]
pub mod mcp_server;
#[path = "../接口与底座/命令行入口/连接/入口.rs"]
pub mod cli_entry;
#[path = "../接口与底座/连接/入口.rs"]
pub mod platform_hub;

// === 对外保持与原 cartridgeflow-relay 兼容的顶层导出 ===
pub use author_desk::AuthorDesk;
pub use bindings_room::Bindings;
pub use card_rules::{CardStore, ValidatedCard, validate_bytes, validate_file};
pub use client_desk::ClientDesk;
pub use desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole};
pub use instance_steward::{StewardAction, StewardDiagnosis, StewardPublicView, StewardReply};
pub use mcp_server::{ServeError, serve};
pub use package_hub::{package_inspect, package_prepare};
pub use records_vault::RecordStore;
pub use run_engine::RunManager;
pub use telemetry::{RunEvent, TraceCollector};
