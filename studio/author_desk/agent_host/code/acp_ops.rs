//! C3e 代理驱动与会话宿主 · ACP v1 JSON-RPC 调令、会话控制与流式更新事件解析。

use super::acp_client::{AcpLiveMeta, AcpLiveSession};
use super::types::{AcpTurnOutcome, AgentUiEvent, CfCardContext, now_epoch_secs};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    sync::{broadcast, oneshot},
};

impl AcpLiveSession {
    pub async fn rpc_call(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        if !self.alive.load(Ordering::Acquire) {
            return Err("ACP 会话已断开".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_rpc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');
        {
            let mut w = self.stdin.lock().await;
            if let Err(e) = w.write_all(line.as_bytes()).await.and_then(|_| Ok(())) {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("写入 ACP 管道失败：{e}"));
            }
            if let Err(e) = w.flush().await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("刷新 ACP 管道失败：{e}"));
            }
        }

        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err("等待 ACP 响应通道关闭".into()),
            Err(_) => {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                Err(format!("ACP 请求 `{method}` 超时"))
            }
        }
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        if !self.alive.load(Ordering::Acquire) {
            return Ok(());
        }
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');
        let mut w = self.stdin.lock().await;
        w.write_all(line.as_bytes())
            .await
            .map_err(|e| format!("写入 ACP 通知失败：{e}"))?;
        w.flush()
            .await
            .map_err(|e| format!("刷新 ACP 通知失败：{e}"))?;
        Ok(())
    }

    pub async fn rpc_call_activity_aware(
        &self,
        method: &str,
        params: Value,
        idle_timeout: Duration,
        max_total: Duration,
    ) -> Result<Value, String> {
        if !self.alive.load(Ordering::Acquire) {
            return Err("ACP 会话已断开".into());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = oneshot::channel();
        self.pending_rpc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);

        self.last_activity_epoch
            .store(now_epoch_secs(), Ordering::Release);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');
        {
            let mut w = self.stdin.lock().await;
            if let Err(e) = w.write_all(line.as_bytes()).await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("写入 ACP 管道失败：{e}"));
            }
            if let Err(e) = w.flush().await {
                self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                return Err(format!("刷新 ACP 管道失败：{e}"));
            }
        }

        let started = std::time::Instant::now();
        let idle_secs = idle_timeout.as_secs().max(30);
        loop {
            tokio::select! {
                res = &mut rx => {
                    return match res {
                        Ok(inner) => inner,
                        Err(_) => Err("等待 ACP 响应通道关闭".into()),
                    };
                }
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    let now = now_epoch_secs();
                    let last = self.last_activity_epoch.load(Ordering::Acquire);
                    if now.saturating_sub(last) >= idle_secs || started.elapsed() >= max_total {
                        self.pending_rpc.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        return Err(format!("ACP 请求 `{method}` 长时间无响应超时"));
                    }
                }
            }
        }
    }

    pub fn set_active_native_session_id(&self, new_id: String) {
        *self.native_session_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(new_id);
    }

    pub async fn send_prompt(
        &self,
        message_id: &str,
        prompt_blocks: Vec<Value>,
    ) -> Result<AcpTurnOutcome, (String, String, Option<String>, Vec<Value>)> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| ("ACP 会话缺少 native_session_id".to_owned(), String::new(), None, Vec::new()))?;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(message_id.to_owned());
        self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.active_tools_buf.lock().unwrap_or_else(|e| e.into_inner()).clear();

        // 活跃度续期超时：只要代理持续在输出文字/思考/调用工具/试跑，绝不误判 600s 超时；仅在连续 10 分钟完全无活动或总时长超过 60 分钟时才超时并主动 cancel
        let res = self
            .rpc_call_activity_aware(
                "session/prompt",
                json!({
                    "sessionId": native_id,
                    "prompt": prompt_blocks,
                }),
                Duration::from_secs(600),
                Duration::from_secs(3600),
            )
            .await;

        *self.active_turn_msg_id.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if res.is_err() {
            self.cancel_turn().await;
        }
        let text = self.active_text_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking_raw = self.active_thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let thinking = (!thinking_raw.trim().is_empty()).then_some(thinking_raw);
        let tools = self.active_tools_buf.lock().unwrap_or_else(|e| e.into_inner()).clone();

        match res {
            Ok(val) => {
                let stop_reason = val["stopReason"]
                    .as_str()
                    .or_else(|| val["stop_reason"].as_str())
                    .unwrap_or("end_turn")
                    .to_owned();
                let final_text = if !text.trim().is_empty() {
                    text
                } else {
                    val["text"].as_str().unwrap_or("已完成本轮处理。").to_owned()
                };
                Ok(AcpTurnOutcome {
                    stop_reason,
                    text: final_text,
                    thinking,
                    tools,
                })
            }
            Err(e) => Err((e, text, thinking, tools)),
        }
    }

    pub async fn fork_native_session(&self, ctx: &CfCardContext) -> Result<String, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        if !self.supports_fork.load(Ordering::Acquire) {
            return Err("当前 ACP 驱动未声明 session/fork 能力".into());
        }
        let cfg_str = ctx
            .author_config_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let res = self
            .rpc_call(
                "session/fork",
                json!({
                    "sessionId": native_id,
                    "cwd": ctx.cards_root.to_string_lossy(),
                    "mcpServers": [{
                        "name": "cartridgeflow-author",
                        "command": ctx.cli_exe_path,
                        "args": ["author-mcp", "--config", cfg_str],
                        "env": []
                    }]
                }),
                Duration::from_secs(20),
            )
            .await?;
        res["sessionId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "session/fork 未返回新 sessionId".to_owned())
    }

    pub async fn cancel_turn(&self) {
        let native_id = {
            self.native_session_id
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        if let Some(native_id) = native_id {
            let _ = self
                .notify("session/cancel", json!({ "sessionId": native_id }))
                .await;
        }
    }

    pub fn resolve_permission(&self, request_id: &str, option_id: Option<&str>) -> bool {
        let pending = self
            .pending_perms
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(request_id);
        let Some(p) = pending else {
            return false;
        };
        let payload = match option_id.filter(|s| !s.trim().is_empty()) {
            Some(oid) => json!({ "outcome": { "outcome": "selected", "optionId": oid } }),
            None => json!({ "outcome": { "outcome": "cancelled" } }),
        };
        p.reply_tx.send(payload).is_ok()
    }

    pub fn meta_snapshot(&self) -> Value {
        let m = self.meta.lock().unwrap_or_else(|e| e.into_inner()).clone();
        serde_json::to_value(m).unwrap_or(Value::Null)
    }

    pub async fn set_model(&self, model_id: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_model",
                json!({ "sessionId": native_id, "modelId": model_id }),
                Duration::from_secs(15),
            )
            .await?;
        self.meta
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_model_id = Some(model_id.to_owned());
        Ok(res)
    }

    pub async fn set_mode(&self, mode_id: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_mode",
                json!({ "sessionId": native_id, "modeId": mode_id }),
                Duration::from_secs(15),
            )
            .await?;
        self.meta
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current_mode_id = Some(mode_id.to_owned());
        Ok(res)
    }

    pub async fn set_config_option(&self, config_id: &str, value: &str) -> Result<Value, String> {
        let native_id = self
            .native_session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or("当前会话无原生会话 ID")?;
        let res = self
            .rpc_call(
                "session/set_config_option",
                json!({ "sessionId": native_id, "configId": config_id, "value": value }),
                Duration::from_secs(15),
            )
            .await?;
        if let Some(opts) = res.get("configOptions").and_then(Value::as_array) {
            self.meta
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .config_options = opts.clone();
        }
        Ok(res)
    }

    pub async fn list_native_sessions(&self, cwd: &Path) -> Result<Vec<Value>, String> {
        let res = self
            .rpc_call(
                "session/list",
                json!({ "cwd": cwd.to_string_lossy() }),
                Duration::from_secs(15),
            )
            .await?;
        Ok(res["sessions"].as_array().cloned().unwrap_or_default())
    }

    pub async fn logout(&self) -> Result<Value, String> {
        self.rpc_call("logout", json!({}), Duration::from_secs(15))
            .await
    }

    pub async fn shutdown(&self) {
        self.alive.store(false, Ordering::Release);
        self.cancel_turn().await;
        let mut child = self.child.lock().await;
        let _ = child.start_kill();
        let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
        if let Some(h) = self.reader_task.lock().unwrap_or_else(|e| e.into_inner()).take() {
            h.abort();
        }
    }
}

