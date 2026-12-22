//! B6 无头运行服务与通知 · 连接入口：
//! 装配 R5(ClientDesk) + B4(安全路径) + B5(失败诊断)，提供零新增依赖的本机 HTTP/SSE 无头守护服务、
//! 现有 R5 运行台 Web 托管、成片库流式播放、SQLite 专属新闻库接口、QQ 邮箱 SMTPS 通知与纯命令行 ctl 客户端。

#[path = "../code/impl.rs"]
mod actual;
mod ctl_cli;
mod http_handler;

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


pub use ctl_cli::run_ctl_cli;
use http_handler::handle_connection;

pub fn check_news_db_path(path: &Path) -> bool {
    path.is_file()
}
