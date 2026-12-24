//! 极薄 Tauri 2 双桌面壳层：
//! - 100% 复用 cartridgeflow-relay 核心后端（AuthorDesk / ClientDesk）
//! - 原生 cfmedia:// 本地媒体协议（支持 HTTP Range 206 流式播放 MP4 短剧与图片）
//! - 零黑框单实例保护与 Windows 11 深/浅原生标题栏同步

pub mod win_shell;

#[cfg(all(feature = "author", feature = "runtime"))]
compile_error!("select at most one Tauri desktop role feature: --features author or --features runtime");

#[cfg(not(any(feature = "author", feature = "runtime", feature = "web-dev")))]
compile_error!("select a feature: --features author, --features runtime, or --features web-dev");

#[cfg(any(feature = "author", feature = "runtime"))]
mod tauri_app {
use super::win_shell;
use cartridgeflow_relay::ApiError;
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
use tauri::{Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};

#[cfg(feature = "author")]
use cartridgeflow_relay::author_desk::{AuthorDesk as Desk, WINDOW_LABEL as ROLE};
#[cfg(all(feature = "runtime", not(feature = "author")))]
use cartridgeflow_relay::client_desk::{ClientDesk as Desk, WINDOW_LABEL as ROLE};

#[cfg(feature = "author")]
const WINDOW_TITLE: &str = "CartridgeFlow · 作者设计台";
#[cfg(all(feature = "runtime", not(feature = "author")))]
const WINDOW_TITLE: &str = "CartridgeFlow · 客户运行台";

#[cfg(feature = "author")]
const SINGLE_MUTEX: &str = "Local\\CartridgeFlow.Tauri.AuthorDesk.SingleInstance";
#[cfg(all(feature = "runtime", not(feature = "author")))]
const SINGLE_MUTEX: &str = "Local\\CartridgeFlow.Tauri.RuntimeDesk.SingleInstance";

// 0 = 前端尚未同步（按默认深色）；1 = 深色；2 = 浅色
static TITLEBAR_THEME: AtomicU8 = AtomicU8::new(0);

#[tauri::command]
async fn desktop_request(
    window: WebviewWindow,
    desk: State<'_, Arc<Desk>>,
    request: Value,
) -> Result<Value, ApiError> {
    desk.handle_request(window.label(), request).await
}

#[tauri::command]
fn sync_window_theme(window: WebviewWindow, dark: bool) {
    TITLEBAR_THEME.store(if dark { 1 } else { 2 }, Ordering::Release);
    let _ = window.set_theme(Some(if dark {
        tauri::Theme::Dark
    } else {
        tauri::Theme::Light
    }));
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        win_shell::sync_hwnd_dark_titlebar(hwnd.0 as isize, dark);
        return;
    }
    win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark);
}

#[tauri::command]
fn open_external_path(path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("路径为空".into());
    }
    win_shell::open_path_in_os(Path::new(trimmed))
}

fn is_forbidden_secret_file(path: &Path) -> bool {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if fname.is_empty() {
        return true;
    }
    fname == ".env"
        || fname.ends_with(".env")
        || fname.starts_with(".env.")
        || fname == "local.env"
        || fname == "bindings.json"
        || fname == "secrets.json"
        || fname.ends_with(".pem")
        || fname.ends_with(".key")
        || fname.ends_with("_ed25519")
        || fname.ends_with("_ed25519.pub")
        || fname.contains("id_ed25519")
}

#[cfg(all(feature = "runtime", not(feature = "author")))]
fn is_forbidden_runtime_source_file(path: &Path) -> bool {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(fname.as_str(), "card.json" | "manifest.json")
}

