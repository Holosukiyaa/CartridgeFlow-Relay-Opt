//! R2 单轮执行引擎 · 核心辅助（纯内部实现，不直接引用其他房间）。
//! 提供单轮运行状态归档与根因提取等纯计算逻辑；跨子房间的装配在「ports/entry.rs」中完成。

use serde_json::Value;

pub fn classify_root_room(code: &str) -> &'static str {
    match code {
        "run.card" | "run.card_changed" | "run.inputs" | "run.conflict" | "run.busy"
        | "run.capacity" | "run.reference" | "run.arguments" => "R2a",
        "run.binding" | "run.start" | "run.protocol" | "run.discovery" | "run.schema" => "R2b",
        "run.tool" | "run.result" | "run.transport" | "run.outputs" | "run.limit" => "R2c",
        "run.cleanup" | "run.cancelled" | "run.timeout" => "R2d",
        "run.artifacts" => "R3b",
        "run.storage" | "run.integrity" => "R3a",
        _ => "R2",
    }
}

pub fn summarize_report(report: &Value) -> Value {
    serde_json::json!({
        "request_id": report["request_id"],
        "status": report["status"],
        "error": report.get("error").cloned().unwrap_or(Value::Null),
    })
}
