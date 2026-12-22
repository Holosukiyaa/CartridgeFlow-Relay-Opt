#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cf_native_desktop::bootstrap::{self, DeskKind};
use cf_native_desktop::bridge::RuntimeBridge;
use cf_native_desktop::contract::UiPreferences;
use cf_native_desktop::runtime_app::RuntimeDeskApp;
use cf_native_desktop::runtime_app::state::RuntimeModal;
use cf_native_desktop::theme::{CfThemeVariant, apply_cf_theme};
use cf_native_desktop::win_shell::{self, TrayCommand};
use cf_native_desktop::load_local_env_beside_exe;
use gpui_kit::{AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const WINDOW_TITLE: &str = "CartridgeFlow · 客户运行台";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\CartridgeFlow.RuntimeDesk.SingleInstance";

fn main() {
    bootstrap::install_crash_hook(WINDOW_TITLE);
    load_local_env_beside_exe();

    // 1. 若用户双击 .cfcard / .zip 文件或携带 --import 参数，优先交给已有单实例（或当前新实例）处理
    let pending_import = win_shell::parse_import_arg_from_cli();
    let _single_guard = match win_shell::acquire_single_instance(SINGLE_INSTANCE_MUTEX, WINDOW_TITLE) {
        Some(g) => g,
        None => {
            if let Some(ref p) = pending_import {
                win_shell::write_pending_import_handoff(p);
            }
            std::process::exit(0);
        }
    };

    // 2. 零命令行双击自举：显式 --config 优先，否则自动初始化 %LOCALAPPDATA%\CartridgeFlow\workspace\runtime-desk\
    let (cfg_path, was_bootstrapped) =
        match bootstrap::resolve_or_bootstrap_config("RELAY_RUNTIME_CONFIG", DeskKind::Runtime) {
            Ok(pair) => pair,
            Err(err) => {
                win_shell::show_error_dialog(WINDOW_TITLE, &format!("初始化客户运行台工作区失败：\n\n{err}"));
                std::process::exit(1);
            }
        };

    let bridge = match RuntimeBridge::open(&cfg_path) {
        Ok(b) => b,
        Err(err) => {
            win_shell::show_error_dialog(
                WINDOW_TITLE,
                &format!(
                    "启动客户运行台后端失败：\n\n{err}\n\n配置文件：{}",
                    bootstrap::clean_path_str(&cfg_path)
                ),
            );
            std::process::exit(1);
        }
    };

    let prefs = UiPreferences::load_from(&UiPreferences::default_path());
    let initial_theme = CfThemeVariant::from_str(&prefs.theme);
    let bridge_shutdown = bridge.clone();

    let (tray_tx, tray_rx) = tokio::sync::mpsc::unbounded_channel::<TrayCommand>();
    let tray_handle = Arc::new(win_shell::spawn_runtime_tray(WINDOW_TITLE, tray_tx));
    let tray_for_shutdown = tray_handle.clone();
    let force_quit_flag = Arc::new(AtomicBool::new(false));
    let minimize_to_tray_flag = Arc::new(AtomicBool::new(prefs.runtime_minimize_to_tray));

    let tray_rx_slot = std::cell::RefCell::new(Some(tray_rx));
    let pending_import_slot = std::cell::RefCell::new(pending_import);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_cf_theme(initial_theme, cx);

            let bounds = Bounds::centered(None, size(px(1380.), px(880.)), cx);
            // 严守 Windows / Linux 双原生规范：标准系统原生标题栏（绝无 macOS 左上三点）
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };

            let b = bridge.clone();
            let auto_open_inst = std::env::args()
                .skip_while(|a| a != "--open-instance")
                .nth(1);
            let th_win = tray_handle.clone();
            let fq_win = force_quit_flag.clone();
            let mt_win = minimize_to_tray_flag.clone();
            let rx_take = tray_rx_slot.borrow_mut().take();
            let imp_take = pending_import_slot.borrow_mut().take();

            gpui_kit::open_window(opts, cx, move |window, cx| {
                window.set_window_title(WINDOW_TITLE);
                let dark_init = initial_theme.is_dark();
                win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark_init);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark_init);
                });

                // 关闭窗口防误杀拦截：开启托盘守护时隐藏至右下角系统托盘并弹气泡提示
                let fq_close = fq_win.clone();
                let mt_close = mt_win.clone();
                let th_close = th_win.clone();
                window.on_window_should_close(cx, move |_window, _cx| {
                    if !fq_close.load(Ordering::SeqCst) && mt_close.load(Ordering::Relaxed) {
                        if win_shell::hide_window_by_title(WINDOW_TITLE) {
                            th_close.show_balloon(
                                "CartridgeFlow 仍在后台值班",
                                "客户运行台已最小化至系统托盘守护定时产线。单击或双击托盘图标恢复窗口，右键可彻底退出。",
                            );
                            return false;
                        }
                    }
                    th_close.shutdown();
                    true
                });

                cx.new(|cx| {
                    let mut app = RuntimeDeskApp::new(b, window, cx);
                    if let Some(rx) = rx_take {
                        app.attach_tray_bridge(th_win, rx, fq_win, mt_win, cx);
                    }
                    if let Some(imp_path) = imp_take.or_else(win_shell::take_pending_import_handoff) {
                        app.inspect_import_package_path(imp_path, cx);
                    } else if let Some(iid) = auto_open_inst {
                        app.open_instance_room(iid, window, cx);
                    } else if was_bootstrapped && !app.prefs.runtime_onboarding_done {
                        app.active_modal = RuntimeModal::Onboarding;
                    }
                    app
                })
            })
            .detach_and_log_err(cx);
        });

    tray_for_shutdown.shutdown();
    let _ = bridge_shutdown.shutdown_blocking();
}
