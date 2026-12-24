//! B4 安全路径与系统原语：统一标识符规则、Windows 设备名拦截、路径不重叠判定与跨平台原子文件操作。

use cap_std::fs::{Dir, OpenOptions};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static ATOMIC_REPLACE_SEQ: AtomicU64 = AtomicU64::new(1);

/// 统一 request_id 校验（原工程重复了 4 份）。
pub fn is_valid_request_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// 统一标识符校验（卡带 ID、步骤 ID、角色名、工具名）。
pub fn is_valid_identifier(text: &str, tool_name: bool) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= if tool_name { 128 } else { 64 }
        && (tool_name || bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes.iter().all(|c| {
            c.is_ascii_alphanumeric() || b"_.-".contains(c) || (tool_name && *c == b':')
        })
}

/// 统一完整 Windows 保留设备名检查（修补原 package.rs 漏检 CONIN$/CONOUT$/上标 ¹²³ 的不一致）。
pub fn is_windows_device_name(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    matches!(
        stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")),
        Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
    )
}

/// 统一相对路径安全检查（卡带路径、产物源路径、目录包成员路径共用）。
pub fn is_safe_relative_path(
    path: &str,
    require_json_ext: bool,
    ascii_only: bool,
    max_len: Option<usize>,
) -> bool {
    if path.is_empty() {
        return false;
    }
    if let Some(limit) = max_len {
        if path.len() > limit {
            return false;
        }
    }
    if require_json_ext && !path.ends_with(".json") {
        return false;
    }
    if ascii_only
        && !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-/".contains(&b))
    {
        return false;
    }
    path.split('/').all(|part| {
        !part.is_empty()
            && !matches!(part, "." | "..")
            && !part.ends_with([' ', '.'])
            && !part.chars().any(|c| c.is_control() || "\\:<>\"|?*".contains(c))
            && !is_windows_device_name(part)
    })
}

/// 统一路径组件前缀重叠检查（避免把 `data` 误判成 `data2` 的父目录）。
pub fn paths_overlap(left: &Path, right: &Path) -> bool {
    let components = |path: &Path| {
        path.components()
            .map(|part| {
                let text = part.as_os_str().to_string_lossy().into_owned();
                if cfg!(windows) { text.to_lowercase() } else { text }
            })
            .collect::<Vec<_>>()
    };
    let (l, r) = (components(left), components(right));
    l.starts_with(&r) || r.starts_with(&l)
}

pub fn path_is_within(child: &Path, parent: &Path) -> bool {
    let components = |path: &Path| {
        path.components()
            .map(|part| {
                let text = part.as_os_str().to_string_lossy().into_owned();
                if cfg!(windows) { text.to_lowercase() } else { text }
            })
            .collect::<Vec<_>>()
    };
    components(child).starts_with(&components(parent))
}

pub fn canonical_existing_dir(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("必须提供绝对目录路径".into());
    }
    let resolved = path.canonicalize().map_err(|e| format!("目录无法解析：{e}"))?;
    if !resolved.is_dir() {
        return Err("路径不是有效目录".into());
    }
    Ok(resolved)
}

pub fn dir_entry_names(dir: &Dir) -> Result<Vec<String>, String> {
    dir.entries()
        .map_err(|e| format!("读取目录项失败：{e}"))?
        .map(|entry| {
            entry
                .map_err(|e| format!("遍历目录项失败：{e}"))?
                .file_name()
                .into_string()
                .map_err(|_| "目录项文件名不是合法 UTF-8".to_owned())
        })
        .collect()
}

pub fn is_ordinary_entry(dir: &Dir, name: &str, expect_dir: bool) -> Result<(), String> {
    let meta = dir
        .symlink_metadata(name)
        .map_err(|e| format!("读取元数据失败 `{name}`：{e}"))?;
    let ok = if expect_dir { meta.is_dir() } else { meta.is_file() };
    if ok {
        Ok(())
    } else {
        Err(format!("`{name}` 不是预期的普通{}", if expect_dir { "目录" } else { "文件" }))
    }
}

pub fn entry_exists(dir: &Dir, name: &str) -> Result<bool, String> {
    match dir.symlink_metadata(name) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("检查 `{name}` 是否存在失败：{e}")),
    }
}

pub fn is_symlink_or_reparse(dir: &Dir, rel: &Path) -> Result<bool, String> {
    let meta = dir
        .symlink_metadata(rel)
        .map_err(|e| format!("读取路径元数据失败：{e}"))?;
    let mut linked = meta.file_type().is_symlink();
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        linked = linked || (meta.file_attributes() & 0x400 != 0);
    }
    Ok(linked)
}

pub fn write_new_synced_in_dir(dir: &Dir, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    let mut file = dir
        .open_with(name, &options)
        .map_err(|e| format!("创建新文件 `{name}` 失败：{e}"))?;
    file.write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("写入并落盘 `{name}` 失败：{e}"))
}

pub fn write_new_synced_path(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("创建目标文件失败：{e}"))?;
    file.write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("落盘目标文件失败：{e}"))
}

