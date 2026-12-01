//! R0 运行台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 作为运行侧总调度室，整理单次运行请求参数与轨迹状态。

use serde_json::{Value, json};

pub fn summarize_desk_open(with_records: bool) -> Value {
    json!({"with_records": with_records})
}
