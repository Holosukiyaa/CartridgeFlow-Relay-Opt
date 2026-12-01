//! C3 作者开发台 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 定义作者桌面窗口标识、导航白名单规则与界面元数据。

pub const WINDOW_LABEL: &str = "author";

pub fn is_allowed_author_path(path: &str) -> bool {
    matches!(path, "/author.html" | "/runtime.html")
}

pub fn window_label_matches(label: &str) -> bool {
    label == WINDOW_LABEL
}