pub fn sync_dir(dir: &Dir) -> Result<(), String> {
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        let mut options = OpenOptions::new();
        options.read(true).write(true).custom_flags(0x02000000).share_mode(3);
        dir.open_with(".", &options)
            .and_then(|f| f.sync_all())
            .map_err(|e| format!("目录刷盘失败：{e}"))
    }
    #[cfg(not(windows))]
    {
        // Linux 上 cap_std::fs::Dir 默认以 O_PATH 打开，直接对 O_PATH fd 调用 fsync 会返回 EBADF；
        // 必须通过 dir.open(".") 以普通 O_RDONLY 打开目录自身句柄后再 sync_all。
        dir.open(".")
            .and_then(|f| f.sync_all())
            .map_err(|e| format!("目录刷盘失败：{e}"))
    }
}

/// 通过能力句柄安全打开普通文件（防写并发、防 FIFO 阻塞、可选校验单硬链接）。
pub fn open_regular_file_checked(
    dir: &Dir,
    path: &str,
    require_single_link: bool,
) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.share_mode(1); // 仅允许并发读，拒绝复制期间被写入或替换
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use cap_std::fs::OpenOptionsExt;
        options.custom_flags(0x800); // O_NONBLOCK 防止打开命名管道卡死
    }
    let file = dir
        .open_with(path, &options)
        .map_err(|e| format!("打开文件 `{path}` 失败：{e}"))?
        .into_std();
    let metadata = file.metadata().map_err(|e| format!("读取文件属性失败：{e}"))?;
    if !metadata.is_file() {
        return Err(format!("`{path}` 不是普通文件"));
    }
    if require_single_link && !is_single_link(&file) {
        return Err(format!("`{path}` 存在多个硬链接，拒绝作为来源导入"));
    }
    Ok(file)
}

#[cfg(windows)]
fn is_single_link(file: &File) -> bool {
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low_date_time: u32,
        high_date_time: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ByHandleFileInformation {
        file_attributes: u32,
        creation_time: FileTime,
        last_access_time: FileTime,
        last_write_time: FileTime,
        volume_serial_number: u32,
        file_size_high: u32,
        file_size_low: u32,
        number_of_links: u32,
        file_index_high: u32,
        file_index_low: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(
            handle: *mut std::ffi::c_void,
            info: *mut ByHandleFileInformation,
        ) -> i32;
    }

    let mut info = ByHandleFileInformation::default();
    unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) != 0 && info.number_of_links == 1 }
}

#[cfg(unix)]
fn is_single_link(file: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().is_ok_and(|m| m.nlink() == 1)
}

#[cfg(not(any(windows, unix)))]
fn is_single_link(_file: &File) -> bool {
    false
}

/// 无覆盖原子目录发布（Windows MoveFileW / Linux renameat2 RENAME_NOREPLACE）。
#[cfg(windows)]
pub fn atomic_publish_dir_no_replace(stage: &Path, dest: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(existing: *const u16, new: *const u16) -> i32;
    }
    let from: Vec<u16> = stage.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = dest.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        let os_err = std::io::Error::last_os_error();
        return Err(format!("无覆盖原子发布目录失败：{os_err}"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn atomic_publish_dir_no_replace(stage: &Path, dest: &Path) -> Result<(), String> {
    use std::{
        ffi::{CString, c_char},
        os::unix::ffi::OsStrExt,
    };
    const AT_FDCWD: i32 = -100;
    const RENAME_NOREPLACE: u32 = 1;
    unsafe extern "C" {
        fn renameat2(
            oldfd: i32,
            old: *const c_char,
            newfd: i32,
            new: *const c_char,
            flags: u32,
        ) -> i32;
    }
    let from = CString::new(stage.as_os_str().as_bytes()).map_err(|_| "源路径含空字符")?;
    let to = CString::new(dest.as_os_str().as_bytes()).map_err(|_| "目标路径含空字符")?;
    if unsafe { renameat2(AT_FDCWD, from.as_ptr(), AT_FDCWD, to.as_ptr(), RENAME_NOREPLACE) } != 0 {
        let os_err = std::io::Error::last_os_error();
        return Err(format!("无覆盖原子发布目录失败（renameat2）：{os_err}"));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn atomic_publish_dir_no_replace(_stage: &Path, _dest: &Path) -> Result<(), String> {
    Err("当前平台暂未提供无覆盖目录原子重命名原语".into())
}

/// 原子替换单个文件（同目录唯一临时文件 `File::create + write_all + sync_all`，再原子替换并 `sync_dir` 刷盘父目录）。
pub fn atomic_write_bytes_replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let seq = ATOMIC_REPLACE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!(
        "reltmp.{}.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        seq
    ));
    {
        let mut file = File::create(&tmp).map_err(|e| format!("创建临时文件失败：{e}"))?;
        file.write_all(bytes)
            .and_then(|_| file.flush())
            .and_then(|_| file.sync_all())
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("写入并落盘临时文件失败：{e}")
            })?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        let src: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
        let dst: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } == 0 {
            let err = std::io::Error::last_os_error();
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("原子替换文件失败：{err}"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Err(err) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("原子替换文件失败：{err}"));
        }
    }
    let sync_parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Ok(dir) = Dir::open_ambient_dir(sync_parent, cap_std::ambient_authority()) {
        if let Err(err) = sync_dir(&dir) {
            eprintln!("safe_fs.atomic_write_sync_dir_warning: {err}");
        }
    }
    Ok(())
}
