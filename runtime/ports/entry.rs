//! R0 运行台 · 连接入口：汇总本机授权绑定(R1)、持久保险库(R3)与单轮执行引擎(R2)，对外提供可追踪的完整运行台会话。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    bindings_room::Bindings,
    card_rules::CardStore,
    run_engine::RunManager,
    telemetry::TraceCollector,
    vault_hub::RecordStore,
};
use rmcp::{ErrorData, model::CallToolResult};
use serde_json::{Map, Value, json};
use std::{future::Future, path::Path, sync::Arc};

const CODE_PATH: &str = "runtime/code/impl.rs";

pub struct RuntimeDesk {
    pub store: Arc<CardStore>,
    pub runs: Arc<RunManager>,
    pub records: Option<Arc<RecordStore>>,
}

impl RuntimeDesk {
    pub fn open(
        cards_root: &Path,
        bindings_path: &Path,
        runs_root: Option<&Path>,
        trace: Option<&TraceCollector>,
    ) -> Result<Self, String> {
        if let Some(t) = trace {
            t.enter("R0", CODE_PATH, actual::summarize_desk_open(runs_root.is_some()));
        }
        let outcome = (|| {
            let store = Arc::new(CardStore::open(cards_root).map_err(|e| format!("打开卡带目录失败：{e}"))?);
            let records = match runs_root {
                Some(dir) => Some(Arc::new(RecordStore::open(dir)?)),
                None => None,
            };
            let bindings = match runs_root {
                Some(dir) => Bindings::load_traced(bindings_path, Some((cards_root, dir)), trace)?,
                None => Bindings::load_traced(bindings_path, None, trace)?,
            };
            let runs = Arc::new(match &records {
                Some(rec) => RunManager::new_persistent(store.clone(), bindings, rec.clone()),
                None => RunManager::new(store.clone(), bindings),
            });
            Ok(Self { store, runs, records })
        })();
        if let Some(t) = trace {
            match &outcome {
                Ok(_) => t.exit("R0", CODE_PATH, json!({"ready": true})),
                Err(e) => t.fail("R0", CODE_PATH, "R1", "run.binding", e),
            }
        }
        outcome
    }

    pub async fn run_once(
        &self,
        request_id: String,
        card_path: String,
        inputs: Map<String, Value>,
        expected_digest: Option<String>,
        cancelled: impl Future<Output = ()> + Send + 'static,
        trace: Option<TraceCollector>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Some(t) = &trace {
            t.enter("R0", CODE_PATH, json!({"action": "run_once", "request_id": request_id}));
        }
        let res = self
            .runs
            .call_traced(request_id, card_path, inputs, expected_digest, cancelled, trace.clone())
            .await;
        if let Some(t) = &trace {
            match &res {
                Ok(tool_res) => {
                    let status = tool_res
                        .structured_content
                        .as_ref()
                        .and_then(|v| v["status"].as_str())
                        .unwrap_or("unknown");
                    if status == "succeeded" {
                        t.exit("R0", CODE_PATH, json!({"status": status}));
                    } else {
                        let code = tool_res
                            .structured_content
                            .as_ref()
                            .and_then(|v| v["error"]["code"].as_str())
                            .unwrap_or("run.result");
                        t.fail("R0", CODE_PATH, "R2", code, "运行台单轮执行未成功");
                    }
                }
                Err(e) => t.fail("R0", CODE_PATH, "R0", "run.params", e.message.as_ref()),
            }
        }
        res
    }
}
