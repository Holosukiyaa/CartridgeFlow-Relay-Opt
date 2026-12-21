//! B6 无头运行服务与通知 · 连接入口：
//! 装配 R5(ClientDesk) + B4(安全路径) + B5(失败诊断)，提供零新增依赖的本机 HTTP/SSE 无头守护服务、
//! 现有 R5 运行台 Web 托管、成片库流式播放、SQLite 专属新闻库接口、QQ 邮箱 SMTPS 通知与纯命令行 ctl 客户端。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    client_desk::{ClientDesk, WINDOW_LABEL, embedded_web_asset},
    safe_fs,
    telemetry,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::TcpListener,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};

pub use actual::{
    HeadlessOptions, SmtpNotifyConfig, build_mime_message, format_briefing_email_section,
    format_instances_table, http_client_json, load_local_env_file, parse_byte_range,
    run_news_bridge, send_smtp_email, should_notify_instance_event,
};

const CODE_PATH: &str = "platform/headless_daemon/code/impl.rs";

static OS_STOP_FLAG: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
fn install_signal_handlers() {
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    extern "C" fn handle_stop(_sig: i32) {
        OS_STOP_FLAG.store(true, Ordering::SeqCst);
    }
    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    unsafe {
        signal(SIGINT, handle_stop);
        signal(SIGTERM, handle_stop);
    }
}

#[cfg(windows)]
fn install_signal_handlers() {
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }
    unsafe extern "system" fn handle_ctrl(_ctrl_type: u32) -> i32 {
        OS_STOP_FLAG.store(true, Ordering::SeqCst);
        1
    }
    unsafe {
        SetConsoleCtrlHandler(Some(handle_ctrl), 1);
    }
}

#[cfg(not(any(unix, windows)))]
fn install_signal_handlers() {}

enum DaemonCommand {
    DesktopRequest {
        body: Value,
        reply: oneshot::Sender<Result<Value, Value>>,
    },
    DeployRelease {
        card_id: String,
        files: Vec<(String, Vec<u8>)>,
        view: Option<Value>,
        note: Option<String>,
        activate_if_idle: bool,
        reply: oneshot::Sender<Result<Value, String>>,
    },
    SubscribeSse {
        tx: std::sync::mpsc::SyncSender<Value>,
    },
}

struct DaemonState {
    cmd_tx: mpsc::UnboundedSender<DaemonCommand>,
    paths: actual::RuntimePaths,
    card_dirs: BTreeMap<String, PathBuf>,
    smtp: Option<SmtpNotifyConfig>,
    started_epoch: u64,
    stop_flag: Arc<AtomicBool>,
}