#[tauri::command]
fn read_local_text_file(path: String) -> Result<String, String> {
    let p = PathBuf::from(path.trim());
    if !p.is_file() {
        return Err("目标文件不存在".into());
    }
    let canon = p.canonicalize().map_err(|_| "目标文件不存在".to_owned())?;
    if is_forbidden_secret_file(&p) || is_forbidden_secret_file(&canon) {
        return Err("安全策略拒绝读取敏感凭证文件".into());
    }
    #[cfg(all(feature = "runtime", not(feature = "author")))]
    if is_forbidden_runtime_source_file(&p) || is_forbidden_runtime_source_file(&canon) {
        return Err("运行台隔离策略禁止读取卡带定义文件".into());
    }
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    #[cfg(feature = "author")]
    let allowed_ext = matches!(
        ext.as_str(),
        "md" | "txt" | "json" | "jsonl" | "srt" | "vtt" | "csv" | "yaml" | "yml" | "toml" | "log" | "py" | "rs" | "ts" | "tsx"
    );
    #[cfg(all(feature = "runtime", not(feature = "author")))]
    let allowed_ext = matches!(
        ext.as_str(),
        "md" | "txt" | "json" | "jsonl" | "srt" | "vtt" | "csv" | "yaml" | "yml" | "toml" | "log"
    );
    if !allowed_ext {
        return Err("不支持的文本文件类型".into());
    }
    let meta = std::fs::metadata(&canon).map_err(|e| e.to_string())?;
    if meta.len() > 4 * 1024 * 1024 {
        return Err("文件超过 4MB 预览上限".into());
    }
    std::fs::read_to_string(&canon).map_err(|e| e.to_string())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn media_mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "m4a" => Some("audio/mp4"),
        "srt" | "vtt" => Some("text/plain; charset=utf-8"),
        _ => None,
    }
}

fn handle_cfmedia_request(
    req: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let bad = |code: u16, msg: &str| {
        tauri::http::Response::builder()
            .status(code)
            .header("Content-Type", "text/plain; charset=utf-8")
            .header("Access-Control-Allow-Origin", "*")
            .body(msg.as_bytes().to_vec())
            .unwrap_or_else(|_| tauri::http::Response::new(msg.as_bytes().to_vec()))
    };

    let query = req.uri().query().unwrap_or("");
    let raw_path = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("path="))
        .map(percent_decode)
        .unwrap_or_default();
    if raw_path.is_empty() {
        return bad(400, "missing path");
    }

    let file_path = PathBuf::from(&raw_path);
    if !file_path.is_file() {
        return bad(404, "file not found");
    }
    let canon = file_path.canonicalize().unwrap_or_else(|_| file_path.clone());
    if is_forbidden_secret_file(&file_path) || is_forbidden_secret_file(&canon) {
        return bad(403, "forbidden file");
    }
    let ext = canon
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let Some(mime) = media_mime_for_ext(&ext) else {
        return bad(403, "unsupported media type");
    };

    let Ok(mut file) = File::open(&canon) else {
        return bad(500, "open failed");
    };
    let Ok(meta) = file.metadata() else {
        return bad(500, "stat failed");
    };
    let total = meta.len();

    if let Some(range_hdr) = req.headers().get("range").and_then(|v| v.to_str().ok()) {
        if let Some(spec) = range_hdr.strip_prefix("bytes=") {
            let mut parts = spec.split('-');
            let start = parts
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            let mut end = parts
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or_else(|| total.saturating_sub(1));
            if start >= total {
                return bad(416, "range not satisfiable");
            }
            if end >= total {
                end = total.saturating_sub(1);
            }
            // 单次分片上限 4MB，保证大 MP4 拖动秒开且内存占用极低
            let max_chunk: u64 = 4 * 1024 * 1024;
            if end.saturating_sub(start) + 1 > max_chunk {
                end = start + max_chunk - 1;
            }
            let len = (end - start + 1) as usize;
            let mut buf = vec![0u8; len];
            if file.seek(SeekFrom::Start(start)).is_err() || file.read_exact(&mut buf).is_err() {
                return bad(500, "read range failed");
            }
            return tauri::http::Response::builder()
                .status(206)
                .header("Content-Type", mime)
                .header("Accept-Ranges", "bytes")
                .header("Content-Range", format!("bytes {start}-{end}/{total}"))
                .header("Content-Length", len.to_string())
                .header("Access-Control-Allow-Origin", "*")
                .body(buf)
                .unwrap_or_else(|_| bad(500, "response build failed"));
        }
    }

    const MAX_NON_RANGE_BYTES: u64 = 32 * 1024 * 1024;
    if total > MAX_NON_RANGE_BYTES {
        return tauri::http::Response::builder()
            .status(413)
            .header("Content-Type", "text/plain; charset=utf-8")
            .header("Accept-Ranges", "bytes")
            .header("Access-Control-Allow-Origin", "*")
            .body(b"file exceeds 32 MiB; please use HTTP Range request".to_vec())
            .unwrap_or_else(|_| bad(413, "file exceeds 32 MiB; please use HTTP Range request"));
    }

    let mut buf = Vec::with_capacity(total as usize);
    if file.take(MAX_NON_RANGE_BYTES).read_to_end(&mut buf).is_err() {
        return bad(500, "read failed");
    }
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", buf.len().to_string())
        .header("Cache-Control", "public, max-age=60")
        .header("Access-Control-Allow-Origin", "*")
        .body(buf)
        .unwrap_or_else(|_| bad(500, "response build failed"))
}

