//! C3c 设计台透视与代理控制 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 职责：
//! 1. 解析卡带三档自由度契约（slots.json: locked / slot / vibe）与源码函数透视（Recipe X-Ray）；
//! 2. 强校验并安全写入有界插槽（如 templates/*.json、feeds.json）；
//! 3. 维护设计台 GUI 与外部 Agent MCP 共享的实时桥接状态（author-agent-bridge.json，零锁冲突）；
//! 4. 构造低学习成本的 6 个设计台 MCP 工具契约与 AI 微调指引包。

#[path = "bridge_presets.rs"]
mod bridge_presets;
#[path = "mcp_ux.rs"]
mod mcp_ux;
#[path = "xray_slots.rs"]
mod xray_slots;

pub use bridge_presets::*;
pub use mcp_ux::*;
pub use xray_slots::*;