/// 启动无头运行守护进程（CLI `serve-runtime` 入口；加载同目录 `local.env`，监听 SIGTERM/SIGINT 优雅退出）。
pub fn serve_runtime_cli(opts: HeadlessOptions) -> Result<(), String> {
    if let Some(dir) = opts.config_path.parent() {
        actual::load_local_env_file(&dir.join("local.env"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            actual::load_local_env_file(&dir.join("local.env"));
        }
    }
    OS_STOP_FLAG.store(false, Ordering::SeqCst);
    install_signal_handlers();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 Tokio 运行时失败：{e}"))?;

    runtime.block_on(async move {
        let (tx, rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            loop {
                if OS_STOP_FLAG.load(Ordering::Acquire) {
                    let _ = tx.send(());
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        });
        let bound = serve_runtime_until(opts, rx, true).await?;
        let _ = bound;
        Ok(())
    })
}

/// 可测试的无头运行服务核心入口：绑定地址、启动调度与邮件监听，等待 `shutdown_rx` 后优雅排空并退出。
pub async fn serve_runtime_until(
    opts: HeadlessOptions,
    shutdown_rx: oneshot::Receiver<()>,
    print_banner: bool,
) -> Result<std::net::SocketAddr, String> {
    let (addr, server_task) = start_headless_server(opts, print_banner)?;
    let _ = shutdown_rx.await;
    server_task.shutdown().await?;
    Ok(addr)
}

pub struct RunningHeadlessServer {
    pub addr: std::net::SocketAddr,
    stop_flag: Arc<AtomicBool>,
    desk: ClientDesk,
    dispatch_task: tokio::task::JoinHandle<()>,
    notify_task: tokio::task::JoinHandle<()>,
    accept_thread: Option<thread::JoinHandle<()>>,
}

impl RunningHeadlessServer {
    pub async fn shutdown(mut self) -> Result<(), String> {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.notify_task.abort();
        self.dispatch_task.abort();
        // 主动发一次空连接唤醒 accept 线程退出
        let _ = std::net::TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        if let Some(t) = self.accept_thread.take() {
            let _ = tokio::task::spawn_blocking(move || t.join()).await;
        }
        let clean = self.desk.shutdown().await;
        if !clean {
            return Err("cleanup_unconfirmed".into());
        }
        Ok(())
    }
}

pub fn start_headless_server(
    opts: HeadlessOptions,
    print_banner: bool,
) -> Result<(std::net::SocketAddr, RunningHeadlessServer), String> {
    let desk = ClientDesk::open(&opts.config_path)?;
    let card_dirs = actual::load_card_dirs_from_config(&opts.config_path);
    let paths = actual::resolve_runtime_paths(&opts, desk.runs_root());
    let smtp = SmtpNotifyConfig::from_env(&paths.public_url);
    let listener = TcpListener::bind(&opts.listen_addr)
        .map_err(|e| format!("绑定监听地址 {} 失败：{e}", opts.listen_addr))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("读取监听端口失败：{e}"))?;
    let _ = listener.set_nonblocking(true);

    desk.start_scheduler();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<DaemonCommand>();

    // 在 Tokio 运行时内集中派发所有异步桌面请求与 SSE 订阅，避免阻塞工作线程反调 block_on 引发死锁
    let desk_for_dispatch = desk.clone();
    let stop_for_dispatch = stop_flag.clone();
    let dispatch_task = tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            if stop_for_dispatch.load(Ordering::Acquire) {
                break;
            }
            match cmd {
                DaemonCommand::DesktopRequest { body, reply } => {
                    let desk_clone = desk_for_dispatch.clone();
                    tokio::spawn(async move {
                        let out = match desk_clone.handle_request(WINDOW_LABEL, body).await {
                            Ok(val) => Ok(val),
                            Err(err) => Err(json!(err)),
                        };
                        let _ = reply.send(out);
                    });
                }
                DaemonCommand::DeployRelease {
                    card_id,
                    files,
                    view,
                    note,
                    activate_if_idle,
                    reply,
                } => {
                    let desk_clone = desk_for_dispatch.clone();
                    tokio::task::spawn_blocking(move || {
                        let out = desk_clone.deploy_release_bundle(
                            &card_id,
                            &files,
                            view.as_ref(),
                            note.as_deref(),
                            activate_if_idle,
                        );
                        let _ = reply.send(out);
                    });
                }
                DaemonCommand::SubscribeSse { tx } => {
                    let mut rx = desk_for_dispatch.subscribe_events();
                    let stop_inner = stop_for_dispatch.clone();
                    tokio::spawn(async move {
                        while !stop_inner.load(Ordering::Acquire) {
                            match rx.recv().await {
                                Ok(ev) => {
                                    if tx.try_send(json!(ev)).is_err() {
                                        if matches!(
                                            tx.try_send(Value::Null),
                                            Err(std::sync::mpsc::TrySendError::Disconnected(_))
                                        ) {
                                            break;
                                        }
                                    }
                                }
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                                Err(_) => break,
                            }
                        }
                    });
                }
            }
        }
    });

    // 订阅实时事件流，按需异步发送 QQ 邮箱通知（绝不阻塞调度器）
    let mut events_rx = desk.subscribe_events();
    let desk_for_mail = desk.clone();
    let smtp_for_mail = smtp.clone();
    let media_for_mail = paths.media_dir.clone();
    let notify_task = tokio::spawn(async move {
        while let Ok(ev) = events_rx.recv().await {
            if ev.kind != "instance_updated" {
                continue;
            }
            let Some(ref mail_cfg) = smtp_for_mail else {
                continue;
            };
            let inst_id = ev.request_id.clone();
            let round_status = ev.status.clone();
            let detail = desk_for_mail
                .handle_request(
                    WINDOW_LABEL,
                    json!({"op": "instance_detail", "instance_id": inst_id}),
                )
                .await
                .ok();
            let inst_status = detail
                .as_ref()
                .and_then(|d| d["instance"]["status"].as_str())
                .unwrap_or("");
            let inst_name = detail
                .as_ref()
                .and_then(|d| d["instance"]["name"].as_str())
                .unwrap_or(&inst_id)
                .to_owned();
            let notice = detail
                .as_ref()
                .and_then(|d| d["instance"]["notice"].as_str())
                .unwrap_or("")
                .to_owned();
            let latest_round = detail
                .as_ref()
                .and_then(|d| d["memory"]["rounds"].as_array())
                .and_then(|arr| arr.last())
                .cloned()
                .unwrap_or(Value::Null);
            let out_str = latest_round["outputs_summary"].to_string();
            let has_media = out_str.contains(".mp4")
                || out_str.contains(".webm")
                || out_str.contains(".png")
                || media_for_mail.read_dir().map(|mut it| it.next().is_some()).unwrap_or(false)
                    && out_str.contains("video");
            if !actual::should_notify_instance_event(mail_cfg, &round_status, inst_status, has_media) {
                continue;
            }
            let cfg_clone = mail_cfg.clone();
            let briefing_block = detail
                .as_ref()
                .and_then(|d| d.get("latest_briefing"))
                .and_then(actual::format_briefing_email_section);
            let subject = format!("[CF-Relay] {inst_name} · {round_status}");
            let mut body = format!(
                "实例名称：{inst_name} ({inst_id})\n\
                 本轮状态：{round_status}（实例状态：{inst_status}）\n\
                 摘要说明：{notice}\n\
                 输出摘要：{out_str}\n"
            );
            if let Some(ref block) = briefing_block {
                body.push('\n');
                body.push_str(block);
                body.push('\n');
            }
            body.push_str(&format!("\n远程运行台：{}\n", cfg_clone.public_url));
            tokio::task::spawn_blocking(move || {
                if let Err(err) = actual::send_smtp_email(&cfg_clone, &subject, &body) {
                    telemetry::record_failure(
                        None,
                        "B6",
                        CODE_PATH,
                        "B6",
                        "notify.smtp_failed",
                        err,
                    );
                }
            });
        }
    });

    if print_banner {
        eprintln!(
            "[CF-Relay headless] listening on http://{addr} | data={} | media={} | news_db={} | smtp={}",
            paths.data_dir.display(),
            paths.media_dir.display(),
            paths.news_db.display(),
            if smtp.is_some() { "enabled" } else { "disabled" }
        );
    }

    let state = Arc::new(DaemonState {
        cmd_tx,
        paths,
        card_dirs,
        smtp,
        started_epoch: actual::now_epoch_secs(),
        stop_flag: stop_flag.clone(),
    });

    let accept_state = state.clone();
    let accept_thread = thread::spawn(move || {
        while !accept_state.stop_flag.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _peer)) => {
                    if accept_state.stop_flag.load(Ordering::Acquire) {
                        break;
                    }
                    let _ = stream.set_nonblocking(false);
                    let st = accept_state.clone();
                    thread::spawn(move || handle_connection(stream, st));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(30));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    });

    let running = RunningHeadlessServer {
        addr,
        stop_flag,
        desk,
        dispatch_task,
        notify_task,
        accept_thread: Some(accept_thread),
    };
    Ok((addr, running))
}

