use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

#[cfg(windows)]
pub struct TrayHandle {
    tray_hwnd: isize,
    ctx: egui::Context,
    hidden_in_tray: Arc<AtomicBool>,
    needs_snapshot_refresh: Arc<AtomicBool>,
    main_hwnd: Arc<AtomicIsize>,
    saved_pos: Arc<StdMutex<Option<(i32, i32)>>>,
    hide_gen: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(windows))]
pub struct TrayHandle;

impl TrayHandle {
    pub fn start(
        ctx: egui::Context,
        allow_exit: Arc<AtomicBool>,
        hidden_in_tray: Arc<AtomicBool>,
        needs_snapshot_refresh: Arc<AtomicBool>,
    ) -> Option<Self> {
        #[cfg(windows)]
        {
            win_tray::start_impl(ctx, allow_exit, hidden_in_tray, needs_snapshot_refresh)
        }
        #[cfg(not(windows))]
        {
            let _ = (ctx, allow_exit, hidden_in_tray, needs_snapshot_refresh);
            Some(Self)
        }
    }

    pub fn set_main_hwnd(&self, hwnd: isize) {
        #[cfg(windows)]
        {
            self.main_hwnd.store(hwnd, Ordering::SeqCst);
        }
        #[cfg(not(windows))]
        {
            let _ = hwnd;
        }
    }

    /// Hides the main window immediately from screen, taskbar, and Alt+Tab without
    /// triggering the eframe 0.29 / winit 0.30 hidden-window `ControlFlow::Poll` 100% CPU bug.
    /// Moves the window off-screen as a tool window first so any in-flight `eframe` repaint
    /// timer settles to `ControlFlow::Wait`, then issues `SW_HIDE` + working-set trim 650 ms later.
    pub fn hide_window_to_tray_safely(&self) {
        #[cfg(windows)]
        {
            let hwnd = self.main_hwnd.load(Ordering::SeqCst);
            win_tray::hide_to_tray_impl(
                hwnd,
                Arc::clone(&self.hidden_in_tray),
                Arc::clone(&self.saved_pos),
                Arc::clone(&self.hide_gen),
            );
        }
    }

    /// Restores the main window from the system tray (e.g. on incoming pairing request).
    pub fn restore_window(&self) {
        #[cfg(windows)]
        {
            win_tray::restore_main_window(
                &self.ctx,
                &self.hidden_in_tray,
                &self.needs_snapshot_refresh,
                &self.saved_pos,
                &self.hide_gen,
                self.main_hwnd.load(Ordering::SeqCst),
            );
        }
    }
}

pub fn trim_process_working_set() {
    #[cfg(windows)]
    {
        win_tray::trim_process_working_set_impl();
    }
}

