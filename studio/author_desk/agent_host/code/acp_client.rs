//! C3e 代理驱动与会话宿主 · ACP v1 会话连接建立、元数据采集与后台读取循环。

use super::acp_ops::handle_acp_session_update;
use super::cf_index::{build_cf_system_adaptation, load_user_global_mcp_servers};
use super::types::{
    AgentUiEvent, CfCardContext, DriverProbeStatus, PermissionProfile, TEMP_SEQ, now_epoch_secs,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::{broadcast, oneshot},
    task::JoinHandle,
};

// ==================== ACP v1 双向 JSON-RPC 客户端（零新增 crate 依赖） ====================

pub(super) struct PendingPermission {
    pub(super) reply_tx: oneshot::Sender<Value>,
}

/// ACP 会话期间实时采集的驱动元数据（订阅等级、可用模型/思考深度/模式、动态原生斜杠命令、上下文 Token 占用与认证能力）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcpLiveMeta {
    #[serde(default)]
    pub agent_name: Option<String>,
    #[serde(default)]
    pub agent_version: Option<String>,
    #[serde(default)]
    pub tier_name: Option<String>,
    #[serde(default)]
    pub tier_id: Option<String>,
    #[serde(default)]
    pub auth_methods: Vec<Value>,
    #[serde(default)]
    pub supports_logout: bool,
    #[serde(default)]
    pub supports_list_sessions: bool,
    #[serde(default)]
    pub available_models: Vec<Value>,
    #[serde(default)]
    pub current_model_id: Option<String>,
    #[serde(default)]
    pub available_modes: Vec<Value>,
    #[serde(default)]
    pub current_mode_id: Option<String>,
    #[serde(default)]
    pub config_options: Vec<Value>,
    #[serde(default)]
    pub available_commands: Vec<Value>,
    #[serde(default)]
    pub context_used: u64,
    #[serde(default)]
    pub context_size: u64,
}

pub struct AcpLiveSession {
    pub native_session_id: Mutex<Option<String>>,
    pub supports_image: AtomicBool,
    pub supports_fork: AtomicBool,
    pub resumed_natively: AtomicBool,
    pub alive: Arc<AtomicBool>,
    pub meta: Arc<Mutex<AcpLiveMeta>>,
    pub(super) stdin: Arc<tokio::sync::Mutex<ChildStdin>>,
    pub(super) child: Arc<tokio::sync::Mutex<Child>>,
    pub(super) pending_rpc: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>,
    pub(super) pending_perms: Arc<Mutex<HashMap<String, PendingPermission>>>,
    pub(super) next_id: AtomicU64,
    pub(super) active_turn_msg_id: Arc<Mutex<Option<String>>>,
    pub(super) active_text_buf: Arc<Mutex<String>>,
    pub(super) active_thinking_buf: Arc<Mutex<String>>,
    pub(super) active_tools_buf: Arc<Mutex<Vec<Value>>>,
    pub(super) last_activity_epoch: Arc<AtomicU64>,
    pub(super) reader_task: Mutex<Option<JoinHandle<()>>>,
}

impl AcpLiveSession {
    pub async fn connect(
        session_id: String,
        driver: &DriverProbeStatus,
        ctx: &CfCardContext,
        profile: PermissionProfile,
        resume_native_id: Option<&str>,
        handoff_prefix: Option<&str>,
        events_tx: broadcast::Sender<AgentUiEvent>,
    ) -> Result<Arc<Self>, String> {
        let exe = driver
            .resolved_path
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&driver.manifest.executable);