fn dispatch_desktop_request(
    cmd_tx: &mpsc::UnboundedSender<DaemonCommand>,
    body: Value,
) -> Result<Value, Value> {
    let (reply_tx, reply_rx) = oneshot::channel();
    cmd_tx
        .send(DaemonCommand::DesktopRequest {
            body,
            reply: reply_tx,
        })
        .map_err(|_| json!({"code": "run.unavailable"}))?;
    reply_rx
        .blocking_recv()
        .map_err(|_| json!({"code": "run.unavailable"}))?
}

fn handle_connection(mut stream: std::net::TcpStream, state: Arc<DaemonState>) {
    let req = match actual::read_http_request(&mut stream) {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(msg) => {
            let _ = actual::write_json_response(&mut stream, 400, &json!({"error": msg}));
            return;
        }
    };

    // 1. 静态 R5 前端页面资源（复用现有 runtime.html / common.css / R5a / R5b）
    if req.method == "GET" && !req.path.starts_with("/api/") {
        let asset_key = if req.path == "/" { "/runtime.html" } else { req.path.as_str() };
        if let Some((ctype, body)) = embedded_web_asset(asset_key) {
            let _ = actual::write_http_response(
                &mut stream,
                200,
                "OK",
                ctype,
                body.as_bytes(),
                &[
                    ("Cache-Control", "no-store, no-cache, must-revalidate"),
                    ("Pragma", "no-cache"),
                ],
            );
            return;
        }
        let _ = actual::write_json_response(&mut stream, 404, &json!({"error": "not_found"}));
        return;
    }

    // 2. API 鉴权（若设置了 CF_WEB_TOKEN）
    if !actual::check_web_token(&req, state.paths.web_token.as_deref()) {
        let _ = actual::write_json_response(&mut stream, 401, &json!({"error": "unauthorized"}));
        return;
    }

    // 3. API 路由
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/health") => {
            let uptime = actual::now_epoch_secs().saturating_sub(state.started_epoch);
            let media = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let cat = dispatch_desktop_request(&state.cmd_tx, json!({"op": "catalog"}))
                .unwrap_or_else(|_| json!({}));
            let card_flows = actual::discover_card_flows(&state.card_dirs, &state.paths.data_dir);
            let mounted_extensions = actual::detect_mounted_extensions(
                cat["cards"].as_array().map(Vec::as_slice).unwrap_or(&[]),
                &state.paths.news_db,
                &card_flows,
            );
            let _ = actual::write_json_response(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "mode": "headless",
                    "uptime_secs": uptime,
                    "public_url": state.paths.public_url,
                    "smtp_enabled": state.smtp.is_some(),
                    "artifact_count": media["artifact_count"],
                    "media_count": media["count"],
                    "media_bytes": media["total_bytes"],
                    "disk": media["disk"],
                    "mounted_extensions": mounted_extensions,
                    "card_flows": card_flows,
                    "news_db": state.paths.news_db.to_string_lossy(),
                }),
            );
        }
        ("GET", "/api/flows") => {
            let card_flows = actual::discover_card_flows(&state.card_dirs, &state.paths.data_dir);
            let _ = actual::write_json_response(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "card_flows": card_flows,
                }),
            );
        }
        ("POST", "/api/desktop_request") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"code": "input.invalid"}),
                    );
                    return;
                }
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .cmd_tx
                .send(DaemonCommand::DesktopRequest {
                    body,
                    reply: reply_tx,
                })
                .is_err()
            {
                let _ = actual::write_json_response(
                    &mut stream,
                    503,
                    &json!({"code": "run.unavailable"}),
                );
                return;
            }
            match reply_rx.blocking_recv() {
                Ok(Ok(val)) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Ok(Err(api_err)) => {
                    let _ = actual::write_json_response(&mut stream, 400, &api_err);
                }
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        503,
                        &json!({"code": "run.unavailable"}),
                    );
                }
            }
        }
        ("GET", "/api/events") => {
            let _ = stream.set_read_timeout(None);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
            if actual::write_sse_headers(&mut stream).is_err() {
                return;
            }
            let (sse_tx, sse_rx) = std::sync::mpsc::sync_channel::<Value>(64);
            if state
                .cmd_tx
                .send(DaemonCommand::SubscribeSse { tx: sse_tx })
                .is_err()
            {
                return;
            }
            while !state.stop_flag.load(Ordering::Acquire) {
                match sse_rx.recv_timeout(Duration::from_secs(15)) {
                    Ok(ev) => {
                        if ev.is_null() {
                            continue;
                        }
                        if actual::write_sse_event(&mut stream, "relay:event", &ev).is_err() {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if std::io::Write::write_all(&mut stream, b": keepalive\n\n").is_err()
                            || std::io::Write::flush(&mut stream).is_err()
                        {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        }
        ("GET", "/api/index") => {
            // 面向 AI / Agent 的通用轻量化结构化 JSON 索引层：一跳获取全部已装载卡带、试跑、长期实例、通用产物血缘与按需挂载扩展
            let cat = dispatch_desktop_request(&state.cmd_tx, json!({"op": "catalog"})).unwrap_or_else(|_| json!({}));
            let insts = dispatch_desktop_request(&state.cmd_tx, json!({"op": "instance_list"})).unwrap_or_else(|_| json!({}));
            let fleet_ov = dispatch_desktop_request(&state.cmd_tx, json!({"op": "fleet_overview"})).unwrap_or_else(|_| json!({}));
            let media = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let cards_slice = cat["cards"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let card_flows = actual::discover_card_flows(&state.card_dirs, &state.paths.data_dir);
            let mounted_extensions = actual::detect_mounted_extensions(
                cards_slice,
                &state.paths.news_db,
                &card_flows,
            );

            let cards_idx: Vec<Value> = cards_slice
                .iter()
                .map(|c| {
                    let cid = c["id"].as_str().unwrap_or("");
                    let keys: Vec<Value> = c["inputs"]
                        .as_array()
                        .map(|xs| xs.iter().filter_map(|x| x.get("key").cloned()).collect())
                        .unwrap_or_default();
                    let ext_ids: Vec<Value> = mounted_extensions
                        .iter()
                        .filter(|e| {
                            e["card_ids"]
                                .as_array()
                                .is_some_and(|arr| arr.iter().any(|x| x.as_str() == Some(cid)))
                        })
                        .filter_map(|e| e.get("id").cloned())
                        .collect();
                    json!({
                        "id": c["id"],
                        "title": c["title"],
                        "input_keys": keys,
                        "extensions": ext_ids
                    })
                })
                .collect();
            let runs_idx: Vec<Value> = cat["runs"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .rev()
                        .take(10)
                        .map(|r| json!({"request_id": r["request_id"], "card_id": r["card_id"], "status": r["status"]}))
                        .collect()
                })
                .unwrap_or_default();
            let inst_idx: Vec<Value> = insts["instances"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .map(|i| {
                            json!({
                                "id": i["id"],
                                "name": i["name"],
                                "card_id": i["card_id"],
                                "status": i["status"],
                                "total_rounds": i["total_rounds"],
                                "last_round_status": i["last_round_status"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let artifacts_idx: Vec<Value> = media["artifacts"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .take(12)
                        .map(|e| {
                            json!({
                                "id": e["episode_id"],
                                "card_id": e["card_id"],
                                "title": e["episode_title"],
                                "created_at": e["created_at"],
                                "duration_sec": e["duration_sec"],
                                "inputs_used": e["inputs_used"],
                                "files": e["files"],
                                "source_count": e["sources_used"].as_array().map(|a| a.len()).unwrap_or(0),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let mut mounted_data = serde_json::Map::new();
            let mut news_summary = Value::Null;
            if !mounted_extensions.is_empty() || state.paths.news_db.is_file() {
                let news = actual::run_news_bridge(&json!({
                    "action": "query",
                    "db_path": state.paths.news_db.to_string_lossy(),
                    "limit": 10,
                    "sort": "heat"
                }))
                .unwrap_or_else(|_| json!({"ok": false}));
                let top_items: Vec<Value> = news["items"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .take(8)
                            .map(|n| {
                                json!({
                                    "id": n["id"],
                                    "cluster_id": n["cluster_id"],
                                    "title": n["zh_title"].as_str().filter(|s| !s.is_empty()).unwrap_or(n["title"].as_str().unwrap_or("")),
                                    "source": n["source"],
                                    "origin_type": n["primary_source_type"],
                                    "heat_score": n["heat_score"],
                                    "flag": n["editorial_flag"],
                                    "quotes_count": n["quotes"].as_array().map(|a| a.len()).unwrap_or(0),
                                    "assets_count": n["assets"].as_array().map(|a| a.len()).unwrap_or(0),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let summary_obj = json!({
                    "total": news["total"],
                    "clusters_total": news["clusters_total"],
                    "quotes_total": news["quotes_total"],
                    "assets_total": news["assets_total"],
                    "facets": news["facets"],
                    "top_items": top_items,
                });
                if !mounted_extensions.is_empty() {
                    mounted_data.insert("cartridge-datastore".into(), summary_obj.clone());
                }
                news_summary = summary_obj;
            }

            let fleet_alerts: Vec<Value> = fleet_ov["fleet"]["instances"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter(|i| {
                            i["has_active_briefing"].as_bool() == Some(true)
                                || i["status"].as_str() == Some("needs_attention")
                                || i["missed_pending_count"].as_u64().unwrap_or(0) > 0
                        })
                        .map(|i| {
                            json!({
                                "instance_id": i["id"],
                                "instance_name": i["name"],
                                "status": i["status"],
                                "missed_pending_count": i["missed_pending_count"],
                                "briefing_severity": i["briefing_severity"],
                                "briefing_summary": i["briefing_summary"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let index_payload = json!({
                "schema": "relay.console-index/1",
                "public_url": state.paths.public_url,
                "cards": cards_idx,
                "recent_runs": runs_idx,
                "instances": inst_idx,
                "fleet_summary": fleet_ov["summary"],
                "fleet_alerts": fleet_alerts,
                "usage": fleet_ov["usage"],
                "releases": fleet_ov["releases"],
                "artifacts_vault": {
                    "artifact_count": media["artifact_count"],
                    "raw_file_count": media["count"],
                    "artifacts": artifacts_idx,
                },
                "media_vault": {
                    "episode_count": media["episode_count"],
                    "raw_file_count": media["count"],
                    "episodes": artifacts_idx,
                },
                "mounted_extensions": mounted_extensions,
                "mounted_data": mounted_data,
                "card_flows": card_flows,
                "news_vault": news_summary,
                "drilldown": {
                    "run_detail": "POST /api/desktop_request {op:'read', card_id, request_id}",
                    "instance_detail": "POST /api/desktop_request {op:'instance_detail', instance_id}",
                    "fleet_overview": "POST /api/desktop_request {op:'fleet_overview'}",
                    "fleet_ask": "POST /api/desktop_request {op:'fleet_ask', message}",
                    "artifacts_list": "GET /api/media",
                    "flows": "GET /api/flows",
                    "usage": "GET /api/usage",
                    "budget_update": "POST /api/budget",
                    "releases": "GET /api/releases",
                    "hot_reload": "POST /api/hot-reload",
                    "rollback": "POST /api/rollback {card_id, target_rev?, reason?}",
                    "deploy_release": "POST /api/deploy-release {card_id, files:[{path,text|base64}], view?, note?}",
                    "vault_state": "GET|POST /api/vault/{card_id}/{vault_id}/state",
                    "datastore_query": "GET /api/news?q=&flag=&origin_type=&evidence=&source=&sort=heat|latest|quotes|assets|mentions",
                }
            });
            let _ = actual::write_json_response(&mut stream, 200, &index_payload);
        }
        ("GET", "/api/usage") => {
            match dispatch_desktop_request(&state.cmd_tx, json!({"op": "usage_overview"})) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/budget") => {
            let mut body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"code": "input.invalid"}));
                    return;
                }
            };
            if let Some(m) = body.as_object_mut() {
                m.insert("op".into(), json!("budget_update"));
            }
            match dispatch_desktop_request(&state.cmd_tx, body) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("GET", "/api/releases") => {
            let card_id = req.query.get("card_id").cloned();
            let payload = match card_id {
                Some(cid) if !cid.is_empty() => json!({"op": "card_releases_list", "card_id": cid}),
                _ => json!({"op": "card_releases_list"}),
            };
            match dispatch_desktop_request(&state.cmd_tx, payload) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/hot-reload") => {
            match dispatch_desktop_request(&state.cmd_tx, json!({"op": "card_hot_reload"})) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/rollback") => {
            let mut body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"code": "input.invalid"}));
                    return;
                }
            };
            if let Some(m) = body.as_object_mut() {
                m.insert("op".into(), json!("card_rollback_release"));
            }
            match dispatch_desktop_request(&state.cmd_tx, body) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/deploy-release") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "无效 JSON"}));
                    return;
                }
            };
            let Some(card_id) = body["card_id"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned) else {
                let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "缺少 card_id"}));
                return;
            };
            let Some(files_arr) = body["files"].as_array() else {
                let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "缺少 files 数组"}));
                return;
            };
            let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(files_arr.len());
            for item in files_arr {
                let Some(rel) = item["path"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "files 项缺少 path"}));
                    return;
                };
                let bytes = if let Some(b64) = item["base64"].as_str() {
                    match actual::decode_base64_std(b64) {
                        Ok(b) => b,
                        Err(e) => {
                            let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": format!("文件 {rel} base64 解码失败：{e}")}));
                            return;
                        }
                    }
                } else if let Some(text) = item["text"].as_str() {
                    text.as_bytes().to_vec()
                } else {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": format!("文件 {rel} 缺少 text 或 base64")}));
                    return;
                };
                files.push((rel.to_owned(), bytes));
            }
            let view = body.get("view").filter(|v| v.is_object()).cloned();
            let note = body["note"].as_str().map(str::to_owned);
            let activate_if_idle = body["activate_if_idle"].as_bool().unwrap_or(true);
            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .cmd_tx
                .send(DaemonCommand::DeployRelease {
                    card_id,
                    files,
                    view,
                    note,
                    activate_if_idle,
                    reply: reply_tx,
                })
                .is_err()
            {
                let _ = actual::write_json_response(&mut stream, 503, &json!({"ok": false, "error": "run.unavailable"}));
                return;
            }
            match reply_rx.blocking_recv() {
                Ok(Ok(val)) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Ok(Err(msg)) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": msg}));
                }
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 503, &json!({"ok": false, "error": "run.unavailable"}));
                }
            }
        }
        ("GET", "/api/media") => {
            let payload = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let _ = actual::write_json_response(&mut stream, 200, &payload);
        }
        ("GET", p) if p.starts_with("/api/media/file/") => {
            let rel = p.trim_start_matches("/api/media/file/");
            match actual::resolve_safe_media_file(&state.paths.media_dir, rel, &|s| {
                safe_fs::is_safe_relative_path(s, false, false, Some(240))
            }) {
                Ok(file_path) => {
                    let range = req.headers.get("range").map(String::as_str);
                    let dl = req.query.get("download").is_some_and(|v| v == "1" || v == "true");
                    let _ = actual::stream_file_response(&mut stream, &file_path, range, dl);
                }
                Err(msg) => {
                    let _ = actual::write_json_response(&mut stream, 404, &json!({"error": msg}));
                }
            }
        }
        ("GET", p) if p.starts_with("/api/vault/") => {
            handle_vault_get(&mut stream, &req, p, &state);
        }
        ("POST", p) if p.starts_with("/api/vault/") => {
            handle_vault_post(&mut stream, &req, p, &state);
        }
        ("GET", p) if p.starts_with("/api/evidence/file/") => {
            let rel = p.trim_start_matches("/api/evidence/file/");
            match actual::resolve_safe_media_file(&state.paths.evidence_dir, rel, &|s| {
                safe_fs::is_safe_relative_path(s, false, false, Some(240))
            }) {
                Ok(file_path) => {
                    let range = req.headers.get("range").map(String::as_str);
                    let _ = actual::stream_file_response(&mut stream, &file_path, range, false);
                }
                Err(msg) => {
                    let _ = actual::write_json_response(&mut stream, 404, &json!({"error": msg}));
                }
            }
        }
        ("GET", "/api/news") => {
            let req_json = json!({
                "action": "query",
                "db_path": state.paths.news_db.to_string_lossy(),
                "q": req.query.get("q").cloned().unwrap_or_default(),
                "source": req.query.get("source").cloned().unwrap_or_default(),
                "flag": req.query.get("flag").cloned().unwrap_or_default(),
                "origin_type": req.query.get("origin_type").cloned().unwrap_or_default(),
                "evidence": req.query.get("evidence").cloned().unwrap_or_default(),
                "used": req.query.get("used").cloned().unwrap_or_default(),
                "sort": req.query.get("sort").cloned().unwrap_or_else(|| "heat".into()),
                "unused_only": req.query.get("unused").is_some_and(|v| v == "1" || v == "true"),
                "limit": req.query.get("limit").and_then(|v| v.parse::<u32>().ok()).unwrap_or(80),
            });
            match actual::run_news_bridge(&req_json) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        500,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        ("POST", "/api/news/flag") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"ok": false, "error": "无效 JSON"}),
                    );
                    return;
                }
            };
            let req_json = json!({
                "action": "flag",
                "db_path": state.paths.news_db.to_string_lossy(),
                "id": body["id"],
                "flag": body["flag"],
            });
            match actual::run_news_bridge(&req_json) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        ("POST", "/api/notify/test") => {
            let Some(ref cfg) = state.smtp else {
                let _ = actual::write_json_response(
                    &mut stream,
                    400,
                    &json!({"ok": false, "error": "未配置 CF_SMTP_USER / CF_SMTP_PASS，无法发送测试邮件"}),
                );
                return;
            };
            let body = format!(
                "这是来自 CF-Relay 无头运行台的 QQ 邮箱连通测试。\n远程运行台地址：{}\n",
                cfg.public_url
            );
            match actual::send_smtp_email(cfg, "[CF-Relay] QQ 邮箱通知测试成功", &body) {
                Ok(()) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        200,
                        &json!({"ok": true, "to": cfg.to}),
                    );
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        500,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        _ => {
            let _ = actual::write_json_response(&mut stream, 404, &json!({"error": "not_found"}));
        }
    }
}

