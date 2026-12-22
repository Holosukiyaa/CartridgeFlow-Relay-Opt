//! B4 安全路径与系统原语 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

pub use actual::{
    atomic_publish_dir_no_replace, atomic_write_bytes_replace, canonical_existing_dir,
    dir_entry_names, entry_exists, is_ordinary_entry, is_safe_relative_path,
    is_symlink_or_reparse, is_valid_identifier, is_valid_request_id, is_windows_device_name,
    open_regular_file_checked, path_is_within, paths_overlap, sync_dir, write_new_synced_in_dir,
    write_new_synced_path,
};
