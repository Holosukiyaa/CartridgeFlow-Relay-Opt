//! B2 MCP 服务端 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责 MCP 2025-11-25 协议常量、内嵌卡带规范说明、工具列表定义、以及不篡改字节流的透明 stdin EOF 观测器。

use rmcp::model::{ProtocolVersion, Tool, ToolAnnotations};
use serde_json::{Value, json};
use std::{
    io,
    pin::Pin,
    sync::{Arc, OnceLock},
    task::{Context, Poll},
    time::Instant,
};
use tokio::{
    io::{AsyncRead, ReadBuf, Stdin},
    sync::Notify,
};

pub const PROTOCOL: ProtocolVersion = ProtocolVersion::V_2025_11_25;

#[derive(Debug)]
pub enum ServeError {
    Service,
    CleanupUnconfirmed,
}

pub fn load_embedded_spec() -> serde_json::Result<Value> {
    Ok(json!({
        "schema": "relay.card/1",
        "card_schema": serde_json::from_str::<Value>(include_str!("../../../schema/card.schema.json"))?,
        "guide": include_str!("../../../schema/card.md"),
        "example": serde_json::from_str::<Value>(include_str!("../../../schema/examples/minimal.json"))?,
    }))
}

fn readonly_tool(name: &'static str, description: &'static str, with_path: bool) -> Tool {
    let schema = if with_path {
        json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Relative .json path within the startup cards root; use / separators."
                }
            },
            "required": ["path"],
            "additionalProperties": false,
        })
    } else {
        json!({"type": "object", "properties": {}, "additionalProperties": false})
    };
    Tool::new(
        name,
        description,
        schema.as_object().expect("object schema").clone(),
    )
    .with_annotations(
        ToolAnnotations::new()
            .read_only(true)
            .destructive(false)
            .idempotent(true)
            .open_world(false),
    )
}

pub fn build_tools_list(enable_run: bool, enable_run_read: bool) -> Vec<Tool> {
    let mut tools = vec![
        readonly_tool(
            "relay_spec",
            "Get the embedded relay.card/1 schema, guide and minimal example.",
            false,
        ),
        readonly_tool(
            "relay_card_read",
            "Read a valid card and its static validation; never execute steps.",
            true,
        ),
        readonly_tool(
            "relay_card_validate",
            "Statically validate a card; no tool availability or execution checks.",
            true,
        ),
    ];
    if enable_run {
        let schema = json!({
            "type": "object",
            "properties": {
                "request_id": {"type": "string", "pattern": "^[A-Za-z0-9_.-]{1,128}$"},
                "path": {"type": "string"},
                "inputs": {"type": "object"}
            },
            "required": ["request_id", "path", "inputs"],
            "additionalProperties": false
        });
        tools.push(
            Tool::new(
                "relay_run",
                "Run the fixed card with explicit local bindings. Reuse the same request_id to query the same run; never automatically retry an unknown outcome with a new ID.",
                schema.as_object().expect("object schema").clone(),
            )
            .with_annotations(
                ToolAnnotations::new()
                    .read_only(false)
                    .destructive(true)
                    .idempotent(false)
                    .open_world(true),
            ),
        );
    }
    if enable_run_read {
        let schema = json!({
            "type": "object",
            "properties": {
                "request_id": {"type": "string", "pattern": "^[A-Za-z0-9_.-]{1,128}$"}
            },
            "required": ["request_id"],
            "additionalProperties": false
        });
        tools.push(
            Tool::new(
                "relay_run_read",
                "Read a saved run and verify its artifacts; never execute tools.",
                schema.as_object().unwrap().clone(),
            )
            .with_annotations(
                ToolAnnotations::new()
                    .read_only(true)
                    .destructive(false)
                    .idempotent(true)
                    .open_world(false),
            ),
        );
    }
    tools
}

/// 透明 stdin 包装：在不改动任何字节的前提下精确捕捉 EOF 时刻并唤醒关闭流水线。
pub struct EofInput {
    pub stdin: Stdin,
    pub eof: Arc<Notify>,
    pub eof_at: Arc<OnceLock<Instant>>,
}

impl AsyncRead for EofInput {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let remaining = buf.remaining();
        let result = Pin::new(&mut self.stdin).poll_read(cx, buf);
        if matches!(&result, Poll::Ready(Err(_)))
            || (matches!(&result, Poll::Ready(Ok(())))
                && remaining > 0
                && buf.filled().len() == before)
        {
            self.eof_at.get_or_init(Instant::now);
            self.eof.notify_one();
        }
        result
    }
}
