//! R5 客户运行台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义客户桌面窗口标识、严格单页导航白名单（只允许 runtime.html，绝不暴露作者结构图页面），
//! 以及严格只读沙箱化的原料/下挂仓/参数文件预览能力（彻底消除 `brief_morning_20261208.json` 等盲盒文件，严禁越界读取源码或密钥）。

#[path = "vault.rs"]
mod vault;
#[path = "datastore.rs"]
mod datastore;
#[path = "env_health.rs"]
mod env_health;
#[path = "media_server.rs"]
mod media_server;

pub use datastore::*;
pub use env_health::*;
pub use media_server::*;
pub use vault::*;
