//! B6 无头运行服务与通知 · 核心实现（纯内部实现，严禁引用其他房间）。
//! 提供零新增外部依赖的本机 HTTP/1.1 协议解析、Range 视频流、SSE 编码、成片库安全枚举、
//! SQLite 新闻库 Python 桥接、QQ 邮箱 SMTPS（curl -K -）通知以及纯命令行 ctl 客户端。

#[path = "config_smtp.rs"]
mod config_smtp;
#[path = "http_wire.rs"]
mod http_wire;
#[path = "media_vaults.rs"]
mod media_vaults;
#[path = "news_bridge.rs"]
mod news_bridge;

pub use config_smtp::*;
pub use http_wire::*;
pub use media_vaults::*;
pub use news_bridge::*;