fn parse_vault_route(path: &str) -> Option<(&str, &str, &str)> {
    let trimmed = path.strip_prefix("/api/vault/")?;
    let mut parts = trimmed.splitn(3, '/');
    let card_id = parts.next()?.trim();
    let vault_id = parts.next()?.trim();
    let rest = parts.next()?.trim();
    if card_id.is_empty() || vault_id.is_empty() || rest.is_empty() {
        return None;
    }
    Some((card_id, vault_id, rest))
}

fn handle_vault_get(
    stream: &mut std::net::TcpStream,
    req: &actual::HttpRequest,
    path: &str,
    state: &DaemonState,
) {
    let Some((card_id, vault_id, rest)) = parse_vault_route(path) else {
        let _ = actual::write_json_response(stream, 404, &json!({"error": "vault_route_invalid"}));
        return;
    };

    if rest == "state" {
        if let Err(msg) = actual::find_declared_workbench_vault(&state.card_dirs, card_id, vault_id) {
            let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": msg}));
            return;
        }
        match actual::read_vault_state(&state.paths.data_dir, card_id, vault_id) {
            Ok(doc) => {
                let summary = actual::summarize_vault_state(&doc);
                let _ = actual::write_json_response(
                    stream,
                    200,
                    &json!({"ok": true, "state": doc, "summary": summary}),
                );
            }
            Err(msg) => {
                let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": msg}));
            }
        }
        return;
    }

    if let Some(font_key) = rest.strip_prefix("fonts/") {
        if let Err(msg) = actual::find_declared_workbench_vault(&state.card_dirs, card_id, vault_id) {
            let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
            return;
        }
        match actual::resolve_system_font(font_key) {
            Some(font_path) => {
                let range = req.headers.get("range").map(String::as_str);
                let _ = actual::stream_file_response_ext(
                    stream,
                    &font_path,
                    range,
                    false,
                    false,
                    &[("Cache-Control", "public, max-age=86400")],
                );
            }
            None => {
                let _ = actual::write_json_response(stream, 404, &json!({"error": "font_not_found"}));
            }
        }
        return;
    }

    if let Some(data_rel) = rest.strip_prefix("data/") {
        match actual::resolve_vault_data_file(
            &state.card_dirs,
            &state.paths.data_dir,
            card_id,
            vault_id,
            data_rel,
            &|s| safe_fs::is_safe_relative_path(s, false, false, Some(240)),
        ) {
            Ok(file_path) => {
                let range = req.headers.get("range").map(String::as_str);
                let _ = actual::stream_file_response_ext(stream, &file_path, range, false, true, &[]);
            }
            Err(msg) => {
                let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
            }
        }
        return;
    }

    let asset_rel = rest.strip_prefix("assets/").unwrap_or(rest);
    match actual::resolve_vault_asset(&state.card_dirs, card_id, vault_id, asset_rel, &|s| {
        safe_fs::is_safe_relative_path(s, false, false, Some(240))
    }) {
        Ok(file_path) => {
            let range = req.headers.get("range").map(String::as_str);
            let cookie_header = state
                .paths
                .web_token
                .as_deref()
                .filter(|s| !s.is_empty())
                .and_then(|tok| {
                    let is_html = file_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("html"));
                    (is_html && req.query.get("token").is_some_and(|v| v == tok))
                        .then(|| format!("cf_token={tok}; Path=/api/vault/; HttpOnly; SameSite=Strict"))
                });
            let mut extra: Vec<(&str, &str)> = Vec::new();
            if let Some(ref ch) = cookie_header {
                extra.push(("Set-Cookie", ch.as_str()));
            }
            let _ = actual::stream_file_response_ext(stream, &file_path, range, false, true, &extra);
        }
        Err(msg) => {
            let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
        }
    }
}

