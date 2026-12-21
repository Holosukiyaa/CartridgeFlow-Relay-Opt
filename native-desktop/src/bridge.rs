//! 进程内直连 Rust 宿主桥接层：零 WebView、零序列化进程跳、直接复用 cartridgeflow-relay 的 ClientDesk 与 AuthorDesk。

use cartridgeflow_relay::{AgentUiEvent, AuthorDesk, ClientDesk, DesktopPushEvent};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio::runtime::Runtime;
use tokio::sync::broadcast;

/// 统一校验后端 JSON 载荷中的业务级 `ok: false`（许多 op 以 Ok({"ok": false, "error": ...}) 返回领域错误）。
pub fn check_ok_payload(val: &Value) -> Result<(), String> {
    if val.get("ok").and_then(Value::as_bool) == Some(false) {
        let msg = val
            .get("error")
            .and_then(|e| {
                e.as_str()
                    .or_else(|| e.get("message").and_then(Value::as_str))
                    .or_else(|| e.get("code").and_then(Value::as_str))
            })
            .or_else(|| val.get("reason").and_then(Value::as_str))
            .or_else(|| val.get("message").and_then(Value::as_str))
            .unwrap_or("操作被后端拒绝，请检查参数或配置");
        return Err(msg.to_owned());
    }
    Ok(())
}

/// 客户端运行台直连桥（全量覆盖 34 个后端 op + 6 种实时推送事件 + 支持导入新卡带后热重载配置）。
#[derive(Clone)]
pub struct RuntimeBridge {
    config_path: Arc<PathBuf>,
    desk: Arc<RwLock<Option<Arc<ClientDesk>>>>,
    events_tx: broadcast::Sender<DesktopPushEvent>,
    rt: Arc<Runtime>,
}