        let mut cmd = Command::new(exe);
        cmd.args(&driver.manifest.acp_args);
        match profile {
            PermissionProfile::SafeTune => {
                cmd.args(&driver.manifest.safe_tune_extra_args);
            }
            PermissionProfile::CardDev => {
                cmd.args(&driver.manifest.card_dev_extra_args);
            }
        }
        cmd.current_dir(&ctx.cards_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 ACP 驱动 `{}` 失败：{e}", driver.manifest.name))?;
        let stdin = child.stdin.take().ok_or("无法打开 ACP stdin 管道")?;
        let stdout = child.stdout.take().ok_or("无法打开 ACP stdout 管道")?;

        let pending_rpc: Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let pending_perms: Arc<Mutex<HashMap<String, PendingPermission>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let meta_arc = Arc::new(Mutex::new(AcpLiveMeta::default()));
        let active_turn_msg_id = Arc::new(Mutex::new(None::<String>));
        let active_text_buf = Arc::new(Mutex::new(String::new()));
        let active_thinking_buf = Arc::new(Mutex::new(String::new()));
        let active_tools_buf = Arc::new(Mutex::new(Vec::<Value>::new()));
        let last_activity_epoch = Arc::new(AtomicU64::new(now_epoch_secs()));
        let stdin_arc = Arc::new(tokio::sync::Mutex::new(stdin));

        let live = Arc::new(Self {
            native_session_id: Mutex::new(resume_native_id.map(str::to_owned)),
            supports_image: AtomicBool::new(driver.manifest.supports_image),
            supports_fork: AtomicBool::new(driver.manifest.supports_fork),
            resumed_natively: AtomicBool::new(false),
            alive: alive.clone(),
            meta: meta_arc.clone(),
            stdin: stdin_arc.clone(),
            child: Arc::new(tokio::sync::Mutex::new(child)),
            pending_rpc: pending_rpc.clone(),
            pending_perms: pending_perms.clone(),
            next_id: AtomicU64::new(1),
            active_turn_msg_id: active_turn_msg_id.clone(),
            active_text_buf: active_text_buf.clone(),
            active_thinking_buf: active_thinking_buf.clone(),
            active_tools_buf: active_tools_buf.clone(),
            last_activity_epoch: last_activity_epoch.clone(),
            reader_task: Mutex::new(None),
        });

        // 启动后台 stdout JSON-RPC 读取循环
        let live_weak = Arc::downgrade(&live);
        let ev_tx = events_tx.clone();
        let sess_id_for_reader = session_id.clone();
        let card_id_for_reader = ctx.card_id.clone();
        let drv_id_for_reader = driver.manifest.id.clone();
        let activity_for_reader = last_activity_epoch.clone();
        let reader_handle = tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };
                activity_for_reader.store(now_epoch_secs(), Ordering::Release);

                // 1. JSON-RPC 响应（无 method，有 id）
                if msg.get("method").is_none() && msg.get("id").is_some() {
                    if let Some(id) = msg["id"].as_u64() {
                        let tx = pending_rpc
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .remove(&id);
                        if let Some(tx) = tx {
                            if let Some(err) = msg.get("error") {
                                let detail = err["message"]
                                    .as_str()
                                    .map(str::to_owned)
                                    .unwrap_or_else(|| err.to_string());
                                let _ = tx.send(Err(detail));
                            } else {
                                let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                            }
                        }
                    }
                    continue;
                }

                let method = msg["method"].as_str().unwrap_or("");
                let params = msg.get("params").cloned().unwrap_or(Value::Null);

                // 2. 服务端推送通知（session/update）
                if method == "session/update" {
                    handle_acp_session_update(
                        &sess_id_for_reader,
                        &params,
                        &active_turn_msg_id,
                        &active_text_buf,
                        &active_thinking_buf,
                        &active_tools_buf,
                        &meta_arc,
                        &ev_tx,
                    );
                    continue;
                }

