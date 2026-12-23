//! R4d 实例管家与总控调度 AI · 核心实现（纯内部实现，不直接引用其他房间，零业务关键词写死）。
//! 落实意图 I-021 / I-022 / I-026 ~ I-030 / I-034 / I-036：
//! - 双层隔离架构：
//!   1) 单实例专属管家：仅读当前实例的脱敏公开契约、公开日志与本实例独立对话流（物理隔绝卡带源码/私有提示词/本机密钥/其他实例记忆）
//!   2) 运行台总控调度 AI：仅聚合跨实例脱敏公开状态摘要（绝不读取任何单实例 memory.json 或私密对话），负责全局巡检、新建实例提案与写操作路由
//! - 100% 契约驱动：基于作者声明的 `PublicInputSpec`（key / label / choices / default / max_chars）与策略上下界动态解析和校验
//! - 宿主硬权限闸门 + 操作确认卡片：读操作直出；高风险/结构性操作默认生成待确认卡片并在确认瞬间二次复验；支持可选全部变更先确认
//! - 值班诊断简报（OnDutyBriefing）：失败重试耗尽 / unknown / 漏跑超阈值自动生成结构化中文简报，复用给 UI 置顶提示与 B6 邮件通知

#[path = "types_and_gate.rs"]
mod types_and_gate;
#[path = "contract_parser.rs"]
mod contract_parser;
#[path = "llm_protocol.rs"]
mod llm_protocol;
#[path = "watchdog_briefing.rs"]
mod watchdog_briefing;

pub use contract_parser::*;
pub use llm_protocol::*;
pub use types_and_gate::*;
pub use watchdog_briefing::*;