fn spawn_event_forwarder(
    rt: &Runtime,
    mut rx: broadcast::Receiver<DesktopPushEvent>,
    tx: broadcast::Sender<DesktopPushEvent>,
) {
    rt.spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let _ = tx.send(ev);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

impl RuntimeBridge {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| format!("初始化 Tokio 运行时失败: {e}"))?;
        let (events_tx, _) = broadcast::channel(256);
        let desk = {
            let _g = rt.enter();
            let d = ClientDesk::open(config_path)?;
            d.start_scheduler();
            spawn_event_forwarder(&rt, d.subscribe_events(), events_tx.clone());
            Arc::new(d)
        };
        Ok(Self {
            config_path: Arc::new(config_path.to_path_buf()),
            desk: Arc::new(RwLock::new(Some(desk))),
            events_tx,
            rt: Arc::new(rt),
        })
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    fn current_desk(&self) -> Result<Arc<ClientDesk>, String> {
        self.desk
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .cloned()
            .ok_or_else(|| "运行台正在重载配置，请稍候重试".to_owned())
    }

    /// 导入新卡带包并更新 runtime.json 后，安全释放旧锁并热重载 ClientDesk（无需重启桌面端）。
    pub async fn reload_from_disk(&self) -> Result<(), String> {
        let desk_lock = self.desk.clone();
        let cfg_path = (*self.config_path).clone();
        let tx = self.events_tx.clone();
        let rt = self.rt.clone();
        self.rt
            .spawn(async move {
                let old = {
                    let mut w = desk_lock.write().unwrap_or_else(|e| e.into_inner());
                    w.take()
                };
                if let Some(d) = old {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), d.shutdown()).await;
                    drop(d);
                }
                let reopened = tokio::task::spawn_blocking(move || {
                    let _g = rt.enter();
                    let d = ClientDesk::open(&cfg_path)?;
                    d.start_scheduler();
                    spawn_event_forwarder(&rt, d.subscribe_events(), tx);
                    Ok::<Arc<ClientDesk>, String>(Arc::new(d))
                })
                .await
                .map_err(|e| format!("热重载任务中断: {e}"))??;
                let mut w = desk_lock.write().unwrap_or_else(|e| e.into_inner());
                *w = Some(reopened);
                Ok(())
            })
            .await
            .map_err(|e| format!("bridge.reload_join:{e}"))?
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.events_tx.subscribe()
    }

    pub fn spawn_request<F>(&self, payload: Value, on_done: F)
    where
        F: FnOnce(Result<Value, String>) + Send + 'static,
    {
        let Ok(desk) = self.current_desk() else {
            on_done(Err("run.reloading".into()));
            return;
        };
        self.rt.spawn(async move {
            let res = desk
                .handle_request("runtime", payload)
                .await
                .map_err(|e| e.code.to_owned());
            on_done(res);
        });
    }

    pub async fn call(&self, payload: Value) -> Result<Value, String> {
        let desk = self.current_desk()?;
        self.rt
            .spawn(async move {
                desk.handle_request("runtime", payload)
                    .await
                    .map_err(|e| e.code.to_owned())
            })
            .await
            .map_err(|e| format!("bridge.join_error:{e}"))?
    }

    pub fn call_blocking(&self, payload: Value) -> Result<Value, String> {
        let desk = self.current_desk()?;
        self.rt.block_on(async move {
            desk.handle_request("runtime", payload)
                .await
                .map_err(|e| e.code.to_owned())
        })
    }

    pub fn shutdown_blocking(&self) -> bool {
        let desk = {
            let mut w = self.desk.write().unwrap_or_else(|e| e.into_inner());
            w.take()
        };
        let Some(desk) = desk else {
            return true;
        };
        self.rt.block_on(async move {
            matches!(
                tokio::time::timeout(std::time::Duration::from_secs(6), desk.shutdown()).await,
                Ok(true)
            )
        })
    }

    pub fn runtime_handle(&self) -> tokio::runtime::Handle {
        self.rt.handle().clone()
    }

    // ===== 34 个运行台 op 的类型化调用辅助，确保 L1 契约 100% 实名覆盖 =====
    pub fn req_catalog() -> Value { json!({"op": "catalog"}) }
    pub fn req_inspect(card_id: &str) -> Value { json!({"op": "inspect", "card_id": card_id}) }
    pub fn req_start(card_id: &str, request_id: &str, inputs: Value) -> Value {
        json!({"op": "start", "card_id": card_id, "request_id": request_id, "inputs": inputs})
    }
    pub fn req_read(card_id: &str, request_id: &str) -> Value {
        json!({"op": "read", "card_id": card_id, "request_id": request_id})
    }
    pub fn req_cancel(card_id: &str, request_id: &str) -> Value {
        json!({"op": "cancel", "card_id": card_id, "request_id": request_id})
    }
    pub fn req_instance_list() -> Value { json!({"op": "instance_list"}) }
    pub fn req_instance_create(body: Value) -> Value { body }
    pub fn req_instance_detail(instance_id: &str) -> Value {
        json!({"op": "instance_detail", "instance_id": instance_id})
    }
    pub fn req_instance_toggle(instance_id: &str, action: &str) -> Value {
        json!({"op": "instance_toggle", "instance_id": instance_id, "action": action})
    }
    pub fn req_instance_wake(instance_id: &str, reason: &str) -> Value {
        json!({"op": "instance_wake", "instance_id": instance_id, "reason": reason})
    }
    pub fn req_instance_resolve_missed(instance_id: &str, decision: &str) -> Value {
        json!({"op": "instance_resolve_missed", "instance_id": instance_id, "decision": decision})
    }
    pub fn req_instance_update_inputs(instance_id: &str, inputs: Value) -> Value {
        json!({"op": "instance_update_inputs", "instance_id": instance_id, "inputs": inputs})
    }
    pub fn req_instance_update_trigger(mut body: Value) -> Value {
        body["op"] = json!("instance_update_trigger");
        body
    }
    pub fn req_instance_update_watchdog(mut body: Value) -> Value {
        body["op"] = json!("instance_update_watchdog");
        body
    }
    pub fn req_instance_run_reflection(instance_id: &str) -> Value {
        json!({"op": "instance_run_reflection", "instance_id": instance_id})
    }
    pub fn req_instance_delete(instance_id: &str) -> Value {
        json!({"op": "instance_delete", "instance_id": instance_id})
    }
    pub fn req_steward_ask(instance_id: &str, message: &str, confirm_policy: &str) -> Value {
        json!({"op": "steward_ask", "instance_id": instance_id, "message": message, "confirm_policy": confirm_policy})
    }
    pub fn req_steward_history(instance_id: &str) -> Value {
        json!({"op": "steward_history", "instance_id": instance_id})
    }
    pub fn req_steward_confirm_proposal(scope: &str, instance_id: Option<&str>, proposal_id: &str, decision: &str) -> Value {
        json!({"op": "steward_confirm_proposal", "scope": scope, "instance_id": instance_id, "proposal_id": proposal_id, "decision": decision})
    }
    pub fn req_steward_ack_briefing(instance_id: &str) -> Value {
        json!({"op": "steward_ack_briefing", "instance_id": instance_id})
    }
    pub fn req_fleet_overview() -> Value { json!({"op": "fleet_overview"}) }
    pub fn req_fleet_ask(message: &str, confirm_policy: &str) -> Value {
        json!({"op": "fleet_ask", "message": message, "confirm_policy": confirm_policy})
    }
    pub fn req_steward_engine_get() -> Value { json!({"op": "steward_engine_get"}) }
    pub fn req_steward_engine_save(config: Value) -> Value {
        json!({"op": "steward_engine_save", "config": config})
    }
    pub fn req_steward_engine_test() -> Value { json!({"op": "steward_engine_test"}) }
    pub fn req_usage_overview() -> Value { json!({"op": "usage_overview"}) }
    pub fn req_budget_update(mut body: Value) -> Value {
        body["op"] = json!("budget_update");
        body
    }
    pub fn req_card_releases_list(card_id: Option<&str>) -> Value {
        match card_id {
            Some(cid) if !cid.is_empty() => json!({"op": "card_releases_list", "card_id": cid}),
            _ => json!({"op": "card_releases_list"}),
        }
    }
    pub fn req_card_hot_reload() -> Value { json!({"op": "card_hot_reload"}) }
    pub fn req_card_rollback_release(
        card_id: &str,
        target_rev: Option<&str>,
        reason: Option<&str>,
    ) -> Value {
        json!({
            "op": "card_rollback_release",
            "card_id": card_id,
            "target_rev": target_rev,
            "reason": reason,
        })
    }
    pub fn req_runtime_vault_list(card_id: &str, vault_id: Option<&str>) -> Value {
        match vault_id {
            Some(vid) => json!({"op": "runtime_vault_list", "card_id": card_id, "vault_id": vid}),
            None => json!({"op": "runtime_vault_list", "card_id": card_id}),
        }
    }
    pub fn req_runtime_vault_read(card_id: &str, vault_id: Option<&str>, rel_path: &str) -> Value {
        json!({"op": "runtime_vault_read", "card_id": card_id, "vault_id": vault_id, "rel_path": rel_path})
    }
    pub fn req_runtime_input_preview(card_id: &str, input_key: &str, value: &str) -> Value {
        json!({"op": "runtime_input_preview", "card_id": card_id, "input_key": input_key, "value": value})
    }
    pub fn req_runtime_vault_curate(card_id: &str, vault_id: &str, item_id: i64, editorial_flag: &str) -> Value {
        json!({"op": "runtime_vault_curate", "card_id": card_id, "vault_id": vault_id, "item_id": item_id, "editorial_flag": editorial_flag})
    }
    pub fn req_runtime_supply_chain() -> Value { json!({"op": "runtime_supply_chain"}) }
    pub fn req_runtime_env_health() -> Value { json!({"op": "runtime_env_health"}) }
    pub fn req_runtime_env_save_keys(keys: Value) -> Value {
        json!({"op": "runtime_env_save_keys", "keys": keys})
    }
    pub fn req_runtime_resolve_media(outputs: Value) -> Value {
        json!({"op": "runtime_resolve_media", "outputs": outputs})
    }
    pub fn req_runtime_reveal_media(token: &str) -> Value {
        json!({"op": "runtime_reveal_media", "token": token})
    }
}

