//! B1 命令行入口 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责解析 CLI 子命令、打印帮助信息，并提供内置的 stdio MCP 2025-11-25 印刷报价演示工具服务（供离线端到端演练使用）。

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, InitializeResult,
        ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities, Tool,
    },
    service::RequestContext,
};
use serde_json::{Value, json};
use std::{borrow::Cow, ffi::OsString, path::PathBuf};

pub enum CliCommand {
    Help,
    Version,
    Validate(PathBuf),
    PackageInspect(PathBuf),
    PackagePrepare {
        root: PathBuf,
        digest: String,
        local: PathBuf,
        out: PathBuf,
    },
    Serve {
        root: PathBuf,
        bindings: Option<PathBuf>,
        runs_root: Option<PathBuf>,
    },
    DemoTraces(PathBuf),
    PrepareDemo(PathBuf),
    AuthorMcp(PathBuf),
    ServeRuntime {
        config: PathBuf,
        listen: String,
        data_dir: Option<PathBuf>,
        media_dir: Option<PathBuf>,
        news_db: Option<PathBuf>,
    },
    Ctl {
        url: String,
        as_json: bool,
        args: Vec<String>,
    },
    InternalQuoteMcp,
    UsageError,
}

pub fn help_text() -> String {
    format!(
        "CartridgeFlow-Relay v{}\n\n\
         Usage: cartridgeflow-relay [--help | --version]\n\
                cartridgeflow-relay validate <file>\n\
                cartridgeflow-relay package inspect <directory>\n\
                cartridgeflow-relay package prepare <directory> --digest <hash> --local <file> --out <new-directory>\n\
                cartridgeflow-relay serve --cards-root <directory> [--bindings <file>] [--runs-root <directory>]\n\
                cartridgeflow-relay serve-runtime --config <runtime.json> [--listen 127.0.0.1:18420] [--data-dir <dir>] [--media-dir <dir>] [--news-db <file>]\n\
                cartridgeflow-relay ctl [--url http://127.0.0.1:18420] [--json] <health|ls|detail|wake|pause|resume|catchup|skip|schedule|ask|confirm|ack|fleet-status|fleet|usage|budget|releases|reload|rollback|logs|media|news|notify-test>\n\
                cartridgeflow-relay author-mcp --config <author.json>\n\
                cartridgeflow-relay demo-traces <output-directory>\n\n\
           --help           Show this help and exit\n\
           --version        Show the version and exit\n\
           validate <file>  Read-only static card validation; print JSON\n\
           package inspect  Inspect a portable directory package\n\
           package prepare  Verify digest & local authorization and publish a runnable copy\n\
           serve            MCP over stdio; read-only unless --bindings is explicit\n\
           serve-runtime    Headless Linux/server runtime daemon (scheduler + R5 Web UI + media/news + SMTP)\n\
           ctl              CLI control client for a running serve-runtime daemon\n\
           author-mcp       Author Desk MCP over stdio for external AI agents (live-synced with GUI)\n\
           demo-traces      Run real end-to-end scenarios and write trace.json files\n\n\
         Exit codes: 0 success/help/version/EOF, 1 validation/service error, 2 usage error.",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn parse_args(args: &[OsString]) -> CliCommand {
    match args {
        [] => CliCommand::Help,
        [flag] if flag == "--help" => CliCommand::Help,
        [flag] if flag == "--version" => CliCommand::Version,
        [cmd, ..] if cmd == "--internal-quote-mcp" => CliCommand::InternalQuoteMcp,
        [cmd, file] if cmd == "validate" => CliCommand::Validate(PathBuf::from(file)),
        [cmd, out] if cmd == "demo-traces" => CliCommand::DemoTraces(PathBuf::from(out)),
        [cmd, out] if cmd == "prepare-demo" => CliCommand::PrepareDemo(PathBuf::from(out)),
        [cmd, flag, cfg] if cmd == "author-mcp" && flag == "--config" => {
            CliCommand::AuthorMcp(PathBuf::from(cfg))
        }
        [cmd, options @ ..] if cmd == "serve-runtime" => {
            let (mut config, mut listen, mut data_dir, mut media_dir, mut news_db) =
                (None, "127.0.0.1:18420".to_owned(), None, None, None);
            for pair in options.chunks(2) {
                let [flag, value] = pair else {
                    return CliCommand::UsageError;
                };
                if value.to_string_lossy().starts_with("--") {
                    return CliCommand::UsageError;
                }
                match flag.to_str() {
                    Some("--config") if config.is_none() => config = Some(PathBuf::from(value)),
                    Some("--listen") => listen = value.to_string_lossy().into_owned(),
                    Some("--data-dir") if data_dir.is_none() => {
                        data_dir = Some(PathBuf::from(value))
                    }
                    Some("--media-dir") if media_dir.is_none() => {
                        media_dir = Some(PathBuf::from(value))
                    }
                    Some("--news-db") if news_db.is_none() => {
                        news_db = Some(PathBuf::from(value))
                    }
                    _ => return CliCommand::UsageError,
                }
            }
            match config {
                Some(config) => CliCommand::ServeRuntime {
                    config,
                    listen,
                    data_dir,
                    media_dir,
                    news_db,
                },
                None => CliCommand::UsageError,
            }
        }
        [cmd, options @ ..] if cmd == "ctl" => {
            let mut url = std::env::var("CF_RELAY_CTL_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "http://127.0.0.1:18420".to_owned());
            let mut as_json = false;
            let mut rest = Vec::new();
            let mut i = 0;
            while i < options.len() {
                let cur = options[i].to_string_lossy();
                if rest.is_empty() && cur == "--url" {
                    if i + 1 >= options.len() {
                        return CliCommand::UsageError;
                    }
                    url = options[i + 1].to_string_lossy().into_owned();
                    i += 2;
                    continue;
                }
                if rest.is_empty() && cur == "--json" {
                    as_json = true;
                    i += 1;
                    continue;
                }
                rest.push(cur.into_owned());
                i += 1;
            }
            if rest.is_empty() {
                return CliCommand::UsageError;
            }
            CliCommand::Ctl {
                url,
                as_json,
                args: rest,
            }
        }
        [cmd, action, root] if cmd == "package" && action == "inspect" => {
            CliCommand::PackageInspect(PathBuf::from(root))
        }
        [cmd, action, root, f1, digest, f2, local, f3, out]
            if cmd == "package"
                && action == "prepare"
                && f1 == "--digest"
                && f2 == "--local"
                && f3 == "--out" =>
        {
            CliCommand::PackagePrepare {
                root: PathBuf::from(root),
                digest: digest.to_string_lossy().into_owned(),
                local: PathBuf::from(local),
                out: PathBuf::from(out),
            }
        }
        [cmd, options @ ..] if cmd == "serve" => {
            let (mut root, mut bindings, mut runs_root) = (None, None, None);
            for pair in options.chunks(2) {
                let [flag, value] = pair else {
                    return CliCommand::UsageError;
                };
                if value.to_string_lossy().starts_with("--") {
                    return CliCommand::UsageError;
                }
                match flag.to_str() {
                    Some("--cards-root") if root.is_none() => root = Some(PathBuf::from(value)),
                    Some("--bindings") if bindings.is_none() => {
                        bindings = Some(PathBuf::from(value))
                    }
                    Some("--runs-root") if runs_root.is_none() => {
                        runs_root = Some(PathBuf::from(value))
                    }
                    _ => return CliCommand::UsageError,
                }
            }
            match root {
                Some(root) => CliCommand::Serve {
                    root,
                    bindings,
                    runs_root,
                },
                None => CliCommand::UsageError,
            }
        }
        _ => CliCommand::UsageError,
    }
}

/// 内置印刷报价 stdio MCP 2025-11-25 服务端（与 examples/packages/print-quote/server.py 同契约，离线零依赖可运行）。
struct BuiltinQuoteServer;

impl ServerHandler for BuiltinQuoteServer {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2025_11_25)
            .with_server_info(Implementation::new("print-quote-builtin", "1.0.0"))
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![ProtocolVersion::V_2025_11_25])
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let input_schema = json!({
            "type": "object",
            "properties": {
                "stock": {"type": "string"},
                "quantity": {"type": "string"}
            },
            "required": ["stock", "quantity"],
            "additionalProperties": false
        });
        let output_schema = json!({
            "type": "object",
            "properties": {
                "stock": {"type": "string"},
                "quantity": {"type": "integer"},
                "total_cents": {"type": "integer"},
                "currency": {"type": "string"}
            },
            "required": ["stock", "quantity", "total_cents", "currency"],
            "additionalProperties": false
        });
        let mut tool = Tool::new(
            "quote_print",
            "Quote 1..10000 copies using the chosen stock's setup and per-copy prices.",
            input_schema.as_object().unwrap().clone(),
        );
        tool.output_schema = Some(std::sync::Arc::new(output_schema.as_object().unwrap().clone()));
        let preview_input = json!({
            "type": "object",
            "properties": {
                "stock": {"type": "string"},
                "quantity": {"type": "string"},
                "prev": {"type": "object"}
            },
            "required": ["stock", "quantity"],
            "additionalProperties": false
        });
        let preview_tool = Tool::new(
            "quote_preview",
            "Render a minimal preview PNG alongside structured quote summary (used by trial lab tests).",
            preview_input.as_object().unwrap().clone(),
        );
        let mut result = ListToolsResult::default();
        result.tools = vec![tool, preview_tool];
        Ok(result)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name != "quote_print" && request.name != "quote_preview" {
            return Err(ErrorData::invalid_params("unknown tool", None));
        }
        let args = request.arguments.unwrap_or_default();
        let stock = args
            .get("stock")
            .and_then(Value::as_str)
            .ok_or_else(|| ErrorData::invalid_params("missing stock", None))?;
        let qty_str = args
            .get("quantity")
            .and_then(Value::as_str)
            .ok_or_else(|| ErrorData::invalid_params("missing quantity", None))?;
        let count: i64 = qty_str
            .parse()
            .map_err(|_| ErrorData::invalid_params("invalid quantity", None))?;
        let (setup_cents, unit_cents) = match stock {
            "flyer" => (250i64, 12i64),
            "poster" => (500i64, 85i64),
            _ => return Err(ErrorData::invalid_params("unknown stock", None)),
        };
        if !(1..=10000).contains(&count) {
            return Err(ErrorData::invalid_params("quantity out of range", None));
        }
        let total_cents = setup_cents + count * unit_cents;
        if request.name == "quote_preview" {
            let prev_total = args.get("prev").and_then(|p| p.get("total_cents")).cloned().unwrap_or(Value::Null);
            let mut res = CallToolResult::structured(json!({
                "stock": stock,
                "quantity": count,
                "total_cents": total_cents,
                "prev_total_cents": prev_total,
                "currency": "USD",
                "summary": format!("preview {stock} x {count}")
            }));
            // 合法 1x1 PNG（带完整 IHDR），用于端到端验证 C3d 预览图抓取与 MCP ImageContent 直出
            res.content.push(rmcp::model::ContentBlock::image(
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII=",
                "image/png",
            ));
            return Ok(res.into());
        }
        Ok(CallToolResult::structured(json!({
            "stock": stock,
            "quantity": count,
            "total_cents": total_cents,
            "currency": "USD"
        }))
        .into())
    }
}

pub fn run_internal_quote_mcp() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("启动内置报价 MCP 运行时失败：{e}"))?;
    runtime.block_on(async move {
        let (stdin, stdout) = rmcp::transport::stdio();
        let service = BuiltinQuoteServer
            .serve((stdin, stdout))
            .await
            .map_err(|e| format!("内置报价 MCP 握手失败：{e}"))?;
        let _ = service.waiting().await;
        Ok(())
    })
}
