//! B2 MCP 服务端 · 连接入口：通过 stdio 暴露 3~5 个固定工具，按参数显式装配卡带库、运行台与持久记录库。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    card_rules::CardStore,
    records_vault::RecordStore,
    run_admission,
    run_engine::RunManager,
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, InitializeResult,
        ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities,
    },
    service::{QuitReason, RequestContext, ServerInitializeError},
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    path::Path,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::Notify;

pub use actual::ServeError;

struct RelayServer {
    store: Arc<CardStore>,
    spec: Value,
    runs: Option<Arc<RunManager>>,
    records: Option<Arc<RecordStore>>,
}

impl RelayServer {
    fn new(
        store: Arc<CardStore>,
        runs: Option<Arc<RunManager>>,
        records: Option<Arc<RecordStore>>,
    ) -> serde_json::Result<Self> {
        Ok(Self {
            store,
            runs,
            records,
            spec: actual::load_embedded_spec()?,
        })
    }

    fn call_readonly(&self, request: CallToolRequestParams) -> Result<CallToolResult, ErrorData> {
        let invalid = || ErrorData::invalid_params("unknown tool or invalid arguments", None);
        let args = request.arguments.unwrap_or_default();
        let body = match request.name.as_ref() {
            "relay_spec" if args.is_empty() => {
                return Ok(CallToolResult::structured(self.spec.clone()));
            }
            "relay_card_read" | "relay_card_validate" if args.len() == 1 => {
                let path = args.get("path").and_then(Value::as_str).ok_or_else(invalid)?;
                self.store.inspect(path, request.name == "relay_card_read")
            }
            _ => return Err(invalid()),
        };
        if body["valid"] == false {
            Ok(CallToolResult::structured_error(body))
        } else {
            Ok(CallToolResult::structured(body))
        }
    }
}

impl ServerHandler for RelayServer {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(actual::PROTOCOL)
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![actual::PROTOCOL])
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let mut result = ListToolsResult::default();
        result.tools = actual::build_tools_list(self.runs.is_some(), self.records.is_some());
        Ok(result)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let invalid = || ErrorData::invalid_params("unknown tool or invalid arguments", None);
        if request.name == "relay_run_read" {
            let records = self.records.clone().ok_or_else(invalid)?;
            let args = request.arguments.ok_or_else(invalid)?;
            let id = args
                .get("request_id")
                .and_then(Value::as_str)
                .ok_or_else(invalid)?;
            if args.len() != 1 || !run_admission::valid_id(id) {
                return Err(invalid());
            }
            let live = self.runs.as_ref().and_then(|runs| runs.snapshot(id));
            let id = id.to_owned();
            let job = tokio::task::spawn_blocking(move || records.read(&id, live));
            let body = match tokio::time::timeout(Duration::from_secs(5), job).await {
                Ok(Ok(body)) => body,
                _ => json!({
                    "valid": false,
                    "error": {
                        "code": "record.integrity",
                        "path": "$",
                        "message": "Unable to verify saved record."
                    }
                }),
            };
            return Ok(if body["valid"] == false {
                CallToolResult::structured_error(body)
            } else {
                CallToolResult::structured(body)
            }
            .into());
        }
        if request.name == "relay_run" {
            let runs = self.runs.as_ref().ok_or_else(invalid)?;
            let args = request.arguments.ok_or_else(invalid)?;
            let id = args
                .get("request_id")
                .and_then(Value::as_str)
                .ok_or_else(invalid)?;
            let path = args.get("path").and_then(Value::as_str).ok_or_else(invalid)?;
            let inputs = args
                .get("inputs")
                .and_then(Value::as_object)
                .ok_or_else(invalid)?;
            if args.len() != 3 || !run_admission::valid_id(id) {
                return Err(invalid());
            }
            return runs
                .call(
                    id.into(),
                    path.into(),
                    inputs.clone(),
                    context.ct.cancelled_owned(),
                )
                .await
                .map(Into::into);
        }
        self.call_readonly(request).map(Into::into)
    }
}

/// 启动 stdio MCP 服务端；无 --bindings 时保持严格只读，EOF 后 5.5 秒内完成子进程清理确认。
pub fn serve(
    root: &Path,
    bindings: Option<&Path>,
    runs_root: Option<&Path>,
) -> Result<(), ServeError> {
    let store = Arc::new(CardStore::open(root).map_err(|_| ServeError::Service)?);
    let records = runs_root
        .map(RecordStore::open)
        .transpose()
        .map_err(|_| ServeError::Service)?
        .map(Arc::new);
    let runs = bindings
        .map(|path| match runs_root {
            Some(runs_dir) => Bindings::load_with_artifacts(path, root, runs_dir),
            None => Bindings::load(path),
        })
        .transpose()
        .map_err(|_| ServeError::Service)?
        .map(|b| {
            Arc::new(match &records {
                Some(rec) => RunManager::new_persistent(store.clone(), b, rec.clone()),
                None => RunManager::new(store.clone(), b),
            })
        });
    let relay = RelayServer::new(store, runs.clone(), records).map_err(|_| ServeError::Service)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| ServeError::Service)?;
    let eof_at = Arc::new(OnceLock::<Instant>::new());
    let observed = eof_at.clone();
    let result = runtime.block_on(async move {
        let eof = Arc::new(Notify::new());
        let (stdin, stdout) = rmcp::transport::stdio();
        let serving = async {
            let input = actual::EofInput {
                stdin,
                eof: eof.clone(),
                eof_at: observed.clone(),
            };
            let service = match relay.serve((input, stdout)).await {
                Ok(service) => service,
                Err(
                    ServerInitializeError::ConnectionClosed(_)
                    | ServerInitializeError::ExpectedInitializeRequest(None),
                ) => return Ok(()),
                Err(_) => return Err(ServeError::Service),
            };
            match service.waiting().await {
                Ok(QuitReason::Closed | QuitReason::Cancelled) => Ok(()),
                _ => Err(ServeError::Service),
            }
        };
        tokio::pin!(serving);
        let cleanup = async {
            if let Some(runs) = &runs {
                runs.notify_eof();
                if !runs.shutdown().await {
                    return Err(ServeError::CleanupUnconfirmed);
                }
            }
            Ok(())
        };
        let result = tokio::select! {
            result = &mut serving => Some(result),
            _ = eof.notified() => None,
        };
        let deadline = tokio::time::Instant::from_std(
            observed.get().copied().unwrap_or_else(Instant::now) + Duration::from_millis(5500),
        );
        tokio::time::timeout_at(deadline, cleanup)
            .await
            .map_err(|_| ServeError::CleanupUnconfirmed)??;
        match result {
            Some(result) => result,
            None => tokio::time::timeout_at(deadline, serving)
                .await
                .unwrap_or(Err(ServeError::Service)),
        }
    });
    let budget = eof_at
        .get()
        .map(|at| (*at + Duration::from_secs(6)).saturating_duration_since(Instant::now()))
        .unwrap_or(Duration::from_millis(250));
    runtime.shutdown_timeout(budget.min(Duration::from_millis(250)));
    result
}
