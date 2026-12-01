//! R5 客户运行台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义客户桌面窗口标识与严格单页导航白名单（只允许 runtime.html，绝不暴露作者结构图页面）。

pub const WINDOW_LABEL: &str = "runtime";

pub fn is_allowed_runtime_path(path: &str) -> bool {
    path == "/runtime.html"
}

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}