fn load_env_file_if_exists(env_file: &Path) {
    let Ok(content) = std::fs::read_to_string(env_file) else {
        return;
    };
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim().trim_matches('"').trim_matches('\'');
        if !key.is_empty() && !val.is_empty() && std::env::var_os(key).is_none() {
            // SAFETY: 进程启动最早期主线程单线程执行，早于任何后台线程。
            unsafe { std::env::set_var(key, val) };
        }
    }
}

fn load_local_env_beside_exe() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            load_env_file_if_exists(&dir.join("local.env"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        load_env_file_if_exists(&PathBuf::from(local).join("CartridgeFlow").join("local.env"));
    }
}

fn default_workspace_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        return local.join("CartridgeFlow").join("workspace").join(format!("{ROLE}-desk"));
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        return home.join(".cartridgeflow").join("workspace").join(format!("{ROLE}-desk"));
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("workspace").join(format!("{ROLE}-desk"))))
        .unwrap_or_else(|| PathBuf::from(format!("workspace-{ROLE}")))
}

fn bootstrap_default_config() -> Result<PathBuf, String> {
    let base = default_workspace_dir();
    let cards_root = base.join("cards");
    let runs_root = base.join("runs");
    std::fs::create_dir_all(&cards_root)
        .map_err(|e| format!("无法创建卡带目录（{}）：{e}", cards_root.display()))?;
    std::fs::create_dir_all(&runs_root)
        .map_err(|e| format!("无法创建运行记录目录（{}）：{e}", runs_root.display()))?;
    let cfg_path = base.join(format!("{ROLE}.json"));
    if !cfg_path.is_file() {
        let doc = serde_json::json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root.canonicalize().unwrap_or(cards_root).to_string_lossy().trim_start_matches(r"\\?\"),
            "runs_root": runs_root.canonicalize().unwrap_or(runs_root).to_string_lossy().trim_start_matches(r"\\?\"),
            "bindings": serde_json::Value::Null,
            "cards": []
        });
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        std::fs::write(&cfg_path, text)
            .map_err(|e| format!("无法写入默认配置（{}）：{e}", cfg_path.display()))?;
    }
    Ok(cfg_path.canonicalize().unwrap_or(cfg_path))
}

fn resolve_or_bootstrap_config() -> Result<PathBuf, String> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            let Some(next) = args.next() else {
                return Err(format!("--config 参数缺少 {ROLE}.json 文件路径。"));
            };
            let path = PathBuf::from(next);
            if path.is_file() {
                return Ok(path.canonicalize().unwrap_or(path));
            }
            return Err(format!(
                "指定的配置文件不存在：{}。\n请确认路径是否正确，或去掉 --config 使用默认工作区。",
                path.display()
            ));
        }
    }
    let env_key = if ROLE == "author" {
        "RELAY_AUTHOR_CONFIG"
    } else {
        "RELAY_RUNTIME_CONFIG"
    };
    if let Some(env_p) = std::env::var_os(env_key).map(PathBuf::from) {
        if env_p.is_file() {
            return Ok(env_p.canonicalize().unwrap_or(env_p));
        }
        return Err(format!(
            "环境变量 {env_key} 指向的配置文件不存在：{}。",
            env_p.display()
        ));
    }
    let filename = format!("{ROLE}.json");
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(&filename));
            candidates.push(dir.join("workspace").join(&filename));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("target").join(format!("live-{ROLE}")).join(&filename));
    }
    candidates.push(default_workspace_dir().join(&filename));
    for cand in candidates {
        if cand.is_file() {
            return Ok(cand.canonicalize().unwrap_or(cand));
        }
    }
    // 首次双击启动零配置：自动在用户可写目录创建干净空白工作区
    bootstrap_default_config()
}

fn format_startup_error(path: &Path, err: &str) -> String {
    let lower = err.to_ascii_lowercase();
    let is_perm = err.contains("拒绝访问")
        || lower.contains("permission denied")
        || lower.contains("os error 5")
        || lower.contains("errno 13");
    let hint = if is_perm {
        format!(
            "\n\n提示：当前目录或文件没有写入权限（常见于共享临时目录或受限目录）。\n\
             请将工作区放到可写目录，并用 --config <新路径\\{ROLE}.json> 启动。"
        )
    } else {
        String::new()
    };
    let display_path = path.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    format!("启动后端服务失败：\n\n{err}\n\n配置文件：{display_path}{hint}")
}