pub fn get_clipboard_sequence_number() -> Option<u32> {
    #[cfg(windows)]
    {
        Some(win_tray::get_clipboard_sequence_number_impl())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
impl Drop for TrayHandle {
    fn drop(&mut self) {
        if self.tray_hwnd != 0 {
            win_tray::post_close_to_tray(self.tray_hwnd);
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub fn capture_current_thread_hwnd() -> isize {
    #[cfg(windows)]
    {
        win_tray::capture_current_thread_hwnd_impl()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn rgba_to_bgra_top_down(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgba.len());
    for chunk in rgba.as_chunks::<4>().0 {
        bgra.push(chunk[2]);
        bgra.push(chunk[1]);
        bgra.push(chunk[0]);
        bgra.push(chunk[3]);
    }
    bgra
}

pub fn encode_wide_fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut buf = [0u16; N];
    if N == 0 {
        return buf;
    }
    for (dst, ch) in buf[..N - 1].iter_mut().zip(text.encode_utf16()) {
        *dst = ch;
    }
    buf
}

#[cfg(windows)]
#[allow(clippy::upper_case_acronyms, clashing_extern_declarations)]
mod win_tray {
    use super::*;
    use crate::i18n::tr;
    use crate::icon::render_senkron_rgba;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::sync::mpsc;
    use std::time::Duration;

    const WM_NULL: u32 = 0x0000;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_APP: u32 = 0x8000;
    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;

    const HWND_MESSAGE: *mut c_void = -3isize as *mut c_void;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const GWL_EXSTYLE: i32 = -20;
    const GWLP_USERDATA: i32 = -21;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const WS_EX_APPWINDOW: isize = 0x0004_0000;
    const WS_EX_NOACTIVATE: isize = 0x0800_0000;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_SEPARATOR: u32 = 0x0000_0800;

    const TPM_RIGHTALIGN: u32 = 0x0008;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_NONOTIFY: u32 = 0x0080;
    const TPM_RETURNCMD: u32 = 0x0100;

    const ID_MENU_OPEN: u32 = 1001;
    const ID_MENU_QUIT: u32 = 1002;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: POINT,
    }

    #[repr(C)]
    struct WNDCLASSEXW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: *mut c_void,
    }

    #[repr(C)]
    struct ICONINFO {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: *mut c_void,
        hbm_color: *mut c_void,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: u32,
        hwnd: *mut c_void,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_timeout_or_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
        guid_item: GUID,
        h_balloon_icon: *mut c_void,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lpModuleName: *const u16) -> *mut c_void;
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetProcessWorkingSetSize(
            hProcess: *mut c_void,
            dwMinimumWorkingSetSize: usize,
            dwMaximumWorkingSetSize: usize,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateBitmap(
            nWidth: i32,
            nHeight: i32,
            nPlanes: u32,
            nBitCount: u32,
            lpBits: *const c_void,
        ) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> u16;
        fn UnregisterClassW(lpClassName: *const u16, hInstance: *mut c_void) -> i32;
        fn CreateWindowExW(
            dwExStyle: u32,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: u32,
            x: i32,
            y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: *mut c_void,
            hMenu: *mut c_void,
            hInstance: *mut c_void,
            lpParam: *mut c_void,
        ) -> *mut c_void;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wParam: usize, lParam: isize) -> isize;
        fn DestroyWindow(hwnd: *mut c_void) -> i32;
        fn GetMessageW(
            lpMsg: *mut MSG,
            hWnd: *mut c_void,
            wMsgFilterMin: u32,
            wMsgFilterMax: u32,
        ) -> i32;
        fn TranslateMessage(lpMsg: *const MSG) -> i32;
        fn DispatchMessageW(lpMsg: *const MSG) -> isize;
        fn PostQuitMessage(nExitCode: i32);
        fn PostMessageW(hwnd: *mut c_void, msg: u32, wParam: usize, lParam: isize) -> i32;
        fn RegisterWindowMessageW(lpString: *const u16) -> u32;
        fn LoadIconW(hInstance: *mut c_void, lpIconName: *const u16) -> *mut c_void;
        fn CreateIconIndirect(piconinfo: *const ICONINFO) -> *mut c_void;
        fn DestroyIcon(hIcon: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, nCmdShow: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn GetWindowRect(hwnd: *mut c_void, lpRect: *mut RECT) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            hWndInsertAfter: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            uFlags: u32,
        ) -> i32;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(
            hMenu: *mut c_void,
            uFlags: u32,
            uIDNewItem: usize,
            lpNewItem: *const u16,
        ) -> i32;
        fn TrackPopupMenu(
            hMenu: *mut c_void,
            uFlags: u32,
            x: i32,
            y: i32,
            nReserved: i32,
            hWnd: *mut c_void,
            prcRect: *const c_void,
        ) -> i32;
        fn DestroyMenu(hMenu: *mut c_void) -> i32;
        fn GetCursorPos(lpPoint: *mut POINT) -> i32;
        fn EnumThreadWindows(
            dwThreadId: u32,
            lpfn: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            lParam: isize,
        ) -> i32;
        fn GetWindowTextW(hwnd: *mut c_void, lpString: *mut u16, nMaxCount: i32) -> i32;
        fn SetWindowLongPtrW(hwnd: *mut c_void, nIndex: i32, dwNewLong: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: *mut c_void, nIndex: i32) -> isize;
        fn GetClipboardSequenceNumber() -> u32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dwMessage: u32, lpData: *const NOTIFYICONDATAW) -> i32;
    }

    struct TrayState {
        ctx: egui::Context,
        allow_exit: Arc<AtomicBool>,
        hidden_in_tray: Arc<AtomicBool>,
        needs_snapshot_refresh: Arc<AtomicBool>,
        main_hwnd: Arc<AtomicIsize>,
        saved_pos: Arc<StdMutex<Option<(i32, i32)>>>,
        hide_gen: Arc<AtomicU64>,
        hicon: *mut c_void,
        owns_icon: bool,
        taskbar_created_msg: u32,
        icon_added: bool,
    }

    fn encode_wide_vec(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn create_tray_icon(hinstance: *mut c_void) -> (*mut c_void, bool) {
        let embedded = LoadIconW(hinstance, std::ptr::without_provenance::<u16>(1));
        if !embedded.is_null() {
            return (embedded, false);
        }

        let size = 32i32;
        let rgba = render_senkron_rgba(size as u32);
        let bgra = rgba_to_bgra_top_down(&rgba);
        let hbm_color = CreateBitmap(size, size, 1, 32, bgra.as_ptr() as *const c_void);
        if hbm_color.is_null() {
            return (std::ptr::null_mut(), false);
        }

        let mask_stride_bytes = (((size + 15) / 16) * 2) as usize;
        let mask_bits = vec![0u8; mask_stride_bytes * (size as usize)];
        let hbm_mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as *const c_void);
        if hbm_mask.is_null() {
            let _ = DeleteObject(hbm_color);
            return (std::ptr::null_mut(), false);
        }

        let ii = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        (hicon, !hicon.is_null())
    }

    unsafe fn make_notify_data(hwnd: *mut c_void, hicon: *mut c_void) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hwnd = hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_TRAY_CALLBACK;
        nid.h_icon = hicon;
        nid.sz_tip = encode_wide_fixed::<128>("Senkron");
        nid
    }

    pub fn hide_to_tray_impl(
        main_hwnd: isize,
        hidden_in_tray: Arc<AtomicBool>,
        saved_pos: Arc<StdMutex<Option<(i32, i32)>>>,
        hide_gen: Arc<AtomicU64>,
    ) {
        let gen = hide_gen.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        hidden_in_tray.store(true, Ordering::SeqCst);

        if main_hwnd != 0 {
            let hwnd = main_hwnd as *mut c_void;
            unsafe {
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if GetWindowRect(hwnd, &mut rc) != 0 && rc.left > -10_000 && rc.top > -10_000 {
                    if let Ok(mut guard) = saved_pos.lock() {
                        *guard = Some((rc.left, rc.top));
                    }
                }
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let new_ex = (ex | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & !WS_EX_APPWINDOW;
                if new_ex != ex {
                    // Windows Explorer updates taskbar button visibility reliably when toggling
                    // WS_EX_TOOLWINDOW across SW_HIDE -> SW_SHOWNOACTIVATE. Keeping WS_VISIBLE=1
                    // off-screen at (-32000, -32000) ensures Windows still delivers WM_PAINT so
                    // eframe 0.29 / winit 0.30 always exits ControlFlow::Poll into ControlFlow::Wait (0% CPU).
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
                }
                let _ = SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    -32_000,
                    -32_000,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }

            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(750));
                if hidden_in_tray.load(Ordering::SeqCst)
                    && hide_gen.load(Ordering::SeqCst) == gen
                {
                    trim_process_working_set_impl();
                }
            });
        } else {
            trim_process_working_set_impl();
        }
    }

    pub fn restore_main_window(
        ctx: &egui::Context,
        hidden_in_tray: &AtomicBool,
        needs_snapshot_refresh: &AtomicBool,
        saved_pos: &StdMutex<Option<(i32, i32)>>,
        hide_gen: &AtomicU64,
        main_hwnd: isize,
    ) {
        hide_gen.fetch_add(1, Ordering::SeqCst);
        hidden_in_tray.store(false, Ordering::SeqCst);
        needs_snapshot_refresh.store(true, Ordering::SeqCst);

        if main_hwnd != 0 {
            let hwnd = main_hwnd as *mut c_void;
            let (rx, ry) = saved_pos
                .lock()
                .ok()
                .and_then(|g| *g)
                .unwrap_or((120, 80));
            unsafe {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let new_ex = (ex & !(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) | WS_EX_APPWINDOW;
                if new_ex != ex {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
                }
                let _ = SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    rx,
                    ry,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn trigger_quit(
        ctx: &egui::Context,
        allow_exit: &AtomicBool,
        hidden_in_tray: &AtomicBool,
        hide_gen: &AtomicU64,
        main_hwnd: isize,
    ) {
        hide_gen.fetch_add(1, Ordering::SeqCst);
        hidden_in_tray.store(false, Ordering::SeqCst);
        allow_exit.store(true, Ordering::SeqCst);
        if main_hwnd != 0 {
            unsafe {
                let _ = ShowWindow(main_hwnd as *mut c_void, SW_SHOW);
                let _ = PostMessageW(main_hwnd as *mut c_void, WM_CLOSE, 0, 0);
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }

    unsafe fn show_context_menu(tray_hwnd: *mut c_void, state: &TrayState) {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let open_label = encode_wide_vec(tr("Senkron'u Aç", "Open Senkron"));
        let quit_label = encode_wide_vec(tr("Çıkış", "Quit"));
        let _ = AppendMenuW(hmenu, MF_STRING, ID_MENU_OPEN as usize, open_label.as_ptr());
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
        let _ = AppendMenuW(hmenu, MF_STRING, ID_MENU_QUIT as usize, quit_label.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(tray_hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            tray_hwnd,
            std::ptr::null(),
        ) as u32;
        let _ = DestroyMenu(hmenu);
        let _ = PostMessageW(tray_hwnd, WM_NULL, 0, 0);

        match cmd {
            ID_MENU_OPEN => {
                restore_main_window(
                    &state.ctx,
                    &state.hidden_in_tray,
                    &state.needs_snapshot_refresh,
                    &state.saved_pos,
                    &state.hide_gen,
                    state.main_hwnd.load(Ordering::SeqCst),
                );
            }
            ID_MENU_QUIT => {
                trigger_quit(
                    &state.ctx,
                    &state.allow_exit,
                    &state.hidden_in_tray,
                    &state.hide_gen,
                    state.main_hwnd.load(Ordering::SeqCst),
                );
            }
            _ => {}
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                let nid = make_notify_data(hwnd, state.hicon);
                state.icon_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
                return 0;
            }
            match msg {
                WM_TRAY_CALLBACK => {
                    let event_code = (l_param as usize & 0xFFFF) as u32;
                    match event_code {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                            restore_main_window(
                                &state.ctx,
                                &state.hidden_in_tray,
                                &state.needs_snapshot_refresh,
                                &state.saved_pos,
                                &state.hide_gen,
                                state.main_hwnd.load(Ordering::SeqCst),
                            );
                            return 0;
                        }
                        WM_RBUTTONUP | WM_CONTEXTMENU => {
                            show_context_menu(hwnd, state);
                            return 0;
                        }
                        _ => {}
                    }
                }
                WM_CLOSE => {
                    let _ = DestroyWindow(hwnd);
                    return 0;
                }
                WM_DESTROY => {
                    if state.icon_added {
                        let nid = make_notify_data(hwnd, state.hicon);
                        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                        state.icon_added = false;
                    }
                    if state.owns_icon && !state.hicon.is_null() {
                        let _ = DestroyIcon(state.hicon);
                        state.hicon = std::ptr::null_mut();
                    }
                    let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                    PostQuitMessage(0);
                    return 0;
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    unsafe extern "system" fn enum_thread_hwnd_proc(hwnd: *mut c_void, l_param: isize) -> i32 {
        let mut buf = [0u16; 64];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title.starts_with("Senkron") {
                let out = &mut *(l_param as *mut isize);
                *out = hwnd as isize;
                return 0;
            }
        }
        1
    }

    pub fn capture_current_thread_hwnd_impl() -> isize {
        let mut found = 0isize;
        unsafe {
            let tid = GetCurrentThreadId();
            let _ = EnumThreadWindows(tid, enum_thread_hwnd_proc, &mut found as *mut isize as isize);
        }
        found
    }

    pub fn trim_process_working_set_impl() {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    pub fn get_clipboard_sequence_number_impl() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn post_close_to_tray(tray_hwnd: isize) {
        if tray_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(tray_hwnd as *mut c_void, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn start_impl(
        ctx: egui::Context,
        allow_exit: Arc<AtomicBool>,
        hidden_in_tray: Arc<AtomicBool>,
        needs_snapshot_refresh: Arc<AtomicBool>,
    ) -> Option<TrayHandle> {
        let main_hwnd = Arc::new(AtomicIsize::new(0));
        let saved_pos = Arc::new(StdMutex::new(None));
        let hide_gen = Arc::new(AtomicU64::new(0));

        let ctx_thread = ctx.clone();
        let hidden_thread = Arc::clone(&hidden_in_tray);
        let refresh_thread = Arc::clone(&needs_snapshot_refresh);
        let main_hwnd_thread = Arc::clone(&main_hwnd);
        let saved_pos_thread = Arc::clone(&saved_pos);
        let hide_gen_thread = Arc::clone(&hide_gen);
        let (tx, rx) = mpsc::sync_channel::<isize>(1);

        let thread = std::thread::Builder::new()
            .name("senkron_tray".to_string())
            .spawn(move || unsafe {
                let hinstance = GetModuleHandleW(std::ptr::null());
                let class_name = encode_wide_vec("SenkronTrayMsgWndClass");
                let wc = WNDCLASSEXW {
                    cb_size: size_of::<WNDCLASSEXW>() as u32,
                    style: 0,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinstance,
                    h_icon: std::ptr::null_mut(),
                    h_cursor: std::ptr::null_mut(),
                    hbr_background: std::ptr::null_mut(),
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                    h_icon_sm: std::ptr::null_mut(),
                };
                let _ = RegisterClassExW(&wc);

                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    hinstance,
                    std::ptr::null_mut(),
                );
                if hwnd.is_null() {
                    let _ = tx.send(0);
                    let _ = UnregisterClassW(class_name.as_ptr(), hinstance);
                    return;
                }

                let (hicon, owns_icon) = create_tray_icon(hinstance);
                let taskbar_msg_name = encode_wide_vec("TaskbarCreated");
                let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());

                let mut state = Box::new(TrayState {
                    ctx: ctx_thread,
                    allow_exit,
                    hidden_in_tray: hidden_thread,
                    needs_snapshot_refresh: refresh_thread,
                    main_hwnd: main_hwnd_thread,
                    saved_pos: saved_pos_thread,
                    hide_gen: hide_gen_thread,
                    hicon,
                    owns_icon,
                    taskbar_created_msg,
                    icon_added: false,
                });

                let nid = make_notify_data(hwnd, state.hicon);
                state.icon_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;

                let state_ptr = Box::into_raw(state);
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

                let _ = tx.send(hwnd as isize);

                let mut msg: MSG = zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    let _ = TranslateMessage(&msg);
                    let _ = DispatchMessageW(&msg);
                }

                let _ = UnregisterClassW(class_name.as_ptr(), hinstance);
            })
            .ok()?;

        let tray_hwnd = rx.recv().unwrap_or(0);
        if tray_hwnd == 0 {
            let _ = thread.join();
            return None;
        }

        Some(TrayHandle {
            tray_hwnd,
            ctx,
            hidden_in_tray,
            needs_snapshot_refresh,
            main_hwnd,
            saved_pos,
            hide_gen,
            thread: Some(thread),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_to_bgra_swaps_red_and_blue_channels() {
        let rgba = [10u8, 20, 30, 255, 200, 90, 50, 128];
        let bgra = rgba_to_bgra_top_down(&rgba);
        assert_eq!(bgra, vec![30, 20, 10, 255, 50, 90, 200, 128]);
    }

    #[test]
    fn encode_wide_fixed_null_terminates_and_truncates() {
        let short = encode_wide_fixed::<16>("Senkron");
        assert_eq!(short[0], b'S' as u16);
        assert_eq!(short[6], b'n' as u16);
        assert_eq!(short[7], 0);
        assert_eq!(short[15], 0);

        let trunc = encode_wide_fixed::<4>("ABCDEF");
        assert_eq!(trunc, [b'A' as u16, b'B' as u16, b'C' as u16, 0]);
    }

    #[test]
    fn trim_process_working_set_runs_safely() {
        trim_process_working_set();
    }
}