fn handle_vault_post(
    stream: &mut std::net::TcpStream,
    req: &actual::HttpRequest,
    path: &str,
    state: &DaemonState,
) {
    let Some((card_id, vault_id, rest)) = parse_vault_route(path) else {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": "vault_route_invalid"}));
        return;
    };
    if rest != "state" {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": "not_found"}));
        return;
    }
    if let Err(msg) = actual::find_declared_workbench_vault(&state.card_dirs, card_id, vault_id) {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": msg}));
        return;
    }
    let body: Value = match serde_json::from_slice(&req.body) {
        Ok(v) => v,
        Err(_) => {
            let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": "无效 JSON"}));
            return;
        }
    };
    match actual::write_vault_state(&state.paths.data_dir, card_id, vault_id, &body) {
        Ok(doc) => {
            let summary = actual::summarize_vault_state(&doc);
            let _ = actual::write_json_response(
                stream,
                200,
                &json!({"ok": true, "state": doc, "summary": summary}),
            );
        }
        Err(msg) => {
            let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": msg}));
        }
    }
}

/// 纯命令行 `ctl` 客户端入口：零锁冲突操作后台正在运行的 `serve-runtime` 实例。
pub fn run_ctl_cli(base_url: &str, args: &[String], as_json: bool) -> Result<String, String> {
    let token = std::env::var("CF_WEB_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let tok_ref = token.as_deref();

    let (status, val) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["health"] => actual::http_client_json(base_url, "GET", "/api/health", None, tok_ref)?,
        ["ls"] | ["list"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_list"})),
            tok_ref,
        )?,
        ["detail", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_detail", "instance_id": id})),
            tok_ref,
        )?,
        ["wake", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_wake", "instance_id": id, "reason": "cli_wake"})),
            tok_ref,
        )?,
        ["pause", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_toggle", "instance_id": id, "action": "pause"})),
            tok_ref,
        )?,
        ["resume", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_toggle", "instance_id": id, "action": "resume"})),
            tok_ref,
        )?,
        ["catchup", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_resolve_missed", "instance_id": id, "decision": "catch_up_once"})),
            tok_ref,
        )?,
        ["skip", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_resolve_missed", "instance_id": id, "decision": "skip_to_next"})),
            tok_ref,
        )?,
        ["ask", id, rest @ ..] if !rest.is_empty() => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "steward_ask", "instance_id": id, "message": rest.join(" ")})),
            tok_ref,
        )?,
        ["fleet-status"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "fleet_overview"})),
            tok_ref,
        )?,
        ["fleet", rest @ ..] if !rest.is_empty() => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "fleet_ask", "message": rest.join(" ")})),
            tok_ref,
        )?,
        ["schedule", id, "manual"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "manual", "interval_secs": null})),
            tok_ref,
        )?,
        ["schedule", id, "interval", secs_str] => {
            let secs: u64 = secs_str
                .parse()
                .map_err(|_| format!("非法间隔秒数 `{secs_str}`"))?;
            actual::http_client_json(
                base_url,
                "POST",
                "/api/desktop_request",
                Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "interval", "interval_secs": secs})),
                tok_ref,
            )?
        }
        ["logs", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_detail", "instance_id": id})),
            tok_ref,
        )?,
        ["media"] => actual::http_client_json(base_url, "GET", "/api/media", None, tok_ref)?,
        ["news", rest @ ..] => {
            let q = rest.join(" ");
            let path = if q.is_empty() {
                "/api/news?limit=25".to_owned()
            } else {
                let encoded: String = q
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                            (b as char).to_string()
                        } else {
                            format!("%{b:02X}")
                        }
                    })
                    .collect();
                format!("/api/news?limit=25&q={encoded}")
            };
            actual::http_client_json(base_url, "GET", &path, None, tok_ref)?
        }
        ["usage"] => actual::http_client_json(base_url, "GET", "/api/usage", None, tok_ref)?,
        ["releases"] => actual::http_client_json(base_url, "GET", "/api/releases", None, tok_ref)?,
        ["releases", card_id] => actual::http_client_json(
            base_url,
            "GET",
            &format!("/api/releases?card_id={card_id}"),
            None,
            tok_ref,
        )?,
        ["reload"] => {
            actual::http_client_json(base_url, "POST", "/api/hot-reload", Some(&json!({})), tok_ref)?
        }
        ["rollback", card_id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/rollback",
            Some(&json!({"card_id": card_id})),
            tok_ref,
        )?,
        ["rollback", card_id, rev_id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/rollback",
            Some(&json!({"card_id": card_id, "target_rev": rev_id})),
            tok_ref,
        )?,
        ["notify-test"] => {
            actual::http_client_json(base_url, "POST", "/api/notify/test", Some(&json!({})), tok_ref)?
        }
        _ => {
            return Err("用法：ctl [--url http://127.0.0.1:18420] [--json] <health|ls|detail <id>|wake <id>|pause <id>|resume <id>|catchup <id>|skip <id>|schedule <id> <manual|interval <secs>>|ask <id> <消息>|fleet-status|fleet <消息>|usage|releases [card_id]|reload|rollback <card_id> [rev_id]|logs <id>|media|news [关键词]|notify-test>".into());
        }
    };

    if status >= 400 {
        return Err(format!("请求失败（HTTP {status}）：{val}"));
    }
    if as_json {
        return serde_json::to_string_pretty(&val).map_err(|e| e.to_string());
    }
    match args.first().map(String::as_str) {
        Some("ls" | "list") => Ok(actual::format_instances_table(&val)),
        Some("usage") => Ok(actual::format_usage_summary_text(&val)),
        Some("releases") => Ok(actual::format_releases_table(&val)),
        Some("logs") => {
            let mut out = Vec::new();
            if let Some(logs) = val["logs"].as_array() {
                for l in logs {
                    out.push(format!(
                        "[{}] ({}) {}",
                        l["timestamp_epoch"],
                        l["kind"].as_str().unwrap_or(""),
                        l["message"].as_str().unwrap_or("")
                    ));
                }
            }
            if out.is_empty() {
                Ok("（暂无日志）".into())
            } else {
                Ok(out.join("\n"))
            }
        }
        _ => serde_json::to_string_pretty(&val).map_err(|e| e.to_string()),
    }
}

pub fn check_news_db_path(path: &Path) -> bool {
    path.is_file()
}