fn close(app: &tauri::AppHandle, phase: &Arc<AtomicU8>) {
    if phase
        .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let desk = app.state::<Arc<Desk>>().inner().clone();
    let app = app.clone();
    let phase = phase.clone();
    tauri::async_runtime::spawn(async move {
        let cleanup = tauri::async_runtime::spawn(async move { desk.shutdown().await });
        let clean = matches!(
            tokio::time::timeout(Duration::from_secs(8), cleanup).await,
            Ok(Ok(true))
        );
        phase.store(if clean { 2 } else { 3 }, Ordering::Release);
        app.exit(i32::from(!clean));
    });
}

pub fn run() -> u8 {
    load_local_env_beside_exe();

    let _single_guard = match win_shell::acquire_single_instance(SINGLE_MUTEX, WINDOW_TITLE) {
        Some(g) => g,
        None => return 0,
    };

    let path = match resolve_or_bootstrap_config() {
        Ok(p) => p,
        Err(msg) => {
            win_shell::show_error_dialog(WINDOW_TITLE, &msg);
            return 1;
        }
    };

    let desk = match Desk::open(&path) {
        Ok(d) => Arc::new(d),
        Err(err) => {
            win_shell::show_error_dialog(WINDOW_TITLE, &format_startup_error(&path, &err));
            return 1;
        }
    };

    let sched_desk = desk.clone();
    let mut events_rx = desk.subscribe_events();
    #[cfg(feature = "author")]
    let mut agent_events_rx = desk.subscribe_agent_events();
    let phase = Arc::new(AtomicU8::new(0));
    let finished = phase.clone();

    let app = tauri::Builder::default()
        .register_uri_scheme_protocol("cfmedia", |_ctx, req| handle_cfmedia_request(req))
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("local-navigation")
                .on_navigation(|window, url| {
                    if window.label() != ROLE {
                        return false;
                    }
                    let u = url.as_str();
                    if u == "about:blank" {
                        return true;
                    }
                    matches!(url.scheme(), "http" | "https" | "tauri")
                        && matches!(url.host_str(), Some("tauri.localhost" | "localhost" | "127.0.0.1"))
                })
                .build(),
        )
        .manage(desk)
        .invoke_handler(tauri::generate_handler![
            desktop_request,
            sync_window_theme,
            open_external_path,
            read_local_text_file
        ])
        .setup(move |app| {
            // 原生标题栏同步（尊重前端实际深/浅主题，不覆盖前端已同步状态）
            let initial_dark = TITLEBAR_THEME.load(Ordering::Acquire) != 2;
            win_shell::sync_window_dark_titlebar(WINDOW_TITLE, initial_dark);
            std::thread::spawn(|| {
                for ms in [120u64, 400, 900] {
                    std::thread::sleep(Duration::from_millis(ms));
                    let dark = TITLEBAR_THEME.load(Ordering::Acquire) != 2;
                    win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark);
                }
            });

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                sched_desk.start_scheduler();
                loop {
                    match events_rx.recv().await {
                        Ok(ev) => {
                            let _ = handle.emit("relay:event", &ev);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            #[cfg(feature = "author")]
            {
                let agent_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        match agent_events_rx.recv().await {
                            Ok(ev) => {
                                let _ = agent_handle.emit("relay:agent_event", &ev);
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                        }
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(a) => a,
        Err(err) => {
            win_shell::show_error_dialog(WINDOW_TITLE, &format!("初始化桌面壳失败：{err}"));
            return 1;
        }
    };

    app.run(move |app, event| match event {
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            api.prevent_close();
            close(app, &phase);
        }
        RunEvent::ExitRequested { api, code, .. } => {
            let state = phase.load(Ordering::Acquire);
            if state < 2 {
                api.prevent_exit();
                close(app, &phase);
            } else if code != Some(i32::from(state == 3)) {
                api.prevent_exit();
                app.exit(i32::from(state == 3));
            }
        }
        _ => {}
    });
    u8::from(finished.load(Ordering::Acquire) != 2)
}
}

#[cfg(any(feature = "author", feature = "runtime"))]
pub use tauri_app::run;