fn extract_acp_text_chunk(update: &Value) -> Option<String> {
    if let Some(t) = update["content"]["text"].as_str() {
        return Some(t.to_owned());
    }
    if let Some(t) = update["text"].as_str() {
        return Some(t.to_owned());
    }
    if let Some(arr) = update["content"].as_array() {
        let joined: String = arr
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect();
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

pub(super) fn handle_acp_session_update(
    session_id: &str,
    params: &Value,
    active_msg_id: &Arc<Mutex<Option<String>>>,
    text_buf: &Arc<Mutex<String>>,
    thinking_buf: &Arc<Mutex<String>>,
    tools_buf: &Arc<Mutex<Vec<Value>>>,
    meta_arc: &Arc<Mutex<AcpLiveMeta>>,
    events_tx: &broadcast::Sender<AgentUiEvent>,
) {
    let update = params.get("update").unwrap_or(params);
    let kind = update["sessionUpdate"]
        .as_str()
        .or_else(|| update["type"].as_str())
        .unwrap_or("");
    let active_msg_opt = active_msg_id
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    match kind {
        "agent_message_chunk" | "message_chunk" => {
            let Some(msg_id) = active_msg_opt else { return };
            if let Some(delta) = extract_acp_text_chunk(update) {
                text_buf.lock().unwrap_or_else(|e| e.into_inner()).push_str(&delta);
                let _ = events_tx.send(AgentUiEvent::MessageDelta {
                    session_id: session_id.to_owned(),
                    message_id: msg_id,
                    channel: "text".into(),
                    delta,
                });
            }
        }
        "agent_thought_chunk" | "thought_chunk" => {
            let Some(msg_id) = active_msg_opt else { return };
            if let Some(delta) = extract_acp_text_chunk(update) {
                thinking_buf.lock().unwrap_or_else(|e| e.into_inner()).push_str(&delta);
                let _ = events_tx.send(AgentUiEvent::MessageDelta {
                    session_id: session_id.to_owned(),
                    message_id: msg_id,
                    channel: "thinking".into(),
                    delta,
                });
            }
        }
        "tool_call" | "tool_call_update" => {
            if active_msg_opt.is_none() {
                return;
            }
            let tool_call_id = update["toolCallId"]
                .as_str()
                .or_else(|| update["id"].as_str())
                .unwrap_or("tool")
                .to_owned();
            let title = update["title"]
                .as_str()
                .or_else(|| update["name"].as_str())
                .unwrap_or("工具调用")
                .to_owned();
            let tool_name = update["kind"]
                .as_str()
                .or_else(|| update["name"].as_str())
                .unwrap_or(&title)
                .to_owned();
            let status = update["status"].as_str().unwrap_or("in_progress").to_owned();
            let input = update.get("rawInput").cloned();
            let output = update.get("rawOutput").cloned();
            let step_id = input
                .as_ref()
                .and_then(|v| v["step_id"].as_str().map(str::to_owned));
            let trial_id = output
                .as_ref()
                .and_then(|v| v["trial_id"].as_str().map(str::to_owned));
            {
                let mut tlist = tools_buf.lock().unwrap_or_else(|e| e.into_inner());
                let compact_entry = json!({
                    "tool_call_id": tool_call_id,
                    "tool_name": tool_name,
                    "title": title,
                    "status": status,
                    "step_id": step_id,
                    "trial_id": trial_id,
                });
                if let Some(existing) = tlist
                    .iter_mut()
                    .find(|x| x["tool_call_id"].as_str() == Some(tool_call_id.as_str()))
                {
                    *existing = compact_entry;
                } else if tlist.len() < 64 {
                    tlist.push(compact_entry);
                }
            }
            let _ = events_tx.send(AgentUiEvent::ToolCallUpdate {
                session_id: session_id.to_owned(),
                tool_call_id,
                tool_name,
                title,
                status,
                input,
                output,
                step_id,
                trial_id,
            });
        }
        "available_commands_update" => {
            if let Some(cmds) = update["availableCommands"].as_array() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.available_commands = cmds.clone();
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        "usage_update" => {
            let snap = {
                let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(used) = update["used"].as_u64() {
                    m.context_used = used;
                }
                if let Some(size) = update["size"].as_u64() {
                    m.context_size = size;
                }
                serde_json::to_value(m.clone()).unwrap_or(Value::Null)
            };
            let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                session_id: session_id.to_owned(),
                meta: snap,
            });
        }
        "current_mode_update" => {
            if let Some(mode_id) = update["currentModeId"].as_str() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.current_mode_id = Some(mode_id.to_owned());
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        "config_option_update" => {
            if let Some(opts) = update["configOptions"].as_array() {
                let snap = {
                    let mut m = meta_arc.lock().unwrap_or_else(|e| e.into_inner());
                    m.config_options = opts.clone();
                    serde_json::to_value(m.clone()).unwrap_or(Value::Null)
                };
                let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
                    session_id: session_id.to_owned(),
                    meta: snap,
                });
            }
        }
        _ => {}
    }
}
