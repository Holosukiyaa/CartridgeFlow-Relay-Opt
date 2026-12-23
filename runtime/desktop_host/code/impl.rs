//! R4 运行实例与管家 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责 relay.desktop/1 配置校验、公开输入物化、结果投影与错误码收口，以及无 1ms 忙轮询的桌面运行实例状态机数据结构。

#[path = "types.rs"]
mod types;
#[path = "config.rs"]
mod config;
#[path = "releases.rs"]
mod releases;

pub use config::*;
pub use releases::*;
pub use types::*;