                // 3. 服务端反向请求（如 session/request_permission）
                if let Some(req_id_val) = msg.get("id").cloned() {
                    if method == "session/request_permission" {
                        let perm_req_id = format!("perm_{}", TEMP_SEQ.fetch_add(1, Ordering::Relaxed));
                        let tool_title = params["toolCall"]["title"]
                            .as_str()
                            .or_else(|| params["toolCall"]["name"].as_str())
                            .unwrap_or("外部工具操作")
                            .to_owned();
                        let tool_name = params["toolCall"]["kind"]
                            .as_str()
                            .or_else(|| params["toolCall"]["name"].as_str())
                            .unwrap_or("tool")
                            .to_owned();
                        let desc = params["toolCall"]["rawInput"]
                            .as_object()
                            .map(|o| serde_json::to_string(o).unwrap_or_default())
                            .unwrap_or_default();
                        let options = params["options"].as_array().cloned().unwrap_or_default();

                        let (reply_tx, reply_rx) = oneshot::channel::<Value>();
                        pending_perms
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(perm_req_id.clone(), PendingPermission { reply_tx });

                        let _ = ev_tx.send(AgentUiEvent::PermissionRequested {
                            session_id: sess_id_for_reader.clone(),
                            request_id: perm_req_id.clone(),
                            tool_name,
                            title: tool_title,
                            description: desc,
                            options: options.clone(),
                        });

                        let stdin_reply = stdin_arc.clone();
                        let perms_cleanup = pending_perms.clone();
                        tokio::spawn(async move {
                            let chosen = match tokio::time::timeout(Duration::from_secs(180), reply_rx).await {
                                Ok(Ok(v)) => v,
                                _ => {
                                    perms_cleanup.lock().unwrap_or_else(|e| e.into_inner()).remove(&perm_req_id);
                                    json!({"outcome": {"outcome": "cancelled"}})
                                }
                            };
                            let resp = json!({
                                "jsonrpc": "2.0",
                                "id": req_id_val,
                                "result": chosen,
                            });
                            if let Ok(mut line) = serde_json::to_string(&resp) {
                                line.push('\n');
                                let mut w = stdin_reply.lock().await;
                                let _ = w.write_all(line.as_bytes()).await;
                                let _ = w.flush().await;
                            }
                        });
                    } else {
                        // 其他未实现的客户端能力请求诚实返回 MethodNotFound
                        let resp = json!({
                            "jsonrpc": "2.0",
                            "id": req_id_val,
                            "error": { "code": -32601, "message": format!("Unsupported client method: {method}") }
                        });
                        if let Ok(mut line) = serde_json::to_string(&resp) {
                            line.push('\n');
                            let mut w = stdin_arc.lock().await;
                            let _ = w.write_all(line.as_bytes()).await;
                            let _ = w.flush().await;
                        }
                    }
                }
            }

            // stdout EOF：清理挂起 RPC 并广播断线通知
            let was_alive = alive.swap(false, Ordering::AcqRel);
            {
                let mut map = pending_rpc.lock().unwrap_or_else(|e| e.into_inner());
                for (_, tx) in map.drain() {
                    let _ = tx.send(Err("ACP 代理连接意外中断（EOF）".into()));
                }
            }
            if was_alive {
                let native_id = live_weak
                    .upgrade()
                    .and_then(|s| s.native_session_id.lock().unwrap_or_else(|e| e.into_inner()).clone());
                let _ = ev_tx.send(AgentUiEvent::SessionDisconnected {
                    session_id: sess_id_for_reader,
                    card_id: card_id_for_reader,
                    driver_id: drv_id_for_reader,
                    can_resume: native_id.is_some(),
                    native_session_id: native_id,
                    reason: "外部 ACP 代理进程已退出或连接中断，可使用原会话 ID 断点续接。".into(),
                });
            }
        });
        *live.reader_task.lock().unwrap_or_else(|e| e.into_inner()) = Some(reader_handle);

        // 1. ACP initialize 握手
        let init_res = live
            .rpc_call(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": { "name": "CartridgeFlow Author Desk", "version": "1.0.0" }
                }),
                Duration::from_secs(20),
            )
            .await?;

        if let Some(img) = init_res["agentCapabilities"]["promptCapabilities"]["image"].as_bool() {
            live.supports_image.store(img, Ordering::Release);
        }
        let has_fork = init_res["agentCapabilities"]["sessionCapabilities"]
            .get("fork")
            .is_some()
            || init_res["agentCapabilities"]["session_capabilities"]
                .get("fork")
                .is_some();
        live.supports_fork.store(has_fork, Ordering::Release);
        {
            let mut m = live.meta.lock().unwrap_or_else(|e| e.into_inner());
            m.agent_name = init_res["agentInfo"]["name"].as_str().map(str::to_owned);
            m.agent_version = init_res["agentInfo"]["version"].as_str().map(str::to_owned);
            m.auth_methods = init_res["authMethods"].as_array().cloned().unwrap_or_default();
            m.supports_logout = init_res["agentCapabilities"]["auth"].get("logout").is_some();
            m.supports_list_sessions = init_res["agentCapabilities"]["sessionCapabilities"]
                .get("list")
                .is_some()
                || init_res["agentCapabilities"]["session_capabilities"]
                    .get("list")
                    .is_some();
        }

        // 2. 构造零污染会话级 author-mcp + CF 特调追加指令
        let cfg_str = ctx
            .author_config_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let mut mcp_servers_vec = vec![json!({
            "name": "cartridgeflow-author",
            "command": ctx.cli_exe_path,
            "args": ["author-mcp", "--config", cfg_str],
            "env": []
        })];
        for (name, cfg) in load_user_global_mcp_servers() {
            if let Some(cmd) = cfg["command"].as_str().filter(|s| !s.trim().is_empty()) {
                let args: Vec<Value> = cfg["args"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let env_arr: Vec<Value> = cfg["env"]
                    .as_object()
                    .map(|m| {
                        m.iter()
                            .filter_map(|(k, v)| v.as_str().map(|s| json!({"name": k, "value": s})))
                            .collect()
                    })
                    .unwrap_or_default();
                mcp_servers_vec.push(json!({
                    "name": name,
                    "command": cmd,
                    "args": args,
                    "env": env_arr,
                }));
            } else if let Some(url) = cfg["url"].as_str().filter(|s| !s.trim().is_empty()) {
                mcp_servers_vec.push(json!({
                    "name": name,
                    "type": "http",
                    "url": url,
                    "headers": [],
                }));
            }
        }
        let mcp_servers = Value::Array(mcp_servers_vec);
        let base_adaptation = build_cf_system_adaptation(ctx, profile);
        let clean_meta = json!({
            "antigravity": {
                "systemPrompt": { "append": base_adaptation }
            }
        });
        let mut fallback_adaptation = base_adaptation;
        if let Some(handoff) = handoff_prefix.filter(|s| !s.trim().is_empty()) {
            fallback_adaptation.push_str("\n\n");
            fallback_adaptation.push_str(handoff);
        }
        let fallback_meta = json!({
            "antigravity": {
                "systemPrompt": { "append": fallback_adaptation }
            }
        });

        // 3. 按需恢复旧会话（session/resume -> session/load，原生上下文 100% 完整，无需注入交接单）；
        // 仅当原生续接不可用回落到 session/new 时，才注入完整原文回溯上下文。
        let cwd_str = ctx.cards_root.to_string_lossy().into_owned();
        let (session_payload, resumed_ok) = if let Some(old_id) = resume_native_id.filter(|s| !s.trim().is_empty()) {
            let resume_params = json!({
                "sessionId": old_id,
                "cwd": cwd_str,
                "mcpServers": mcp_servers,
                "_meta": clean_meta,
            });
            let loaded = match live.rpc_call("session/resume", resume_params.clone(), Duration::from_secs(25)).await {
                Ok(v) => Ok(v),
                Err(_) => live.rpc_call("session/load", resume_params, Duration::from_secs(25)).await,
            };
            match loaded {
                Ok(val) => (val, true),
                Err(_) => {
                    let created = live.rpc_call(
                        "session/new",
                        json!({
                            "cwd": cwd_str,
                            "mcpServers": mcp_servers,
                            "_meta": fallback_meta,
                        }),
                        Duration::from_secs(25),
                    )
                    .await?;
                    (created, false)
                }
            }
        } else {
            let created = live.rpc_call(
                "session/new",
                json!({
                    "cwd": cwd_str,
                    "mcpServers": mcp_servers,
                    "_meta": fallback_meta,
                }),
                Duration::from_secs(25),
            )
            .await?;
            (created, false)
        };
        live.resumed_natively.store(resumed_ok, Ordering::Release);
        let final_native_id = session_payload["sessionId"]
            .as_str()
            .or(resume_native_id)
            .ok_or("ACP session/new 未返回 sessionId")?
            .to_owned();

        // 提取模型、思考深度、模式、订阅等级等实时元数据
        {
            let mut m = live.meta.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(models) = session_payload.get("models") {
                if let Some(arr) = models["availableModels"].as_array() {
                    m.available_models = arr.clone();
                }
                if let Some(cur) = models["currentModelId"].as_str() {
                    m.current_model_id = Some(cur.to_owned());
                }
            }
            if let Some(modes) = session_payload.get("modes") {
                if let Some(arr) = modes["availableModes"].as_array() {
                    m.available_modes = arr.clone();
                }
                if let Some(cur) = modes["currentModeId"].as_str() {
                    m.current_mode_id = Some(cur.to_owned());
                }
            }
            if let Some(opts) = session_payload["configOptions"].as_array() {
                m.config_options = opts.clone();
            }
            if let Some(tier) = session_payload.pointer("/_meta/antigravity/tier") {
                if let Some(name) = tier["name"].as_str() {
                    m.tier_name = Some(name.to_owned());
                }
                if let Some(id) = tier["id"].as_str() {
                    m.tier_id = Some(id.to_owned());
                }
            }
        }
        let _ = events_tx.send(AgentUiEvent::SessionMetaUpdated {
            session_id,
            meta: live.meta_snapshot(),
        });

        *live.native_session_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(final_native_id);
        Ok(live)
    }
}
