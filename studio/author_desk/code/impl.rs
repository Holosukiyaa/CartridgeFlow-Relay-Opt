//! C3 作者开发台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义作者桌面窗口标识、导航白名单规则、界面元数据，以及面向设计台本机回环的
//! 轻量松管外挂仓（attached_vaults）与真实试跑音视频（Range 206）预览桥接服务。

#[path = "common.rs"]
mod common;
#[path = "datastore.rs"]
mod datastore;
#[path = "docs_vault.rs"]
mod docs_vault;
#[path = "human_relay.rs"]
mod human_relay;
#[path = "local_server.rs"]
mod local_server;
#[path = "media_vault.rs"]
mod media_vault;

pub use common::*;
pub use datastore::*;
pub use docs_vault::*;
pub use human_relay::*;
pub use local_server::*;
pub use media_vault::*;
