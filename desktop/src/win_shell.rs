//! Windows 原生外壳集成（零额外外部 crate 依赖）：
//! - Windows 11 深/浅原生标题栏同步（DWMWA_USE_IMMERSIVE_DARK_MODE + DWMWA_CAPTION_COLOR）
//! - 单实例 Named Mutex 互斥防重开并唤醒已有窗口
//! - 无黑框弹窗错误提示（避免 windows_subsystem="windows" 无声退出）
//! - 系统原生打开本地文件/目录（ShellExecuteW，零命令注入）

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null;

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const DWMWA_USE_IMMERSIVE_DARK_MODE_OLD: u32 = 19;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(lp_mutex_attributes: *const u8, b_initial_owner: i32, lp_name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> isize;
        fn ShowWindow(h_wnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(h_wnd: isize) -> i32;
        fn SetWindowPos(
            h_wnd: isize,
            h_wnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn MessageBoxW(h_wnd: isize, lp_text: *const u16, lp_caption: *const u16, u_type: u32) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard {
        handle: isize,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if self.handle != 0 {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    pub fn acquire_single_instance(mutex_name: &str, window_title: &str) -> Option<SingleInstanceGuard> {
        let wname = to_wide(mutex_name);
        unsafe {
            let h = CreateMutexW(null(), 0, wname.as_ptr());
            if h == 0 {
                return Some(SingleInstanceGuard { handle: 0 });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                let wt = to_wide(window_title);
                let hwnd = FindWindowW(null(), wt.as_ptr());
                if hwnd != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                return None;
            }
            Some(SingleInstanceGuard { handle: h })
        }
    }

    pub fn show_error_dialog(title: &str, msg: &str) {
        let wt = to_wide(title);
        let wm = to_wide(msg);
        unsafe {
            MessageBoxW(0, wm.as_ptr(), wt.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }

    pub fn sync_hwnd_dark_titlebar(hwnd: isize, dark: bool) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let dark_val: u32 = if dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE_OLD,
                &dark_val,
                std::mem::size_of::<u32>() as u32,
            );
            // COLORREF (BGR)：深色对齐 #161614 顶栏；浅色对齐 #FFFFFF 纯白顶栏
            let caption_col: u32 = if dark { 0x0014_1616 } else { 0x00FF_FFFF };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption_col,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn sync_window_dark_titlebar(window_title: &str, dark: bool) {
        let wt = to_wide(window_title);
        let hwnd = unsafe { FindWindowW(null(), wt.as_ptr()) };
        sync_hwnd_dark_titlebar(hwnd, dark);
    }

    pub fn open_path_in_os(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("路径不存在：{}", path.display()));
        }
        let op = to_wide("open");
        let target = to_wide(&path.to_string_lossy());
        let rc = unsafe { ShellExecuteW(0, op.as_ptr(), target.as_ptr(), null(), null(), SW_SHOW) };
        if rc <= 32 {
            return Err(format!("系统打开失败（错误码 {rc}）"));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub struct SingleInstanceGuard;

    pub fn acquire_single_instance(_mutex_name: &str, _window_title: &str) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
    pub fn show_error_dialog(title: &str, msg: &str) {
        eprintln!("[{title}] {msg}");
    }
    pub fn sync_hwnd_dark_titlebar(_hwnd: isize, _dark: bool) {}
    pub fn sync_window_dark_titlebar(_window_title: &str, _dark: bool) {}
    pub fn open_path_in_os(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("路径不存在：{}", path.display()));
        }
        let status = std::process::Command::new("xdg-open")
            .arg(path)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("xdg-open 执行失败".into())
        }
    }
}

pub use imp::{
    acquire_single_instance, open_path_in_os, show_error_dialog, sync_hwnd_dark_titlebar,
    sync_window_dark_titlebar,
};
