pub mod bootstrap;
pub mod bridge;
pub mod contract;
pub mod human_view;
pub mod pkg_archive;
pub mod theme;
pub mod ui_kit;
pub mod widgets;
pub mod win_shell;
pub mod runtime_app;
pub mod author_app;

use std::path::PathBuf;

/// 从命令行 `--config <path>` 或环境变量读取桌面配置文件路径（与现版 desktop/src/lib.rs 100% 兼容）。
pub fn parse_config_path(env_key: &str) -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    let mut path = None;
    while let Some(arg) = args.next() {
        if arg == "--config" {
            path = args.next().map(PathBuf::from);
            break;
        }
    }
    path.or_else(|| std::env::var_os(env_key).map(PathBuf::from))
}

fn load_env_file_if_exists(env_file: &std::path::Path) {
    let Ok(text) = std::fs::read_to_string(env_file) else {
        return;
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() || std::env::var_os(key).is_some() {
            continue;
        }
        let val = v.trim().trim_matches('"').trim_matches('\'');
        if !val.is_empty() {
            // SAFETY: 进程启动最早期单线程阶段加载本机环境变量，先于任何 Tokio/GPUI 线程启动。
            unsafe { std::env::set_var(key, val) };
        }
    }
}

/// 便携零命令行环境文件加载（兼容与二进制同级的 local.env 与标准用户数据目录 `%LOCALAPPDATA%\CartridgeFlow\local.env`）。
pub fn load_local_env_beside_exe() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            load_env_file_if_exists(&dir.join("local.env"));
        }
    }
    load_env_file_if_exists(&bootstrap::default_app_data_root().join("local.env"));
}
