#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cf_native_desktop::author_app::AuthorDeskApp;
use cf_native_desktop::bootstrap::{self, DeskKind};
use cf_native_desktop::bridge::AuthorBridge;
use cf_native_desktop::contract::UiPreferences;
use cf_native_desktop::load_local_env_beside_exe;
use cf_native_desktop::theme::{CfThemeVariant, apply_cf_theme};
use cf_native_desktop::win_shell;
use gpui_kit::{AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};

const WINDOW_TITLE: &str = "CartridgeFlow · 作者设计台";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\CartridgeFlow.AuthorDesk.SingleInstance";

fn main() {
    bootstrap::install_crash_hook(WINDOW_TITLE);
    load_local_env_beside_exe();

    let _single_guard = match win_shell::acquire_single_instance(SINGLE_INSTANCE_MUTEX, WINDOW_TITLE) {
        Some(g) => g,
        None => std::process::exit(0),
    };

    // 零命令行双击自举：显式 --config 优先，否则自动初始化 %LOCALAPPDATA%\CartridgeFlow\workspace\author-desk\
    let (cfg_path, _) = match bootstrap::resolve_or_bootstrap_config("RELAY_AUTHOR_CONFIG", DeskKind::Author) {
        Ok(pair) => pair,
        Err(err) => {
            win_shell::show_error_dialog(WINDOW_TITLE, &format!("初始化作者设计台工作区失败：\n\n{err}"));
            std::process::exit(1);
        }
    };

    let bridge = match AuthorBridge::open(&cfg_path) {
        Ok(b) => b,
        Err(err) => {
            win_shell::show_error_dialog(
                WINDOW_TITLE,
                &format!(
                    "启动作者设计台后端失败：\n\n{err}\n\n配置文件：{}",
                    bootstrap::clean_path_str(&cfg_path)
                ),
            );
            std::process::exit(1);
        }
    };

    let prefs = UiPreferences::load_from(&UiPreferences::default_path());
    let initial_theme = CfThemeVariant::from_str(&prefs.theme);
    let bridge_shutdown = bridge.clone();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_cf_theme(initial_theme, cx);

            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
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
            gpui_kit::open_window(opts, cx, move |window, cx| {
                window.set_window_title(WINDOW_TITLE);
                let dark_init = initial_theme.is_dark();
                win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark_init);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    win_shell::sync_window_dark_titlebar(WINDOW_TITLE, dark_init);
                });
                cx.new(|cx| AuthorDeskApp::new(b, window, cx))
            })
            .detach_and_log_err(cx);
        });

    let _ = bridge_shutdown.shutdown_blocking();
}