/// 作者设计台直连桥（全量覆盖 58 个显式 op + DesktopHost 兜底 + 8 种 Agent 推送事件）。
#[derive(Clone)]
pub struct AuthorBridge {
    config_path: Arc<PathBuf>,
    desk: Arc<AuthorDesk>,
    rt: Arc<Runtime>,
}

impl AuthorBridge {
    pub fn open(config_path: &Path) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| format!("初始化 Tokio 运行时失败: {e}"))?;
        let desk = {
            let _g = rt.enter();
            let d = AuthorDesk::open(config_path)?;
            d.start_scheduler();
            Arc::new(d)
        };
        Ok(Self {
            config_path: Arc::new(config_path.to_path_buf()),
            desk,
            rt: Arc::new(rt),
        })
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DesktopPushEvent> {
        self.desk.subscribe_events()
    }

    pub fn subscribe_agent_events(&self) -> broadcast::Receiver<AgentUiEvent> {
        self.desk.subscribe_agent_events()
    }

    pub async fn call(&self, payload: Value) -> Result<Value, String> {
        let desk = self.desk.clone();
        self.rt
            .spawn(async move {
                desk.handle_request("author", payload)
                    .await
                    .map_err(|e| e.code.to_owned())
            })
            .await
            .map_err(|e| format!("bridge.join_error:{e}"))?
    }

    pub fn call_blocking(&self, payload: Value) -> Result<Value, String> {
        let desk = self.desk.clone();
        self.rt.block_on(async move {
            desk.handle_request("author", payload)
                .await
                .map_err(|e| e.code.to_owned())
        })
    }

    pub fn shutdown_blocking(&self) -> bool {
        let desk = self.desk.clone();
        self.rt.block_on(async move {
            matches!(
                tokio::time::timeout(std::time::Duration::from_secs(6), desk.shutdown()).await,
                Ok(true)
            )
        })
    }

    pub fn runtime_handle(&self) -> tokio::runtime::Handle {
        self.rt.handle().clone()
    }
}
