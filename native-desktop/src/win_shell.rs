//! Windows 原生桌面商业外壳层（零额外第三方 crate 依赖）：
//! 1. 单实例 Named Mutex 互斥保护 + 自动唤醒置顶已有窗口（防止连点图标起双份调度器撞锁）；
//! 2. 运行台系统托盘驻留（原生 `cf-runtime.ico` 图标 + 右键菜单 + 双击恢复 + 托盘气泡提醒 + 退出彻底清理）；
//! 3. HKCU 开机自启开关（零 UAC 提权）；
//! 4. 致命错误原生系统弹窗（杜绝 `#![windows_subsystem = "windows"]` 下无声闪退）；
//! 5. 跨平台 `.cfcard` 双击待导入队列传递文件。

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    OpenImport,
    PauseAll,
    ToggleAutostart,
    QuitApp,
}

/// 若命令行传入 `.cfcard` / `.zip` 文件或 `--import <path>`，提取待导入卡带包路径。
pub fn parse_import_arg_from_cli() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].trim();
        if a == "--import" {
            if let Some(next) = args.get(i + 1) {
                return Some(PathBuf::from(next));
            }
        } else if a == "--config" || a == "--open-instance" {
            i += 2;
            continue;
        } else if !a.starts_with('-') {
            let low = a.to_ascii_lowercase();
            if low.ends_with(".cfcard") || low.ends_with(".zip") {
                return Some(PathBuf::from(a));
            }
        }
        i += 1;
    }
    None
}

/// 将双击 `.cfcard` 传入的路径写入单实例交接文件，以便已被唤醒的运行台立即弹出导入确认窗。
pub fn write_pending_import_handoff(path: &Path) {
    let dir = crate::bootstrap::default_app_data_root();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(
        dir.join("pending_import.txt"),
        crate::bootstrap::clean_path_str(path),
    );
}

