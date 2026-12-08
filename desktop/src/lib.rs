//! 极薄的 Tauri 2 双桌面壳层：所有业务与安全隔离均委托给 C3(作者开发台) / R5(客户运行台) / R4(运行实例与管家)。

use cartridgeflow_relay::ApiError;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
use tauri::{Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};

#[cfg(any(
    all(feature = "author", feature = "runtime"),
    not(any(feature = "author", feature = "runtime"))
))]
compile_error!("select exactly one desktop role");

#[cfg(feature = "author")]
use cartridgeflow_relay::author_desk::{
    AuthorDesk as Desk, WINDOW_LABEL as ROLE, is_allowed_author_path as is_allowed_path,
};
#[cfg(all(feature = "runtime", not(feature = "author")))]
use cartridgeflow_relay::client_desk::{
    ClientDesk as Desk, WINDOW_LABEL as ROLE, is_allowed_runtime_path as is_allowed_path,
};

#[tauri::command]
async fn desktop_request(
    window: WebviewWindow,
    desk: State<'_, Arc<Desk>>,
    request: Value,
) -> Result<Value, ApiError> {
    desk.handle_request(window.label(), request).await
}

/// 双击 .exe 时，自动从同目录可选的 `local.env` 加载本机运行时环境变量（仅在主线程启动最早期调用，不覆盖外部已设变量）。
fn load_local_env_beside_exe() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let env_file = dir.join("local.env");
    let Ok(content) = std::fs::read_to_string(&env_file) else {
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
        let val = v.trim().trim_matches('"');
        if !key.is_empty() && std::env::var_os(key).is_none() {
            // SAFETY: invoked synchronously at process entry before any background threads exist.
            unsafe { std::env::set_var(key, val) };
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    if let Some(first) = args.next() {
        if first.as_os_str() != "--config" {
            return None;
        }
        let path = PathBuf::from(args.next()?);
        return (path.is_absolute() && args.next().is_none()).then_some(path);
    }
    // 无命令行参数（直接双击 .exe）时，自动查找同目录或 workspace/prepared 下对应角色的配置文件
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let filename = format!("{ROLE}.json");
    let candidates = [
        exe_dir.join(&filename),
        exe_dir.join("prepared").join(&filename),
        exe_dir.join("workspace").join(&filename),
        exe_dir.join("workspace").join("prepared").join(&filename),
    ];
    for cand in candidates {
        if cand.is_file() {
            return cand.canonicalize().ok().or(Some(cand));
        }
    }
    None
}

// 0 = open, 1 = closing, 2 = clean, 3 = cleanup unconfirmed.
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
        if !clean {
            eprintln!("desktop.cleanup_unconfirmed");
        }
        phase.store(if clean { 2 } else { 3 }, Ordering::Release);
        app.exit(i32::from(!clean));
    });
}

pub fn run() -> u8 {
    std::panic::set_hook(Box::new(|_| eprintln!("desktop.internal_failure")));
    load_local_env_beside_exe();
    let Some(path) = config_path() else {
        eprintln!("desktop.config_invalid");
        return 1;
    };
    let Ok(desk) = Desk::open(&path) else {
        eprintln!("desktop.config_unavailable");
        return 1;
    };
    let desk = Arc::new(desk);
    let sched_desk = desk.clone();
    let mut events_rx = desk.subscribe_events();
    #[cfg(feature = "author")]
    let mut agent_events_rx = desk.subscribe_agent_events();
    let phase = Arc::new(AtomicU8::new(0));
    let finished = phase.clone();

    let app = tauri::Builder::default()
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("local-navigation")
                .on_navigation(|window, url| {
                    window.label() == ROLE
                        && (url.as_str() == "about:blank"
                            || (matches!(url.scheme(), "http" | "https")
                                && url.host_str() == Some("tauri.localhost")
                                && url.port().is_none()
                                && url.username().is_empty()
                                && url.password().is_none()
                                && is_allowed_path(url.path())))
                })
                .build(),
        )
        .manage(desk)
        .invoke_handler(tauri::generate_handler![desktop_request])
        .setup(move |app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                sched_desk.start_scheduler();
                while let Ok(ev) = events_rx.recv().await {
                    let _ = handle.emit("relay:event", &ev);
                }
            });
            #[cfg(feature = "author")]
            {
                let agent_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    while let Ok(ev) = agent_events_rx.recv().await {
                        let _ = agent_handle.emit("relay:agent_event", &ev);
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!());

    let Ok(app) = app else {
        eprintln!("desktop.startup_failed");
        return 1;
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
