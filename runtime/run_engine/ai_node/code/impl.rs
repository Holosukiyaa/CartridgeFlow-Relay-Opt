//! R2e AI节点适配器 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 基于 MIT 开源轻量 Rust Agent SDK（rig-core 0.47.1 + rig-agent 0.47.1）封装有界工具循环（max_turns），
//! 支持本地确定性 Wire（零外网/零付费依赖）或注入外部 DynModel<Completion>，
//! 绝不自研 Agent 引擎，并由宿主对 SDK 提出的每个候选工具调用做强权限闸门核验。

#[path = "external_llm.rs"]
mod external_llm;
#[path = "rig_local.rs"]
mod rig_local;
#[path = "sandboxed_driver.rs"]
mod sandboxed_driver;

pub use external_llm::*;
pub use rig_local::*;
pub use sandboxed_driver::*;