/// 消费单实例交接文件中的待导入 `.cfcard` 路径（读完即删，避免重复弹窗）。
pub fn take_pending_import_handoff() -> Option<PathBuf> {
    let f = crate::bootstrap::default_app_data_root().join("pending_import.txt");
    let raw = std::fs::read_to_string(&f).ok()?;
    let _ = std::fs::remove_file(&f);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

#[cfg(windows)]
mod imp {
    use super::TrayCommand;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use tokio::sync::mpsc::UnboundedSender;

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const IMAGE_ICON: u32 = 1;
    const LR_SHARED: u32 = 0x0000_8000;
    const WM_APP: u32 = 0x8000;
    const WM_TRAY: u32 = WM_APP + 1;
    const WM_SHOW_BALLOON: u32 = WM_APP + 2;
    const WM_CLOSE: u32 = 0x0010;
    const WM_DESTROY: u32 = 0x0002;
    const WM_COMMAND: u32 = 0x0111;
    const WM_LBUTTONDBLCLK: usize = 0x0203;
    const WM_LBUTTONUP: usize = 0x0202;
    const WM_RBUTTONUP: usize = 0x0205;
    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_MODIFY: u32 = 0x0000_0001;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;
    const NIF_INFO: u32 = 0x0000_0010;
    const NIIF_INFO: u32 = 0x0000_0001;
    const MF_STRING: u32 = 0x0000_0000;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const MF_CHECKED: u32 = 0x0000_0008;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;

    const CMD_SHOW: usize = 1001;
    const CMD_IMPORT: usize = 1002;
    const CMD_PAUSE_ALL: usize = 1003;
    const CMD_AUTOSTART: usize = 1004;
    const CMD_QUIT: usize = 1005;

    const HKEY_CURRENT_USER: isize = -2147483647; // 0x80000001
    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Msg {
        hwnd: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: isize,
        h_icon: isize,
        h_cursor: isize,
        hbr_background: isize,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        h_wnd: isize,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: isize,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: Guid,
        h_balloon_icon: isize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(lp_attrs: *const u8, initial_owner: i32, lp_name: *const u16) -> isize;
        fn GetLastError() -> u32;
        fn CloseHandle(h: isize) -> i32;
        fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(lp_class: *const u16, lp_window: *const u16) -> isize;
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, u_type: u32) -> i32;
        fn LoadImageW(
            h_inst: isize,
            name: *const u16,
            img_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> isize;
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            instance: isize,
            param: *mut u8,
        ) -> isize;
        fn DefWindowProcW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn GetMessageW(lp_msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(lp_msg: *const Msg) -> i32;
        fn DispatchMessageW(lp_msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn PostQuitMessage(exit_code: i32);
        fn DestroyWindow(hwnd: isize) -> i32;
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(hmenu: isize, flags: u32, id_new_item: usize, new_item: *const u16) -> i32;
        fn TrackPopupMenu(
            hmenu: isize,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: isize,
            prc_rect: *const u8,
        ) -> i32;
        fn DestroyMenu(hmenu: isize) -> i32;
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn SetWindowLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hkey: isize,
            sub_key: *const u16,
            options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;
        fn RegQueryValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: u32,
            dw_type: u32,
            lp_data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegDeleteValueW(hkey: isize, value_name: *const u16) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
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

    const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;

    pub fn sync_window_dark_titlebar(window_title: &str, dark: bool) {
        let wt = to_wide(window_title);
        unsafe {
            let hwnd = FindWindowW(null(), wt.as_ptr());
            if hwnd == 0 {
                return;
            }
            let dark_val: u32 = if dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
                &dark_val,
                std::mem::size_of::<u32>() as u32,
            );
            // Windows 11 标题栏颜色：COLORREF (BGR) 对齐 #111215 纯中性石墨框架色
            let caption_col: u32 = if dark { 0x0015_1211 } else { DWMWA_COLOR_DEFAULT };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption_col,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    const GWLP_USERDATA: i32 = -21;

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn copy_wide_buf<const N: usize>(s: &str) -> [u16; N] {
        let mut buf = [0u16; N];
        for (i, u) in OsStr::new(s).encode_wide().take(N - 1).enumerate() {
            buf[i] = u;
        }
        buf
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

    pub fn acquire_single_instance(
        mutex_name: &str,
        existing_window_title: &str,
    ) -> Option<SingleInstanceGuard> {
        let wname = to_wide(mutex_name);
        unsafe {
            let h = CreateMutexW(null(), 0, wname.as_ptr());
            if h == 0 {
                return Some(SingleInstanceGuard { handle: 0 });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                show_and_focus_window_by_title(existing_window_title);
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

    pub fn hide_window_by_title(title: &str) -> bool {
        let wt = to_wide(title);
        unsafe {
            let hwnd = FindWindowW(null(), wt.as_ptr());
            if hwnd != 0 {
                ShowWindow(hwnd, SW_HIDE);
                return true;
            }
        }
        false
    }

    pub fn show_and_focus_window_by_title(title: &str) -> bool {
        let wt = to_wide(title);
        unsafe {
            let hwnd = FindWindowW(null(), wt.as_ptr());
            if hwnd != 0 {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return true;
            }
        }
        false
    }

    pub fn is_windows_autostart_enabled(value_name: &str) -> bool {
        let sub = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let vname = to_wide(value_name);
        unsafe {
            let mut hkey: isize = 0;
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
                return false;
            }
            let mut typ: u32 = 0;
            let mut len: u32 = 0;
            let ok = RegQueryValueExW(
                hkey,
                vname.as_ptr(),
                null_mut(),
                &mut typ,
                null_mut(),
                &mut len,
            ) == 0;
            RegCloseKey(hkey);
            ok && len > 2
        }
    }

    pub fn set_windows_autostart(value_name: &str, enable: bool) -> Result<(), String> {
        let sub = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let vname = to_wide(value_name);
        unsafe {
            let mut hkey: isize = 0;
            let rc = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
            if rc != 0 {
                return Err(format!("无法打开开机自启注册表项 (code {rc})"));
            }
            let res = if enable {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let cmd = format!("\"{}\"", crate::bootstrap::clean_path_str(&exe));
                let wcmd = to_wide(&cmd);
                let byte_len = (wcmd.len() * 2) as u32;
                let s = RegSetValueExW(
                    hkey,
                    vname.as_ptr(),
                    0,
                    REG_SZ,
                    wcmd.as_ptr() as *const u8,
                    byte_len,
                );
                if s == 0 {
                    Ok(())
                } else {
                    Err(format!("写入开机自启失败 (code {s})"))
                }
            } else {
                let _ = RegDeleteValueW(hkey, vname.as_ptr());
                Ok(())
            };
            RegCloseKey(hkey);
            res
        }
    }

    struct TrayState {
        window_title: &'static str,
        tx: UnboundedSender<TrayCommand>,
        h_icon: isize,
    }

    struct BalloonPayload {
        title: String,
        body: String,
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: isize,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        unsafe {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
            match msg {
                WM_TRAY => {
                    let ev = (l_param as usize) & 0xFFFF;
                    if !ptr.is_null() {
                        let st = &*ptr;
                        if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                            show_and_focus_window_by_title(st.window_title);
                            let _ = st.tx.send(TrayCommand::ShowWindow);
                        } else if ev == WM_RBUTTONUP {
                            let hmenu = CreatePopupMenu();
                            if hmenu != 0 {
                                let m_show = to_wide("显示客户运行台");
                                let m_import = to_wide("导入卡带包 (.cfcard / .zip)");
                                let m_pause = to_wide("暂停全部值班房间");
                                let m_auto = to_wide("开机自动启动");
                                let m_quit = to_wide("彻底退出运行台");
                                let auto_flags = if is_windows_autostart_enabled("CartridgeFlowRuntime") {
                                    MF_STRING | MF_CHECKED
                                } else {
                                    MF_STRING
                                };
                                AppendMenuW(hmenu, MF_STRING, CMD_SHOW, m_show.as_ptr());
                                AppendMenuW(hmenu, MF_STRING, CMD_IMPORT, m_import.as_ptr());
                                AppendMenuW(hmenu, MF_STRING, CMD_PAUSE_ALL, m_pause.as_ptr());
                                AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
                                AppendMenuW(hmenu, auto_flags, CMD_AUTOSTART, m_auto.as_ptr());
                                AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
                                AppendMenuW(hmenu, MF_STRING, CMD_QUIT, m_quit.as_ptr());

                                let mut pt = Point::default();
                                GetCursorPos(&mut pt);
                                SetForegroundWindow(hwnd);
                                TrackPopupMenu(
                                    hmenu,
                                    TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                                    pt.x,
                                    pt.y,
                                    0,
                                    hwnd,
                                    null(),
                                );
                                DestroyMenu(hmenu);
                            }
                        }
                    }
                    0
                }
                WM_COMMAND => {
                    if !ptr.is_null() {
                        let st = &*ptr;
                        match w_param & 0xFFFF {
                            CMD_SHOW => {
                                show_and_focus_window_by_title(st.window_title);
                                let _ = st.tx.send(TrayCommand::ShowWindow);
                            }
                            CMD_IMPORT => {
                                show_and_focus_window_by_title(st.window_title);
                                let _ = st.tx.send(TrayCommand::OpenImport);
                            }
                            CMD_PAUSE_ALL => {
                                let _ = st.tx.send(TrayCommand::PauseAll);
                            }
                            CMD_AUTOSTART => {
                                let _ = st.tx.send(TrayCommand::ToggleAutostart);
                            }
                            CMD_QUIT => {
                                let _ = st.tx.send(TrayCommand::QuitApp);
                            }
                            _ => {}
                        }
                    }
                    0
                }
                WM_SHOW_BALLOON => {
                    if l_param != 0 && !ptr.is_null() {
                        let st = &*ptr;
                        let payload = Box::from_raw(l_param as *mut BalloonPayload);
                        let nid = NotifyIconDataW {
                            cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                            h_wnd: hwnd,
                            u_id: 1,
                            u_flags: NIF_INFO | NIF_ICON,
                            u_callback_message: WM_TRAY,
                            h_icon: st.h_icon,
                            sz_tip: [0u16; 128],
                            dw_state: 0,
                            dw_state_mask: 0,
                            sz_info: copy_wide_buf::<256>(&payload.body),
                            u_timeout_or_version: 4000,
                            sz_info_title: copy_wide_buf::<64>(&payload.title),
                            dw_info_flags: NIIF_INFO,
                            guid_item: Guid::default(),
                            h_balloon_icon: st.h_icon,
                        };
                        Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                    0
                }
                WM_CLOSE => {
                    let nid = NotifyIconDataW {
                        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                        h_wnd: hwnd,
                        u_id: 1,
                        u_flags: 0,
                        u_callback_message: 0,
                        h_icon: 0,
                        sz_tip: [0u16; 128],
                        dw_state: 0,
                        dw_state_mask: 0,
                        sz_info: [0u16; 256],
                        u_timeout_or_version: 0,
                        sz_info_title: [0u16; 64],
                        dw_info_flags: 0,
                        guid_item: Guid::default(),
                        h_balloon_icon: 0,
                    };
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                    DestroyWindow(hwnd);
                    0
                }
                WM_DESTROY => {
                    if !ptr.is_null() {
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                        let _ = Box::from_raw(ptr);
                    }
                    PostQuitMessage(0);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, w_param, l_param),
            }
        }
    }

    pub struct RuntimeTrayHandle {
        hwnd: std::sync::Arc<AtomicIsize>,
    }

    impl RuntimeTrayHandle {
        pub fn show_balloon(&self, title: &str, body: &str) {
            let h = self.hwnd.load(Ordering::Acquire);
            if h == 0 {
                return;
            }
            let boxed = Box::new(BalloonPayload {
                title: title.to_owned(),
                body: body.to_owned(),
            });
            let raw = Box::into_raw(boxed) as isize;
            unsafe {
                if PostMessageW(h, WM_SHOW_BALLOON, 0, raw) == 0 {
                    let _ = Box::from_raw(raw as *mut BalloonPayload);
                }
            }
        }

        pub fn shutdown(&self) {
            let h = self.hwnd.swap(0, Ordering::AcqRel);
            if h != 0 {
                unsafe {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
            }
        }
    }

    impl Drop for RuntimeTrayHandle {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    pub fn spawn_runtime_tray(
        window_title: &'static str,
        tx: UnboundedSender<TrayCommand>,
    ) -> RuntimeTrayHandle {
        let hwnd_slot = std::sync::Arc::new(AtomicIsize::new(0));
        let hwnd_bg = hwnd_slot.clone();
        let _ = std::thread::Builder::new()
            .name("cf-runtime-tray".into())
            .spawn(move || unsafe {
                let h_inst = GetModuleHandleW(null());
                let cls_name = to_wide("CartridgeFlowRuntimeTrayHost");
                let wc = WndClassW {
                    style: 0,
                    lpfn_wnd_proc: tray_wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: h_inst,
                    h_icon: 0,
                    h_cursor: 0,
                    hbr_background: 0,
                    lpsz_menu_name: null(),
                    lpsz_class_name: cls_name.as_ptr(),
                };
                RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    cls_name.as_ptr(),
                    cls_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    h_inst,
                    null_mut(),
                );
                if hwnd == 0 {
                    return;
                }
                let h_icon = LoadImageW(h_inst, 1 as *const u16, IMAGE_ICON, 16, 16, LR_SHARED);
                let st = Box::new(TrayState {
                    window_title,
                    tx,
                    h_icon,
                });
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(st) as isize);

                let nid = NotifyIconDataW {
                    cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
                    h_wnd: hwnd,
                    u_id: 1,
                    u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    u_callback_message: WM_TRAY,
                    h_icon,
                    sz_tip: copy_wide_buf::<128>("CartridgeFlow · 客户运行台（值班守护中）"),
                    dw_state: 0,
                    dw_state_mask: 0,
                    sz_info: [0u16; 256],
                    u_timeout_or_version: 0,
                    sz_info_title: [0u16; 64],
                    dw_info_flags: 0,
                    guid_item: Guid::default(),
                    h_balloon_icon: 0,
                };
                Shell_NotifyIconW(NIM_ADD, &nid);
                hwnd_bg.store(hwnd, Ordering::Release);

                let mut msg = Msg::default();
                while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            });
        RuntimeTrayHandle { hwnd: hwnd_slot }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayCommand;
    use tokio::sync::mpsc::UnboundedSender;

    pub struct SingleInstanceGuard;
    pub struct RuntimeTrayHandle;

    impl RuntimeTrayHandle {
        pub fn show_balloon(&self, _title: &str, _body: &str) {}
        pub fn shutdown(&self) {}
    }

    pub fn acquire_single_instance(_mutex_name: &str, _title: &str) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
    pub fn show_error_dialog(title: &str, msg: &str) {
        eprintln!("[{title}] {msg}");
    }
    pub fn hide_window_by_title(_title: &str) -> bool {
        false
    }
    pub fn show_and_focus_window_by_title(_title: &str) -> bool {
        false
    }
    pub fn sync_window_dark_titlebar(_window_title: &str, _dark: bool) {}
    pub fn is_windows_autostart_enabled(_value_name: &str) -> bool {
        false
    }
    pub fn set_windows_autostart(_value_name: &str, _enable: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn spawn_runtime_tray(
        _window_title: &'static str,
        _tx: UnboundedSender<TrayCommand>,
    ) -> RuntimeTrayHandle {
        RuntimeTrayHandle
    }
}

pub use imp::{
    RuntimeTrayHandle, SingleInstanceGuard, acquire_single_instance, hide_window_by_title,
    is_windows_autostart_enabled, set_windows_autostart, show_and_focus_window_by_title,
    show_error_dialog, spawn_runtime_tray, sync_window_dark_titlebar,
};
