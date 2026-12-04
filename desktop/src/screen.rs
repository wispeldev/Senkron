use crate::protocol::{
    fnv1a_sampled_bgra, map_norm_to_virtual_desktop, mix_cursor_into_frame_hash, CaptureRect,
    RemoteInputEvent,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub id: String,
    pub device_name: String,
    pub label: String,
    pub rect: CaptureRect,
    pub is_primary: bool,
}

static SECOND_DISPLAY_EXTEND_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static SECOND_DISPLAY_EXTEND_EPOCH: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
static SMOOTH_EDGE_AUTO_ENABLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
static SAVED_DOCK_MOVING_STATE: std::sync::Mutex<Option<(bool, bool)>> =
    std::sync::Mutex::new(None);

/// Disables Windows sticky monitor-edge docking (`SPI_SETDOCKMOVING=0`) and Snap Assist edge barrier
/// (`SPI_SETWINARRANGING=0`) during Extended 2nd Display sessions while preserving prior user settings.
pub fn apply_smooth_edge_crossing() -> bool {
    if let Ok(mut saved) = SAVED_DOCK_MOVING_STATE.lock() {
        if saved.is_none() {
            *saved = Some((get_dock_moving_enabled(), get_win_arranging_enabled()));
        }
    }
    let _ = set_dock_moving_session(false);
    let _ = set_win_arranging_session(false);
    !get_dock_moving_enabled() && !get_win_arranging_enabled()
}

/// Restores Windows' original `SPI_SETDOCKMOVING` and `SPI_SETWINARRANGING` states saved prior to smoothing.
pub fn restore_smooth_edge_crossing() {
    let orig = SAVED_DOCK_MOVING_STATE
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some((orig_dock, orig_win_arranging)) = orig {
        let _ = set_dock_moving_session(orig_dock);
        let _ = set_win_arranging_session(orig_win_arranging);
    }
}

/// Toggles automatic smooth monitor-edge crossing during Extended 2nd Display sessions.
pub fn set_smooth_edge_auto_enabled(enabled: bool) -> bool {
    SMOOTH_EDGE_AUTO_ENABLED.store(enabled, std::sync::atomic::Ordering::SeqCst);
    if enabled {
        if SECOND_DISPLAY_EXTEND_ACTIVE.load(std::sync::atomic::Ordering::SeqCst)
            || monitors_are_extended(&list_monitors())
        {
            apply_smooth_edge_crossing()
        } else {
            true
        }
    } else {
        restore_smooth_edge_crossing();
        if !get_dock_moving_enabled() {
            let _ = set_dock_moving_session(true);
        }
        if !get_win_arranging_enabled() {
            let _ = set_win_arranging_session(true);
        }
        true
    }
}

pub fn monitors_are_extended(monitors: &[MonitorInfo]) -> bool {
    let Some(primary) = monitors.iter().find(|m| m.is_primary) else {
        return false;
    };
    monitors.iter().any(|m| {
        !m.is_primary
            && (m.rect.left != primary.rect.left
                || m.rect.top != primary.rect.top
                || m.rect.width != primary.rect.width
                || m.rect.height != primary.rect.height)
    })
}

pub fn begin_second_display_extend_guard() -> u64 {
    let epoch = SECOND_DISPLAY_EXTEND_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    SECOND_DISPLAY_EXTEND_ACTIVE.store(true, std::sync::atomic::Ordering::SeqCst);
    if SMOOTH_EDGE_AUTO_ENABLED.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = apply_smooth_edge_crossing();
    }
    epoch
}

pub fn switch_display_extend() {
    if SMOOTH_EDGE_AUTO_ENABLED.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = apply_smooth_edge_crossing();
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("DisplaySwitch.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .arg("/extend")
            .spawn();
    }
}

pub fn switch_display_internal() {
    restore_smooth_edge_crossing();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("DisplaySwitch.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .arg("/internal")
            .spawn();
    }
}

pub fn restore_internal_display_for_epoch(epoch: u64) {
    if SECOND_DISPLAY_EXTEND_EPOCH.load(std::sync::atomic::Ordering::SeqCst) == epoch
        && SECOND_DISPLAY_EXTEND_ACTIVE.swap(false, std::sync::atomic::Ordering::SeqCst)
    {
        restore_smooth_edge_crossing();
        switch_display_internal();
    }
}

pub fn restore_internal_display_if_needed() {
    SECOND_DISPLAY_EXTEND_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if SECOND_DISPLAY_EXTEND_ACTIVE.swap(false, std::sync::atomic::Ordering::SeqCst) {
        restore_smooth_edge_crossing();
        switch_display_internal();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub rect: CaptureRect,
    pub is_minimized: bool,
}

pub fn pack_win32_lparam(x: i32, y: i32) -> isize {
    let lx = x.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16 as usize;
    let ly = y.clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16 as usize;
    ((ly << 16) | lx) as isize
}

pub fn pack_mousewheel_wparam(delta_units: i16) -> usize {
    (delta_units as u16 as usize) << 16
}

pub fn pack_htclient_msg_lparam(msg: u32) -> isize {
    (((msg as usize) << 16) | 1usize) as isize
}

#[derive(Debug, Clone)]
pub struct WindowThumbnail {
    pub info: WindowInfo,
    pub thumb_width: u32,
    pub thumb_height: u32,
    pub rgba: Vec<u8>,
}

pub enum ScreenStreamCaptureOutput {
    Unchanged(u64),
    Frame {
        codec: u8,
        is_hardware: bool,
        width: u16,
        height: u16,
        payload: Vec<u8>,
        hash: u64,
        rect: CaptureRect,
    },
}

#[cfg(windows)]
#[allow(clippy::upper_case_acronyms)]
mod win32 {
    use super::*;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::Once;

    const SM_XVIRTUALSCREEN: i32 = 76;
    const SM_YVIRTUALSCREEN: i32 = 77;
    const SM_CXVIRTUALSCREEN: i32 = 78;
    const SM_CYVIRTUALSCREEN: i32 = 79;
    const SRCCOPY: u32 = 0x00CC_0020;
    const DIB_RGB_COLORS: u32 = 0;
    const BI_RGB: u32 = 0;
    const MONITORINFOF_PRIMARY: u32 = 1;
    const GWL_EXSTYLE: i32 = -20;
    const PW_RENDERFULLCONTENT: u32 = 2;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const DWMWA_CLOAKED: u32 = 14;
    const CURSOR_SHOWING: u32 = 0x0000_0001;
    const DI_NORMAL: u32 = 0x0003;

    const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;
    const DM_PELSWIDTH: u32 = 0x0008_0000;
    const DM_PELSHEIGHT: u32 = 0x0010_0000;
    const DM_DISPLAYFREQUENCY: u32 = 0x0040_0000;
    const CDS_UPDATEREGISTRY: u32 = 0x0000_0001;
    const DISP_CHANGE_SUCCESSFUL: i32 = 0;

    const INPUT_MOUSE: u32 = 0;
    const INPUT_KEYBOARD: u32 = 1;

    const MOUSEEVENTF_MOVE: u32 = 0x0001;
    const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
    const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
    const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
    const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
    const MOUSEEVENTF_WHEEL: u32 = 0x0800;
    const MOUSEEVENTF_VIRTUALDESK: u32 = 0x4000;
    const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;

    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;

    const VK_BACK: u16 = 0x08;
    const VK_TAB: u16 = 0x09;
    const VK_RETURN: u16 = 0x0D;

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_APPWINDOW: u32 = 0x0004_0000;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const SW_RESTORE: i32 = 9;
    const CWP_SKIPINVISIBLE: u32 = 0x0001;
    const CWP_SKIPDISABLED: u32 = 0x0002;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_CHAR: u32 = 0x0102;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    const MK_LBUTTON: usize = 0x0001;
    const MK_RBUTTON: usize = 0x0002;
    const LWA_ALPHA: u32 = 0x0000_0002;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    const WM_CLOSE: u32 = 0x0010;
    const WM_DESTROY: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const HWND_TOPMOST: isize = -1;
    const COLOR_WINDOWTEXT: i32 = 8;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CURSORINFO {
        cb_size: u32,
        flags: u32,
        h_cursor: *mut c_void,
        pt_screen_pos: POINT,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ICONINFO {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: *mut c_void,
        hbm_color: *mut c_void,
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
    #[derive(Clone, Copy)]
    struct WINDOWPLACEMENT {
        length: u32,
        flags: u32,
        show_cmd: u32,
        pt_min_position: POINT,
        pt_max_position: POINT,
        rc_normal_position: RECT,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MONITORINFOEXW {
        cb_size: u32,
        rc_monitor: RECT,
        rc_work: RECT,
        dw_flags: u32,
        sz_device: [u16; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct DEVMODEW {
        dm_device_name: [u16; 32],
        dm_spec_version: u16,
        dm_driver_version: u16,
        dm_size: u16,
        dm_driver_extra: u16,
        dm_fields: u32,
        dm_position: POINT,
        dm_display_orientation: u32,
        dm_display_fixed_output: u32,
        dm_color: i16,
        dm_duplex: i16,
        dm_y_resolution: i16,
        dm_tt_option: i16,
        dm_collate: i16,
        dm_form_name: [u16; 32],
        dm_log_pixels: u16,
        dm_bits_per_pel: u32,
        dm_pels_width: u32,
        dm_pels_height: u32,
        dm_display_flags: u32,
        dm_display_frequency: u32,
        dm_icm_method: u32,
        dm_icm_intent: u32,
        dm_media_type: u32,
        dm_dither_type: u32,
        dm_reserved1: u32,
        dm_reserved2: u32,
        dm_panning_width: u32,
        dm_panning_height: u32,
    }

    const _: () = assert!(size_of::<DEVMODEW>() == 220);

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct BITMAPINFOHEADER {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RGBQUAD {
        rgb_blue: u8,
        rgb_green: u8,
        rgb_red: u8,
        rgb_reserved: u8,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct BITMAPINFO {
        bmi_header: BITMAPINFOHEADER,
        bmi_colors: [RGBQUAD; 1],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HARDWAREINPUT {
        u_msg: u32,
        w_param_l: u16,
        w_param_h: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion {
        mi: MOUSEINPUT,
        ki: KEYBDINPUT,
        hi: HARDWAREINPUT,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct INPUT {
        r#type: u32,
        u: InputUnion,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MSG {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[repr(C)]
    struct WNDCLASSW {
        style: u32,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[cfg(target_arch = "x86_64")]
    const _: () = assert!(size_of::<INPUT>() == 40);

    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
        fn SendInput(c_inputs: u32, p_inputs: *const INPUT, cb_size: i32) -> u32;
        fn RegisterClassW(lp_wnd_class: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            hwnd_parent: *mut c_void,
            h_menu: *mut c_void,
            h_instance: *mut c_void,
            lp_param: *mut c_void,
        ) -> *mut c_void;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn PostQuitMessage(n_exit_code: i32);
        fn PostMessageW(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn GetMessageW(lp_msg: *mut MSG, hwnd: *mut c_void, min_f: u32, max_f: u32) -> i32;
        fn TranslateMessage(lp_msg: *const MSG) -> i32;
        fn DispatchMessageW(lp_msg: *const MSG) -> isize;
        fn SetLayeredWindowAttributes(hwnd: *mut c_void, cr_key: u32, b_alpha: u8, dw_flags: u32) -> i32;
        fn SetWindowDisplayAffinity(hwnd: *mut c_void, dw_affinity: u32) -> i32;
        fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn EnumDisplayMonitors(
            hdc: *mut c_void,
            lprc_clip: *const RECT,
            lpfn_enum: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut RECT, isize) -> i32,
            dw_data: isize,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MONITORINFOEXW) -> i32;
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut c_void,
            f_win_ini: u32,
        ) -> i32;
        fn EnumDisplaySettingsW(
            lpsz_device_name: *const u16,
            i_mode_num: u32,
            lp_dev_mode: *mut DEVMODEW,
        ) -> i32;
        fn ChangeDisplaySettingsExW(
            lpsz_device_name: *const u16,
            lp_dev_mode: *mut DEVMODEW,
            hwnd: *mut c_void,
            dwflags: u32,
            lparam: *mut c_void,
        ) -> i32;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            lparam: isize,
        ) -> i32;
        fn IsWindow(hwnd: *mut c_void) -> i32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn GetWindowLongW(hwnd: *mut c_void, n_index: i32) -> i32;
        fn GetWindowTextLengthW(hwnd: *mut c_void) -> i32;
        fn GetWindowTextW(hwnd: *mut c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowRect(hwnd: *mut c_void, lp_rect: *mut RECT) -> i32;
        fn GetWindowPlacement(hwnd: *mut c_void, lpwndpl: *mut WINDOWPLACEMENT) -> i32;
        fn ShowWindow(hwnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn ScreenToClient(hwnd: *mut c_void, lp_point: *mut POINT) -> i32;
        fn ChildWindowFromPointEx(hwnd_parent: *mut c_void, pt: POINT, flags: u32) -> *mut c_void;
        fn GetCursorPos(lp_point: *mut POINT) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn PrintWindow(hwnd: *mut c_void, hdc_blt: *mut c_void, n_flags: u32) -> i32;
        fn GetCursorInfo(pci: *mut CURSORINFO) -> i32;
        fn GetIconInfo(h_icon: *mut c_void, piconinfo: *mut ICONINFO) -> i32;
        fn DrawIconEx(
            hdc: *mut c_void,
            x_left: i32,
            y_top: i32,
            h_icon: *mut c_void,
            cx_width: i32,
            cy_width: i32,
            istep_if_ani_cur: u32,
            hbr_flicker_free_draw: *mut c_void,
            di_flags: u32,
        ) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *mut c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn CreateCompatibleBitmap(hdc: *mut c_void, cx: i32, cy: i32) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
        fn GetStockObject(i: i32) -> *mut c_void;
        fn BitBlt(
            hdc: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdc_src: *mut c_void,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> i32;
        fn GetDIBits(
            hdc: *mut c_void,
            hbm: *mut c_void,
            start: u32,
            c_lines: u32,
            lpv_bits: *mut c_void,
            lpbmi: *mut BITMAPINFO,
            usage: u32,
        ) -> i32;
        fn CreateDIBSection(
            hdc: *mut c_void,
            lpbmi: *const BITMAPINFO,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn GdiFlush() -> i32;
    }

    struct DcGuard(*mut c_void, *mut c_void);
    impl Drop for DcGuard {
        fn drop(&mut self) {
            if !self.1.is_null() {
                unsafe {
                    ReleaseDC(self.0, self.1);
                }
            }
        }
    }

    struct MemDcGuard(*mut c_void);
    impl Drop for MemDcGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteDC(self.0);
                }
            }
        }
    }

    struct BitmapGuard(*mut c_void);
    impl Drop for BitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DeleteObject(self.0);
                }
            }
        }
    }

    pub fn virtual_screen_rect() -> CaptureRect {
        unsafe {
            CaptureRect {
                left: GetSystemMetrics(SM_XVIRTUALSCREEN),
                top: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
            }
        }
    }

    static PC_DIMMED: AtomicBool = AtomicBool::new(false);
    static DIM_OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static DIM_SPAWNING: AtomicBool = AtomicBool::new(false);
    static DIM_CLASS_REG: Once = Once::new();

    unsafe extern "system" fn dim_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    fn spawn_dim_overlay_window() {
        let existing = DIM_OVERLAY_HWND.load(Ordering::SeqCst);
        if existing != 0 {
            let vr = virtual_screen_rect();
            unsafe {
                let _ = SetWindowPos(
                    existing as *mut c_void,
                    HWND_TOPMOST as *mut c_void,
                    vr.left,
                    vr.top,
                    vr.width,
                    vr.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            return;
        }
        if DIM_SPAWNING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        std::thread::spawn(|| unsafe {
            let class_name: Vec<u16> = "SenkronDimOverlay\0".encode_utf16().collect();
            DIM_CLASS_REG.call_once(|| {
                let black_brush = GetStockObject(4 /* BLACK_BRUSH */);
                let wc = WNDCLASSW {
                    style: 0,
                    lpfn_wnd_proc: Some(dim_wnd_proc),
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: std::ptr::null_mut(),
                    h_icon: std::ptr::null_mut(),
                    h_cursor: std::ptr::null_mut(),
                    hbr_background: if black_brush.is_null() {
                        GetStockObject(COLOR_WINDOWTEXT)
                    } else {
                        black_brush
                    },
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                };
                let _ = RegisterClassW(&wc);
            });

            let vr = virtual_screen_rect();
            let vw = vr.width.max(640);
            let vh = vr.height.max(480);

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP | WS_VISIBLE,
                vr.left,
                vr.top,
                vw,
                vh,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                DIM_SPAWNING.store(false, Ordering::SeqCst);
                return;
            }
            let _ = SetLayeredWindowAttributes(hwnd, 0, 242, LWA_ALPHA);
            // Exclude from BitBlt/PrintWindow capture so remote streaming remains 100% bright!
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST as *mut c_void,
                vr.left,
                vr.top,
                vw,
                vh,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            DIM_OVERLAY_HWND.store(hwnd as isize, Ordering::SeqCst);
            DIM_SPAWNING.store(false, Ordering::SeqCst);
            if !PC_DIMMED.load(Ordering::SeqCst) {
                let raw = DIM_OVERLAY_HWND.swap(0, Ordering::SeqCst);
                if raw != 0 {
                    let _ = PostMessageW(raw as *mut c_void, WM_CLOSE, 0, 0);
                }
            }

            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            DIM_OVERLAY_HWND.store(0, Ordering::SeqCst);
        });
    }

    fn close_dim_overlay_window() {
        let raw = DIM_OVERLAY_HWND.swap(0, Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(raw as *mut c_void, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn set_pc_screen_dim(dimmed: bool) -> bool {
        if dimmed {
            PC_DIMMED.store(true, Ordering::SeqCst);
            spawn_dim_overlay_window();
            true
        } else {
            restore_pc_screen_dim();
            false
        }
    }

    pub fn toggle_pc_screen_dim() -> bool {
        let next = !PC_DIMMED.load(Ordering::SeqCst);
        set_pc_screen_dim(next)
    }

    pub fn restore_pc_screen_dim() {
        PC_DIMMED.store(false, Ordering::SeqCst);
        close_dim_overlay_window();
    }

    fn utf16_slice_to_string(slice: &[u16]) -> String {
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        String::from_utf16_lossy(&slice[..end]).trim().to_string()
    }

    unsafe extern "system" fn enum_monitors_cb(
        hmonitor: *mut c_void,
        _hdc: *mut c_void,
        _lprc: *mut RECT,
        dw_data: isize,
    ) -> i32 {
        let out = &mut *(dw_data as *mut Vec<MonitorInfo>);
        let mut mi: MONITORINFOEXW = zeroed();
        mi.cb_size = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmonitor, &mut mi) != 0 {
            let device_name = utf16_slice_to_string(&mi.sz_device);
            let is_primary = (mi.dw_flags & MONITORINFOF_PRIMARY) != 0;
            let width = (mi.rc_monitor.right - mi.rc_monitor.left).max(1);
            let height = (mi.rc_monitor.bottom - mi.rc_monitor.top).max(1);
            let idx = out.len() + 1;
            let suffix = if is_primary { "Ana Ekran" } else { "Ekran 2" };
            out.push(MonitorInfo {
                id: if device_name.is_empty() {
                    format!("MONITOR_{idx}")
                } else {
                    device_name.clone()
                },
                device_name,
                label: format!("Ekran {idx} ({width}x{height} · {suffix})"),
                rect: CaptureRect {
                    left: mi.rc_monitor.left,
                    top: mi.rc_monitor.top,
                    width,
                    height,
                },
                is_primary,
            });
        }
        1
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                enum_monitors_cb,
                (&mut monitors as *mut Vec<MonitorInfo>) as isize,
            );
        }
        if monitors.is_empty() {
            let vr = virtual_screen_rect();
            monitors.push(MonitorInfo {
                id: "\\\\.\\DISPLAY1".to_string(),
                device_name: "\\\\.\\DISPLAY1".to_string(),
                label: format!("Ekran 1 ({}x{} · Ana Ekran)", vr.width, vr.height),
                rect: vr,
                is_primary: true,
            });
        }
        monitors
    }

    /// Sets the resolution (and refresh rate, falling back without frequency if rejected)
    /// for a specific Windows display device via EnumDisplaySettingsW + ChangeDisplaySettingsExW.
    pub fn set_monitor_resolution(
        device_name: &str,
        width: u32,
        height: u32,
        hz: u32,
    ) -> Result<(), String> {
        let dev_w: Vec<u16> = device_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let dev_ptr = if device_name.trim().is_empty() {
            std::ptr::null()
        } else {
            dev_w.as_ptr()
        };

        unsafe {
            let mut dm: DEVMODEW = zeroed();
            dm.dm_size = size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(dev_ptr, ENUM_CURRENT_SETTINGS, &mut dm) == 0
                && EnumDisplaySettingsW(dev_ptr, 0, &mut dm) == 0
            {
                return Err(format!("Ekran ayarları okunamadı: {device_name}"));
            }

            dm.dm_pels_width = width;
            dm.dm_pels_height = height;
            if hz > 0 {
                dm.dm_display_frequency = hz;
                dm.dm_fields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
                let res = ChangeDisplaySettingsExW(
                    dev_ptr,
                    &mut dm,
                    std::ptr::null_mut(),
                    CDS_UPDATEREGISTRY,
                    std::ptr::null_mut(),
                );
                if res == DISP_CHANGE_SUCCESSFUL {
                    return Ok(());
                }
            }

            dm.dm_fields = DM_PELSWIDTH | DM_PELSHEIGHT;
            dm.dm_display_frequency = 0;
            let res = ChangeDisplaySettingsExW(
                dev_ptr,
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY,
                std::ptr::null_mut(),
            );
            if res == DISP_CHANGE_SUCCESSFUL {
                Ok(())
            } else {
                Err(format!(
                    "{device_name} çözünürlüğü {width}x{height} yapılamadı (kod {res})"
                ))
            }
        }
    }

    unsafe extern "system" fn enum_windows_cb(hwnd: *mut c_void, lparam: isize) -> i32 {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let is_minimized = IsIconic(hwnd) != 0;
        let mut pid: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return 1;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW) != 0 && (ex_style & WS_EX_APPWINDOW) == 0 {
            return 1;
        }
        let mut cloaked: u32 = 0;
        let dwm_hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32) as *mut c_void,
            size_of::<u32>() as u32,
        );
        if dwm_hr == 0 && cloaked != 0 {
            return 1;
        }
        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (title_len as usize) + 2];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let title = utf16_slice_to_string(&buf[..copied as usize]);
        if title.is_empty()
            || title == "Program Manager"
            || title == "Default IME"
            || title == "MSCTFIME UI"
            || title == "SenkronDimOverlay"
            || title == "Windows Input Experience"
        {
            return 1;
        }
        let mut wr: RECT = zeroed();
        if is_minimized {
            let mut wp: WINDOWPLACEMENT = zeroed();
            wp.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(hwnd, &mut wp) != 0
                && wp.rc_normal_position.right > wp.rc_normal_position.left
                && wp.rc_normal_position.bottom > wp.rc_normal_position.top
            {
                wr = wp.rc_normal_position;
            } else if GetWindowRect(hwnd, &mut wr) == 0 {
                return 1;
            }
        } else if GetWindowRect(hwnd, &mut wr) == 0 {
            return 1;
        }
        let width = wr.right - wr.left;
        let height = wr.bottom - wr.top;
        if width < 160 || height < 120 {
            return 1;
        }
        let out = &mut *(lparam as *mut Vec<WindowInfo>);
        out.push(WindowInfo {
            hwnd: hwnd as isize,
            pid,
            title,
            rect: CaptureRect {
                left: wr.left,
                top: wr.top,
                width,
                height,
            },
            is_minimized,
        });
        1
    }

    pub fn list_capturable_windows() -> Vec<WindowInfo> {
        let mut windows: Vec<WindowInfo> = Vec::new();
        unsafe {
            let _ = EnumWindows(
                enum_windows_cb,
                (&mut windows as *mut Vec<WindowInfo>) as isize,
            );
        }
        windows
    }

    struct CursorPlacement {
        h_cursor: *mut c_void,
        local_x: i32,
        local_y: i32,
        draw_x: i32,
        draw_y: i32,
    }

    unsafe fn query_cursor_in_rect(rect: CaptureRect) -> Option<CursorPlacement> {
        let mut ci: CURSORINFO = zeroed();
        ci.cb_size = size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut ci) == 0 || (ci.flags & CURSOR_SHOWING) == 0 || ci.h_cursor.is_null()
        {
            return None;
        }
        let sx = ci.pt_screen_pos.x;
        let sy = ci.pt_screen_pos.y;
        if sx < rect.left
            || sx >= rect.left + rect.width
            || sy < rect.top
            || sy >= rect.top + rect.height
        {
            return None;
        }
        let mut ii: ICONINFO = zeroed();
        let (hx, hy) = if GetIconInfo(ci.h_cursor, &mut ii) != 0 {
            let _mask_guard = BitmapGuard(ii.hbm_mask);
            let _color_guard = BitmapGuard(ii.hbm_color);
            (ii.x_hotspot as i32, ii.y_hotspot as i32)
        } else {
            (0, 0)
        };
        let lx = sx - rect.left;
        let ly = sy - rect.top;
        Some(CursorPlacement {
            h_cursor: ci.h_cursor,
            local_x: lx,
            local_y: ly,
            draw_x: lx - hx,
            draw_y: ly - hy,
        })
    }

    /// Draws the real Windows mouse cursor onto `mem_dc` if it lies inside `rect`,
    /// freeing ICONINFO GDI bitmaps safely, and returns `(visible, local_x, local_y)`.
    unsafe fn draw_cursor_into_dc(mem_dc: *mut c_void, rect: CaptureRect) -> (bool, i32, i32) {
        let Some(cp) = query_cursor_in_rect(rect) else {
            return (false, 0, 0);
        };
        let _ = DrawIconEx(
            mem_dc,
            cp.draw_x,
            cp.draw_y,
            cp.h_cursor,
            0,
            0,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        );
        (true, cp.local_x, cp.local_y)
    }

    const CURSOR_PATCH_SIZE: i32 = 64;

    /// Persistent 64x64 top-down 32-bpp DIB section cache for compositing the real Windows
    /// mouse cursor onto DXGI frames with zero per-frame GDI allocations or heap clones.
    struct CursorBlitCache {
        mem_dc: *mut c_void,
        dib_bmp: *mut c_void,
        prev_obj: *mut c_void,
        bits_ptr: *mut u8,
        orig_buf: Vec<u8>,
    }

    // GDI handles are owned exclusively by one DxgiDuplicator instance and freed on Drop.
    unsafe impl Send for CursorBlitCache {}

    impl Drop for CursorBlitCache {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() {
                    if !self.prev_obj.is_null() {
                        SelectObject(self.mem_dc, self.prev_obj);
                    }
                    DeleteDC(self.mem_dc);
                }
                if !self.dib_bmp.is_null() {
                    DeleteObject(self.dib_bmp);
                }
            }
        }
    }

    impl CursorBlitCache {
        unsafe fn new() -> Option<Self> {
            let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
            if mem_dc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmi_header: BITMAPINFOHEADER {
                    bi_size: size_of::<BITMAPINFOHEADER>() as u32,
                    bi_width: CURSOR_PATCH_SIZE,
                    bi_height: -CURSOR_PATCH_SIZE,
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: BI_RGB,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [zeroed()],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib_bmp = CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if dib_bmp.is_null() || bits.is_null() {
                if !dib_bmp.is_null() {
                    DeleteObject(dib_bmp);
                }
                DeleteDC(mem_dc);
                return None;
            }
            let prev_obj = SelectObject(mem_dc, dib_bmp);
            Some(Self {
                mem_dc,
                dib_bmp,
                prev_obj,
                bits_ptr: bits as *mut u8,
                orig_buf: vec![
                    0u8;
                    (CURSOR_PATCH_SIZE as usize) * (CURSOR_PATCH_SIZE as usize) * 4
                ],
            })
        }

        /// Composites the active cursor in-place onto `bgra` using the cached DIB section and
        /// saves the underlying pixels in `self.orig_buf` for zero-allocation `restore`.
        unsafe fn apply_and_save(
            &mut self,
            bgra: &mut [u8],
            rect: CaptureRect,
        ) -> Option<(i32, i32, i32, i32)> {
            let cp = query_cursor_in_rect(rect)?;
            let fw = rect.width.max(1);
            let fh = rect.height.max(1);
            if bgra.len() < (fw as usize) * (fh as usize) * 4 {
                return None;
            }

            let px0 = cp.draw_x.clamp(0, (fw - 1).max(0));
            let py0 = cp.draw_y.clamp(0, (fh - 1).max(0));
            let pw = CURSOR_PATCH_SIZE.min(fw - px0);
            let ph = CURSOR_PATCH_SIZE.min(fh - py0);
            if pw <= 0 || ph <= 0 {
                return None;
            }

            let full_stride = (fw as usize) * 4;
            let dib_stride = (CURSOR_PATCH_SIZE as usize) * 4;
            let row_bytes = (pw as usize) * 4;
            let dib_slice = std::slice::from_raw_parts_mut(
                self.bits_ptr,
                (CURSOR_PATCH_SIZE as usize) * dib_stride,
            );

            for row in 0..(ph as usize) {
                let src_off = ((py0 as usize) + row) * full_stride + (px0 as usize) * 4;
                let dst_off = row * dib_stride;
                let row_src = &bgra[src_off..src_off + row_bytes];
                self.orig_buf[dst_off..dst_off + row_bytes].copy_from_slice(row_src);
                dib_slice[dst_off..dst_off + row_bytes].copy_from_slice(row_src);
            }

            let _ = DrawIconEx(
                self.mem_dc,
                cp.draw_x - px0,
                cp.draw_y - py0,
                cp.h_cursor,
                0,
                0,
                0,
                std::ptr::null_mut(),
                DI_NORMAL,
            );
            let _ = GdiFlush();

            for row in 0..(ph as usize) {
                let dst_off = ((py0 as usize) + row) * full_stride + (px0 as usize) * 4;
                let src_off = row * dib_stride;
                bgra[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&dib_slice[src_off..src_off + row_bytes]);
            }
            Some((px0, py0, pw, ph))
        }

        fn restore(&self, bgra: &mut [u8], rect: CaptureRect, bounds: (i32, i32, i32, i32)) {
            let (px0, py0, pw, ph) = bounds;
            let full_stride = (rect.width.max(1) as usize) * 4;
            let dib_stride = (CURSOR_PATCH_SIZE as usize) * 4;
            let row_bytes = (pw as usize) * 4;
            for row in 0..(ph as usize) {
                let dst_off = ((py0 as usize) + row) * full_stride + (px0 as usize) * 4;
                let src_off = row * dib_stride;
                bgra[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&self.orig_buf[src_off..src_off + row_bytes]);
            }
        }
    }

    unsafe fn read_dc_bgra(
        mem_dc: *mut c_void,
        bmp: *mut c_void,
        rect: CaptureRect,
    ) -> Result<Vec<u8>, String> {
        let mut bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: rect.width,
                bi_height: -rect.height,
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [zeroed()],
        };

        let pixel_count = (rect.width as usize) * (rect.height as usize);
        let mut bgra = vec![0u8; pixel_count * 4];
        let lines = GetDIBits(
            mem_dc,
            bmp,
            0,
            rect.height as u32,
            bgra.as_mut_ptr() as *mut c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if lines == 0 {
            return Err("GetDIBits başarısız oldu".to_string());
        }
        Ok(bgra)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn finish_dib_capture_encoded(
        mem_dc: *mut c_void,
        bmp: *mut c_void,
        rect: CaptureRect,
        max_width: u16,
        last_hash: Option<u64>,
        force_keepalive: bool,
        force_keyframe: bool,
        encoder: &mut crate::video_hw::ScreenStreamEncoder,
    ) -> Result<ScreenStreamCaptureOutput, String> {
        let (cur_vis, cur_x, cur_y) = draw_cursor_into_dc(mem_dc, rect);
        let bgra = read_dc_bgra(mem_dc, bmp, rect)?;

        let raw_hash = fnv1a_sampled_bgra(&bgra, rect.width as u32, rect.height as u32, 97);
        let hash = mix_cursor_into_frame_hash(raw_hash, cur_vis, cur_x, cur_y);
        if !force_keepalive && !force_keyframe && last_hash == Some(hash) {
            return Ok(ScreenStreamCaptureOutput::Unchanged(hash));
        }

        let (codec, is_hardware, out_w, out_h, payload) = encoder.encode_bgra(
            &bgra,
            rect.width as u32,
            rect.height as u32,
            max_width,
            force_keyframe,
        )?;
        Ok(ScreenStreamCaptureOutput::Frame {
            codec,
            is_hardware,
            width: out_w,
            height: out_h,
            payload,
            hash,
            rect,
        })
    }

    unsafe fn capture_window_bgra(hwnd: *mut c_void, rect: CaptureRect) -> Result<Vec<u8>, String> {
        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err("GetDC başarısız oldu".to_string());
        }
        let _screen_guard = DcGuard(std::ptr::null_mut(), screen_dc);

        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            return Err("CreateCompatibleDC başarısız oldu".to_string());
        }
        let _mem_guard = MemDcGuard(mem_dc);

        let bmp = CreateCompatibleBitmap(screen_dc, rect.width, rect.height);
        if bmp.is_null() {
            return Err("CreateCompatibleBitmap başarısız oldu".to_string());
        }
        let _bmp_guard = BitmapGuard(bmp);

        let prev_obj = SelectObject(mem_dc, bmp);
        let mut ok = PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT) != 0;
        if !ok {
            ok = PrintWindow(hwnd, mem_dc, 0) != 0;
        }
        if !ok {
            ok = BitBlt(
                mem_dc,
                0,
                0,
                rect.width,
                rect.height,
                screen_dc,
                rect.left,
                rect.top,
                SRCCOPY,
            ) != 0;
        }
        if !ok {
            SelectObject(mem_dc, prev_obj);
            return Err("Pencere yakalanamadı".to_string());
        }
        let bgra = read_dc_bgra(mem_dc, bmp, rect);
        SelectObject(mem_dc, prev_obj);
        bgra
    }

    /// Restores a minimized window so PrintWindow/BitBlt can stream live frames.
    pub fn restore_window_if_minimized(hwnd_raw: isize) -> bool {
        let hwnd = hwnd_raw as *mut c_void;
        if hwnd.is_null() {
            return false;
        }
        unsafe {
            if IsWindow(hwnd) == 0 {
                return false;
            }
            if IsIconic(hwnd) != 0 {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                std::thread::sleep(std::time::Duration::from_millis(60));
                return true;
            }
        }
        false
    }

    /// Captures Win+Tab style scaled RGBA thumbnails for all capturable non-Senkron windows.
    pub fn list_window_thumbnails(thumb_max_w: u32) -> Vec<WindowThumbnail> {
        let wins = list_capturable_windows();
        let mut out = Vec::with_capacity(wins.len());
        let max_w = thumb_max_w.max(120);
        for info in wins {
            let hwnd = info.hwnd as *mut c_void;
            if info.is_minimized {
                let tw = 160u32;
                let th = 90u32;
                let mut rgba = Vec::with_capacity((tw * th * 4) as usize);
                for _ in 0..(tw * th) {
                    rgba.extend_from_slice(&[34, 34, 38, 255]);
                }
                out.push(WindowThumbnail {
                    info,
                    thumb_width: tw,
                    thumb_height: th,
                    rgba,
                });
                continue;
            }
            if let Ok(bgra) = unsafe { capture_window_bgra(hwnd, info.rect) } {
                let sw = info.rect.width as u32;
                let sh = info.rect.height as u32;
                let tw = sw.min(max_w);
                let th = ((sh as u64 * tw as u64) / sw.max(1) as u64).max(1) as u32;
                let mut rgba = Vec::with_capacity((tw * th * 4) as usize);
                for ty in 0..th {
                    let sy = ((ty as u64 * sh as u64) / th as u64).min(sh.saturating_sub(1) as u64) as usize;
                    for tx in 0..tw {
                        let sx = ((tx as u64 * sw as u64) / tw as u64).min(sw.saturating_sub(1) as u64) as usize;
                        let off = (sy * (sw as usize) + sx) * 4;
                        if off + 3 < bgra.len() {
                            rgba.push(bgra[off + 2]);
                            rgba.push(bgra[off + 1]);
                            rgba.push(bgra[off]);
                            rgba.push(255);
                        } else {
                            rgba.extend_from_slice(&[24, 24, 27, 255]);
                        }
                    }
                }
                out.push(WindowThumbnail {
                    info,
                    thumb_width: tw,
                    thumb_height: th,
                    rgba,
                });
            }
        }
        out
    }

    /// Captures `rect` on the calling thread's current Windows desktop (`Default` or `Winlogon`)
    /// and encodes it directly to JPEG (`width`, `height`, `jpeg_bytes`).
    pub fn capture_rect_jpeg_on_current_desktop(
        rect: CaptureRect,
        max_width: u16,
        quality: u8,
    ) -> Result<(u16, u16, Vec<u8>), String> {
        if rect.width <= 0 || rect.height <= 0 {
            return Err("Geçersiz ekran dikdörtgen boyutları".to_string());
        }
        unsafe {
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC başarısız oldu".to_string());
            }
            let _screen_guard = DcGuard(std::ptr::null_mut(), screen_dc);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                return Err("CreateCompatibleDC başarısız oldu".to_string());
            }
            let _mem_guard = MemDcGuard(mem_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, rect.width, rect.height);
            if bmp.is_null() {
                return Err("CreateCompatibleBitmap başarısız oldu".to_string());
            }
            let _bmp_guard = BitmapGuard(bmp);
            let prev_obj = SelectObject(mem_dc, bmp);
            if BitBlt(
                mem_dc,
                0,
                0,
                rect.width,
                rect.height,
                screen_dc,
                rect.left,
                rect.top,
                SRCCOPY,
            ) == 0
            {
                SelectObject(mem_dc, prev_obj);
                return Err("BitBlt başarısız oldu".to_string());
            }
            let _ = draw_cursor_into_dc(mem_dc, rect);
            let bgra = read_dc_bgra(mem_dc, bmp, rect);
            SelectObject(mem_dc, prev_obj);
            let bgra = bgra?;
            let mut rgb = Vec::with_capacity((bgra.len() / 4) * 3);
            for px in bgra.as_chunks::<4>().0 {
                rgb.push(px[2]);
                rgb.push(px[1]);
                rgb.push(px[0]);
            }
            crate::protocol::encode_rgb_screen_jpeg(
                rect.width as u32,
                rect.height as u32,
                &rgb,
                max_width,
                quality,
            )
        }
    }

    pub fn capture_rect_encoded_if_changed(
        rect: CaptureRect,
        max_width: u16,
        last_hash: Option<u64>,
        force_keepalive: bool,
        force_keyframe: bool,
        encoder: &mut crate::video_hw::ScreenStreamEncoder,
    ) -> Result<ScreenStreamCaptureOutput, String> {
        if rect.width <= 0 || rect.height <= 0 {
            return Err("Geçersiz ekran dikdörtgen boyutları".to_string());
        }
        unsafe {
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC başarısız oldu".to_string());
            }
            let _screen_guard = DcGuard(std::ptr::null_mut(), screen_dc);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                return Err("CreateCompatibleDC başarısız oldu".to_string());
            }
            let _mem_guard = MemDcGuard(mem_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, rect.width, rect.height);
            if bmp.is_null() {
                return Err("CreateCompatibleBitmap başarısız oldu".to_string());
            }
            let _bmp_guard = BitmapGuard(bmp);
            let prev_obj = SelectObject(mem_dc, bmp);
            if BitBlt(
                mem_dc,
                0,
                0,
                rect.width,
                rect.height,
                screen_dc,
                rect.left,
                rect.top,
                SRCCOPY,
            ) == 0
            {
                SelectObject(mem_dc, prev_obj);
                return Err("BitBlt başarısız oldu".to_string());
            }
            let res = finish_dib_capture_encoded(
                mem_dc,
                bmp,
                rect,
                max_width,
                last_hash,
                force_keepalive,
                force_keyframe,
                encoder,
            );
            SelectObject(mem_dc, prev_obj);
            res
        }
    }

    pub fn capture_window_encoded_if_changed(
        hwnd_raw: isize,
        max_width: u16,
        last_hash: Option<u64>,
        force_keepalive: bool,
        force_keyframe: bool,
        encoder: &mut crate::video_hw::ScreenStreamEncoder,
    ) -> Result<ScreenStreamCaptureOutput, String> {
        let hwnd = hwnd_raw as *mut c_void;
        if hwnd.is_null() {
            return Err("Geçersiz pencere tutamacı".to_string());
        }
        unsafe {
            if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
                return Err("Seçilen pencere kapatıldı veya gizlendi".to_string());
            }
            if IsIconic(hwnd) != 0 {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                std::thread::sleep(std::time::Duration::from_millis(60));
                if IsIconic(hwnd) != 0 {
                    return Err("Seçilen pencere simge durumundan çıkarılamadı".to_string());
                }
            }
            let mut wr: RECT = zeroed();
            if GetWindowRect(hwnd, &mut wr) == 0 {
                return Err("Pencere konumu okunamadı".to_string());
            }
            let rect = CaptureRect {
                left: wr.left,
                top: wr.top,
                width: wr.right - wr.left,
                height: wr.bottom - wr.top,
            };
            if rect.width <= 0 || rect.height <= 0 {
                return Err("Geçersiz pencere boyutları".to_string());
            }
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC başarısız oldu".to_string());
            }
            let _screen_guard = DcGuard(std::ptr::null_mut(), screen_dc);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                return Err("CreateCompatibleDC başarısız oldu".to_string());
            }
            let _mem_guard = MemDcGuard(mem_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, rect.width, rect.height);
            if bmp.is_null() {
                return Err("CreateCompatibleBitmap başarısız oldu".to_string());
            }
            let _bmp_guard = BitmapGuard(bmp);
            let prev_obj = SelectObject(mem_dc, bmp);
            let mut ok = PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT) != 0;
            if !ok {
                ok = PrintWindow(hwnd, mem_dc, 0) != 0;
            }
            if !ok {
                ok = BitBlt(
                    mem_dc,
                    0,
                    0,
                    rect.width,
                    rect.height,
                    screen_dc,
                    rect.left,
                    rect.top,
                    SRCCOPY,
                ) != 0;
            }
            if !ok {
                SelectObject(mem_dc, prev_obj);
                return Err("Pencere yakalanamadı".to_string());
            }
            let res = finish_dib_capture_encoded(
                mem_dc,
                bmp,
                rect,
                max_width,
                last_hash,
                force_keepalive,
                force_keyframe,
                encoder,
            );
            SelectObject(mem_dc, prev_obj);
            res
        }
    }

    /// Captures `rect` into raw BGRA bytes via GDI (without drawing the cursor) so DXGI can
    /// seed its initial static-desktop buffer once without repeated 50ms timeouts.
    unsafe fn capture_rect_bgra_gdi(rect: CaptureRect) -> Result<Vec<u8>, String> {
        if rect.width <= 0 || rect.height <= 0 {
            return Err("Geçersiz ekran dikdörtgen boyutları".to_string());
        }
        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err("GetDC başarısız oldu".to_string());
        }
        let _screen_guard = DcGuard(std::ptr::null_mut(), screen_dc);
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            return Err("CreateCompatibleDC başarısız oldu".to_string());
        }
        let _mem_guard = MemDcGuard(mem_dc);
        let bmp = CreateCompatibleBitmap(screen_dc, rect.width, rect.height);
        if bmp.is_null() {
            return Err("CreateCompatibleBitmap başarısız oldu".to_string());
        }
        let _bmp_guard = BitmapGuard(bmp);
        let prev_obj = SelectObject(mem_dc, bmp);
        if BitBlt(
            mem_dc,
            0,
            0,
            rect.width,
            rect.height,
            screen_dc,
            rect.left,
            rect.top,
            SRCCOPY,
        ) == 0
        {
            SelectObject(mem_dc, prev_obj);
            return Err("BitBlt başarısız oldu".to_string());
        }
        let bgra = read_dc_bgra(mem_dc, bmp, rect);
        SelectObject(mem_dc, prev_obj);
        bgra
    }

    struct DxgiDuplicator {
        rect: CaptureRect,
        device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
        context: windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
        duplication: windows::Win32::Graphics::Dxgi::IDXGIOutputDuplication,
        staging: Option<windows::Win32::Graphics::Direct3D11::ID3D11Texture2D>,
        cursor_cache: Option<CursorBlitCache>,
        last_desktop_bgra: Vec<u8>,
        last_cursor: Option<(bool, i32, i32, usize)>,
        last_raw_hash: u64,
    }

    unsafe impl Send for DxgiDuplicator {}

    impl DxgiDuplicator {
        fn new_for_rect(rect: CaptureRect) -> Result<Self, String> {
            use windows::core::Interface;
            use windows::Win32::Foundation::HMODULE;
            use windows::Win32::Graphics::Direct3D::{
                D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0,
            };
            use windows::Win32::Graphics::Direct3D11::{
                D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
            };
            use windows::Win32::Graphics::Dxgi::{
                CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory1, IDXGIOutput1,
            };

            unsafe {
                let factory: IDXGIFactory1 = CreateDXGIFactory1()
                    .map_err(|e| format!("DXGI Factory hatası: {e:?}"))?;

                let mut adapter_idx = 0u32;
                while let Ok(adapter1) = factory.EnumAdapters1(adapter_idx) {
                    adapter_idx += 1;
                    let mut out_idx = 0u32;
                    while let Ok(output) = adapter1.EnumOutputs(out_idx) {
                        out_idx += 1;
                        let Ok(desc) = output.GetDesc() else {
                            continue;
                        };
                        let dc = desc.DesktopCoordinates;
                        let ow = dc.right - dc.left;
                        let oh = dc.bottom - dc.top;
                        if desc.AttachedToDesktop.as_bool()
                            && dc.left == rect.left
                            && dc.top == rect.top
                            && ow == rect.width
                            && oh == rect.height
                        {
                            let adapter_base: IDXGIAdapter = adapter1
                                .cast()
                                .map_err(|e| format!("DXGI adapter cast: {e:?}"))?;
                            let mut dev = None;
                            let mut ctx = None;
                            D3D11CreateDevice(
                                &adapter_base,
                                D3D_DRIVER_TYPE_UNKNOWN,
                                HMODULE::default(),
                                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                                Some(&[D3D_FEATURE_LEVEL_11_0]),
                                D3D11_SDK_VERSION,
                                Some(&mut dev),
                                None,
                                Some(&mut ctx),
                            )
                            .map_err(|e| format!("D3D11CreateDevice hatası: {e:?}"))?;
                            let device = dev.ok_or_else(|| "D3D11Device boş".to_string())?;
                            let context = ctx.ok_or_else(|| "D3D11Context boş".to_string())?;
                            let output1: IDXGIOutput1 = output
                                .cast()
                                .map_err(|e| format!("IDXGIOutput1 cast: {e:?}"))?;
                            let duplication = output1
                                .DuplicateOutput(&device)
                                .map_err(|e| format!("DuplicateOutput hatası: {e:?}"))?;

                            return Ok(Self {
                                rect,
                                device,
                                context,
                                duplication,
                                staging: None,
                                cursor_cache: CursorBlitCache::new(),
                                last_desktop_bgra: Vec::new(),
                                last_cursor: None,
                                last_raw_hash: 0,
                            });
                        }
                    }
                }
            }
            Err("Hedef dikdörtgen tek bir DXGI çıktısıyla eşleşmedi".to_string())
        }

        fn capture_if_changed(
            &mut self,
            max_width: u16,
            last_hash: Option<u64>,
            force_keepalive: bool,
            force_keyframe: bool,
            encoder: &mut crate::video_hw::ScreenStreamEncoder,
        ) -> Result<Option<ScreenStreamCaptureOutput>, String> {
            use windows::core::Interface;
            use windows::Win32::Graphics::Direct3D11::{
                ID3D11Resource, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_TEXTURE2D_DESC,
                D3D11_USAGE_STAGING,
            };
            use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
            use windows::Win32::Graphics::Dxgi::{
                IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_ACCESS_LOST,
                DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
            };

            struct FrameReleaseGuard<'a>(&'a IDXGIOutputDuplication);
            impl Drop for FrameReleaseGuard<'_> {
                fn drop(&mut self) {
                    unsafe {
                        let _ = self.0.ReleaseFrame();
                    }
                }
            }

            unsafe {
                let cursor_now = query_cursor_in_rect(self.rect)
                    .map(|c| (true, c.local_x, c.local_y, c.h_cursor as usize))
                    .unwrap_or((false, 0, 0, 0));

                let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res: Option<IDXGIResource> = None;
                let timeout_ms = if self.last_desktop_bgra.is_empty() { 50 } else { 0 };
                let acq = self
                    .duplication
                    .AcquireNextFrame(timeout_ms, &mut frame_info, &mut res);

                let desktop_changed = match acq {
                    Ok(()) => {
                        let _release_guard = FrameReleaseGuard(&self.duplication);
                        let dirty_or_first = self.last_desktop_bgra.is_empty()
                            || frame_info.LastPresentTime != 0
                            || frame_info.AccumulatedFrames > 0
                            || frame_info.TotalMetadataBufferSize > 0;
                        if dirty_or_first {
                            if let Some(dx_res) = res {
                                let src_tex: ID3D11Texture2D = dx_res
                                    .cast()
                                    .map_err(|e| format!("DXGI tex cast: {e:?}"))?;
                                if self.staging.is_none() {
                                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                                    src_tex.GetDesc(&mut desc);
                                    if desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                                        return Err(format!(
                                            "DXGI desteklenmeyen piksel biçimi: {:?}",
                                            desc.Format
                                        ));
                                    }
                                    desc.Usage = D3D11_USAGE_STAGING;
                                    desc.BindFlags = 0;
                                    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                                    desc.MiscFlags = 0;
                                    desc.MipLevels = 1;
                                    desc.ArraySize = 1;
                                    let mut stg = None;
                                    self.device
                                        .CreateTexture2D(&desc, None, Some(&mut stg))
                                        .map_err(|e| format!("DXGI staging tex: {e:?}"))?;
                                    self.staging = stg;
                                }
                                if let Some(ref stg) = self.staging {
                                    let dst_r: ID3D11Resource = stg
                                        .cast()
                                        .map_err(|e| format!("Staging res cast: {e:?}"))?;
                                    let src_r: ID3D11Resource = src_tex
                                        .cast()
                                        .map_err(|e| format!("Src res cast: {e:?}"))?;
                                    self.context.CopyResource(&dst_r, &src_r);
                                    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                                    self.context
                                        .Map(&dst_r, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                                        .map_err(|e| format!("DXGI Map hatası: {e:?}"))?;
                                    let w = self.rect.width as usize;
                                    let h = self.rect.height as usize;
                                    let row_bytes = w * 4;
                                    self.last_desktop_bgra.resize(row_bytes * h, 0);
                                    let pitch = mapped.RowPitch as usize;
                                    let src_ptr = mapped.pData as *const u8;
                                    for row in 0..h {
                                        let s = std::slice::from_raw_parts(
                                            src_ptr.add(row * pitch),
                                            row_bytes,
                                        );
                                        let d_off = row * row_bytes;
                                        self.last_desktop_bgra[d_off..d_off + row_bytes]
                                            .copy_from_slice(s);
                                    }
                                    self.context.Unmap(&dst_r, 0);
                                    self.last_raw_hash = fnv1a_sampled_bgra(
                                        &self.last_desktop_bgra,
                                        self.rect.width as u32,
                                        self.rect.height as u32,
                                        97,
                                    );
                                }
                            }
                        }
                        dirty_or_first
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                        if self.last_desktop_bgra.is_empty() {
                            if let Ok(seed) = capture_rect_bgra_gdi(self.rect) {
                                self.last_raw_hash = fnv1a_sampled_bgra(
                                    &seed,
                                    self.rect.width as u32,
                                    self.rect.height as u32,
                                    97,
                                );
                                self.last_desktop_bgra = seed;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    }
                    Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                        return Err("DXGI_ERROR_ACCESS_LOST".to_string());
                    }
                    Err(e) => return Err(format!("DXGI AcquireNextFrame hatası: {e:?}")),
                };

                let cursor_changed = self.last_cursor != Some(cursor_now);
                self.last_cursor = Some(cursor_now);
                let combined_hash = mix_cursor_into_frame_hash(
                    self.last_raw_hash,
                    cursor_now.0,
                    cursor_now.1,
                    cursor_now.2,
                ) ^ (cursor_now.3 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);

                if self.last_desktop_bgra.is_empty() {
                    return Ok(None);
                }
                if !force_keepalive
                    && !force_keyframe
                    && !desktop_changed
                    && !cursor_changed
                    && last_hash.is_some()
                {
                    return Ok(Some(ScreenStreamCaptureOutput::Unchanged(combined_hash)));
                }

                let saved_bounds = if let Some(ref mut cache) = self.cursor_cache {
                    cache.apply_and_save(&mut self.last_desktop_bgra, self.rect)
                } else {
                    None
                };
                let encode_res = encoder.encode_bgra(
                    &self.last_desktop_bgra,
                    self.rect.width as u32,
                    self.rect.height as u32,
                    max_width,
                    force_keyframe,
                );
                if let (Some(cache), Some(bounds)) = (self.cursor_cache.as_ref(), saved_bounds) {
                    cache.restore(&mut self.last_desktop_bgra, self.rect, bounds);
                }
                let (codec, is_hardware, out_w, out_h, payload) = encode_res?;
                Ok(Some(ScreenStreamCaptureOutput::Frame {
                    codec,
                    is_hardware,
                    width: out_w,
                    height: out_h,
                    payload,
                    hash: combined_hash,
                    rect: self.rect,
                }))
            }
        }
    }

    fn try_capture_via_service(
        rect: CaptureRect,
        max_width: u16,
    ) -> Option<ScreenStreamCaptureOutput> {
        let Ok(crate::service::HelperResponse::Captured {
            width,
            height,
            jpeg_b64,
        }) = crate::service::send_helper_request(
            &crate::service::HelperRequest::CaptureSecure {
                left: rect.left,
                top: rect.top,
                width: rect.width,
                height: rect.height,
                max_width,
                quality: 74,
            },
        ) else {
            return None;
        };
        use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
        let payload = BASE64_STD.decode(jpeg_b64.trim()).ok()?;
        let hash = crate::protocol::now_epoch_ms().max(1) as u64;
        Some(ScreenStreamCaptureOutput::Frame {
            codec: crate::protocol::SCREEN_CODEC_JPEG,
            is_hardware: false,
            width,
            height,
            payload,
            hash,
            rect,
        })
    }

    /// Unified stream capturer: tries DXGI Desktop Duplication (~1-2 ms) for monitor/screen rects
    /// and transparently falls back to GDI BitBlt on unsupported virtual displays/multi-monitor/access-lost.
    pub struct ScreenCapturer {
        dxgi: Option<DxgiDuplicator>,
        dxgi_failures: u8,
        last_rect: Option<CaptureRect>,
        was_secure_desktop: bool,
    }

    impl Default for ScreenCapturer {
        fn default() -> Self {
            Self::new()
        }
    }

    impl ScreenCapturer {
        pub fn new() -> Self {
            Self {
                dxgi: None,
                dxgi_failures: 0,
                last_rect: None,
                was_secure_desktop: false,
            }
        }

        pub fn capture_rect_if_changed(
            &mut self,
            rect: CaptureRect,
            max_width: u16,
            last_hash: Option<u64>,
            force_keepalive: bool,
            mut force_keyframe: bool,
            encoder: &mut crate::video_hw::ScreenStreamEncoder,
        ) -> Result<ScreenStreamCaptureOutput, String> {
            if crate::service::is_secure_desktop_active() {
                self.dxgi = None;
                self.was_secure_desktop = true;
                {
                    let _desk = crate::service::ThreadDesktopGuard::enter_input_desktop();
                    if let Ok(out) = capture_rect_encoded_if_changed(
                        rect,
                        max_width,
                        last_hash,
                        force_keepalive,
                        force_keyframe,
                        encoder,
                    ) {
                        return Ok(out);
                    }
                }
                if let Some(out) = try_capture_via_service(rect, max_width) {
                    return Ok(out);
                }
                return Err("UAC / Kilit Ekranı yakalaması için Sistem Servisi gerekli".to_string());
            }

            if self.was_secure_desktop {
                self.was_secure_desktop = false;
                self.dxgi = None;
                self.dxgi_failures = 0;
                force_keyframe = true;
            }

            if self.last_rect != Some(rect) {
                self.dxgi = None;
                self.dxgi_failures = 0;
                self.last_rect = Some(rect);
            }
            if self.dxgi_failures < 3 {
                if self.dxgi.is_none() {
                    match DxgiDuplicator::new_for_rect(rect) {
                        Ok(d) => self.dxgi = Some(d),
                        Err(_) => self.dxgi_failures = self.dxgi_failures.saturating_add(1),
                    }
                }
                if let Some(ref mut dup) = self.dxgi {
                    match dup.capture_if_changed(
                        max_width,
                        last_hash,
                        force_keepalive,
                        force_keyframe,
                        encoder,
                    ) {
                        Ok(Some(out)) => {
                            self.dxgi_failures = 0;
                            return Ok(out);
                        }
                        Ok(None) => {
                            // Static desktop before first DXGI dirty frame: keep DxgiDuplicator
                            // alive and serve a single GDI frame without incrementing dxgi_failures.
                        }
                        Err(err) if err == "DXGI_ERROR_ACCESS_LOST" => {
                            self.dxgi = None;
                        }
                        Err(_) => {
                            self.dxgi = None;
                            self.dxgi_failures = self.dxgi_failures.saturating_add(1);
                        }
                    }
                }
            }
            match capture_rect_encoded_if_changed(
                rect,
                max_width,
                last_hash,
                force_keepalive,
                force_keyframe,
                encoder,
            ) {
                Ok(out) => Ok(out),
                Err(err) => {
                    if let Some(out) = try_capture_via_service(rect, max_width) {
                        Ok(out)
                    } else {
                        Err(err)
                    }
                }
            }
        }
    }

    fn mouse_input(dx: i32, dy: i32, mouse_data: u32, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            u: InputUnion {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouse_data,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    fn key_vk_input(vk: u16, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    w_scan: 0,
                    dw_flags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    fn key_unicode_input(unit: u16, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KEYBDINPUT {
                    w_vk: 0,
                    w_scan: unit,
                    dw_flags: if key_up {
                        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                    } else {
                        KEYEVENTF_UNICODE
                    },
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    fn send_inputs(inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        unsafe {
            let _ = SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            );
        }
    }

    unsafe fn resolve_deepest_child_window(
        root: *mut c_void,
        screen_x: i32,
        screen_y: i32,
    ) -> *mut c_void {
        let mut cur = root;
        for _ in 0..16 {
            let mut pt = POINT {
                x: screen_x,
                y: screen_y,
            };
            if ScreenToClient(cur, &mut pt) == 0 {
                break;
            }
            let child = ChildWindowFromPointEx(cur, pt, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED);
            if child.is_null() || child == cur {
                break;
            }
            cur = child;
        }
        cur
    }

    fn norm_to_screen_point(norm_x: f64, norm_y: f64, rect: CaptureRect) -> (i32, i32) {
        let w = rect.width.max(1) as f64;
        let h = rect.height.max(1) as f64;
        let sx = rect.left + (norm_x.clamp(0.0, 1.0) * (w - 1.0)).round() as i32;
        let sy = rect.top + (norm_y.clamp(0.0, 1.0) * (h - 1.0)).round() as i32;
        (sx, sy)
    }

    unsafe fn get_window_bounds_no_shadow(hwnd: *mut c_void) -> Option<CaptureRect> {
        let mut wr: RECT = zeroed();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut wr as *mut RECT) as *mut c_void,
            size_of::<RECT>() as u32,
        );
        if hr == 0 && (wr.right - wr.left) > 0 && (wr.bottom - wr.top) > 0 {
            return Some(CaptureRect {
                left: wr.left,
                top: wr.top,
                width: wr.right - wr.left,
                height: wr.bottom - wr.top,
            });
        }
        if GetWindowRect(hwnd, &mut wr) != 0 && (wr.right - wr.left) > 0 && (wr.bottom - wr.top) > 0 {
            return Some(CaptureRect {
                left: wr.left,
                top: wr.top,
                width: wr.right - wr.left,
                height: wr.bottom - wr.top,
            });
        }
        None
    }

    unsafe fn dispatch_window_message_input(
        hwnd_raw: isize,
        ev: &RemoteInputEvent,
        target_rect: Option<CaptureRect>,
    ) {
        if hwnd_raw == 0 {
            return;
        }
        let root_hwnd = hwnd_raw as *mut c_void;
        if IsWindow(root_hwnd) == 0 {
            return;
        }

        let rect = if IsIconic(root_hwnd) == 0 {
            get_window_bounds_no_shadow(root_hwnd).or(target_rect)
        } else {
            target_rect
        };
        let Some(rect) = rect else {
            return;
        };

        let (sx, sy) = norm_to_screen_point(ev.x.unwrap_or(0.5), ev.y.unwrap_or(0.5), rect);
        let target = resolve_deepest_child_window(root_hwnd, sx, sy);
        let mut client_pt = POINT { x: sx, y: sy };
        if ScreenToClient(target, &mut client_pt) == 0 {
            client_pt = POINT {
                x: sx - rect.left,
                y: sy - rect.top,
            };
        }
        let client_lparam = pack_win32_lparam(client_pt.x, client_pt.y);
        let screen_lparam = pack_win32_lparam(sx, sy);

        let send_activate_and_cursor = |msg: u32| {
            let lp = pack_htclient_msg_lparam(msg);
            let _ = PostMessageW(target, WM_MOUSEACTIVATE, root_hwnd as usize, lp);
            let _ = PostMessageW(target, WM_SETCURSOR, target as usize, lp);
            let _ = PostMessageW(target, WM_MOUSEMOVE, 0, client_lparam);
        };

        match ev.action.as_str() {
            "tap" => {
                send_activate_and_cursor(WM_LBUTTONDOWN);
                let _ = PostMessageW(target, WM_LBUTTONDOWN, MK_LBUTTON, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONUP, 0, client_lparam);
            }
            "double_click" => {
                send_activate_and_cursor(WM_LBUTTONDOWN);
                let _ = PostMessageW(target, WM_LBUTTONDOWN, MK_LBUTTON, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONUP, 0, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONDBLCLK, MK_LBUTTON, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONUP, 0, client_lparam);
            }
            "right_click" | "long_press" => {
                send_activate_and_cursor(WM_RBUTTONDOWN);
                let _ = PostMessageW(target, WM_RBUTTONDOWN, MK_RBUTTON, client_lparam);
                let _ = PostMessageW(target, WM_RBUTTONUP, 0, client_lparam);
            }
            "mouse_move" => {
                let _ = PostMessageW(target, WM_MOUSEMOVE, 0, client_lparam);
            }
            "mouse_down" => {
                send_activate_and_cursor(WM_LBUTTONDOWN);
                let _ = PostMessageW(target, WM_LBUTTONDOWN, MK_LBUTTON, client_lparam);
            }
            "mouse_up" => {
                let _ = PostMessageW(target, WM_MOUSEMOVE, 0, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONUP, 0, client_lparam);
            }
            "swipe" => {
                let x1 = ev.x.unwrap_or(0.5);
                let y1 = ev.y.unwrap_or(0.5);
                let x2 = ev.x2.unwrap_or(x1);
                let y2 = ev.y2.unwrap_or(y1);
                let steps = 6usize;
                let dur_ms = ev.duration_ms.unwrap_or(180).clamp(40, 800) as u64;
                let step_sleep = std::time::Duration::from_millis((dur_ms / steps as u64).max(5));

                let _ = PostMessageW(target, WM_MOUSEMOVE, 0, client_lparam);
                let _ = PostMessageW(target, WM_LBUTTONDOWN, MK_LBUTTON, client_lparam);
                for i in 1..=steps {
                    std::thread::sleep(step_sleep);
                    let t = i as f64 / steps as f64;
                    let (isx, isy) =
                        norm_to_screen_point(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, rect);
                    let mut ipt = POINT { x: isx, y: isy };
                    let _ = ScreenToClient(target, &mut ipt);
                    let _ = PostMessageW(
                        target,
                        WM_MOUSEMOVE,
                        MK_LBUTTON,
                        pack_win32_lparam(ipt.x, ipt.y),
                    );
                }
                let (esx, esy) = norm_to_screen_point(x2, y2, rect);
                let mut ept = POINT { x: esx, y: esy };
                let _ = ScreenToClient(target, &mut ept);
                let _ = PostMessageW(target, WM_LBUTTONUP, 0, pack_win32_lparam(ept.x, ept.y));
            }
            "scroll" => {
                let delta = ev.delta_y.unwrap_or(0.0);
                if delta.is_finite() && delta.abs() > 0.001 {
                    let wheel_units = (delta * 120.0)
                        .round()
                        .clamp(i16::MIN as f64, i16::MAX as f64)
                        as i16;
                    let _ = PostMessageW(
                        target,
                        WM_MOUSEWHEEL,
                        pack_mousewheel_wparam(wheel_units),
                        screen_lparam,
                    );
                }
            }
            "key_text" => {
                if let Some(ref text) = ev.text {
                    let mut prev_cr = false;
                    for unit in text.encode_utf16() {
                        if unit == b'\r' as u16 {
                            let _ = PostMessageW(target, WM_KEYDOWN, VK_RETURN as usize, 0);
                            let _ = PostMessageW(target, WM_KEYUP, VK_RETURN as usize, 0);
                            prev_cr = true;
                            continue;
                        }
                        if unit == b'\n' as u16 {
                            if !prev_cr {
                                let _ = PostMessageW(target, WM_KEYDOWN, VK_RETURN as usize, 0);
                                let _ = PostMessageW(target, WM_KEYUP, VK_RETURN as usize, 0);
                            }
                            prev_cr = false;
                            continue;
                        }
                        prev_cr = false;
                        if unit == b'\x08' as u16 {
                            let _ = PostMessageW(target, WM_KEYDOWN, VK_BACK as usize, 0);
                            let _ = PostMessageW(target, WM_KEYUP, VK_BACK as usize, 0);
                        } else if unit == b'\t' as u16 {
                            let _ = PostMessageW(target, WM_KEYDOWN, VK_TAB as usize, 0);
                            let _ = PostMessageW(target, WM_KEYUP, VK_TAB as usize, 0);
                        } else {
                            let _ = PostMessageW(target, WM_CHAR, unit as usize, 0);
                        }
                    }
                }
            }
            "screen_dim_toggle" => {
                let _ = toggle_pc_screen_dim();
            }
            _ => {}
        }
    }

    pub fn apply_remote_input_for_window_with_mode(
        ev: &RemoteInputEvent,
        target_rect: Option<CaptureRect>,
        target_hwnd: Option<isize>,
        window_focus_and_return: bool,
    ) {
        if let Some(hwnd_raw) = target_hwnd {
            if window_focus_and_return
                && ev.action != "mouse_move"
                && ev.action != "screen_dim_toggle"
            {
                let hwnd = hwnd_raw as *mut c_void;
                unsafe {
                    if IsWindow(hwnd) == 0 {
                        return;
                    }
                    let prev_fg = GetForegroundWindow();
                    let mut old_pt = POINT { x: 0, y: 0 };
                    let has_old_pt = GetCursorPos(&mut old_pt) != 0;
                    if IsIconic(hwnd) != 0 {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        std::thread::sleep(std::time::Duration::from_millis(40));
                    }
                    let live_rect = get_window_bounds_no_shadow(hwnd).or(target_rect);
                    let _ = SetForegroundWindow(hwnd);
                    std::thread::sleep(std::time::Duration::from_millis(8));
                    dispatch_send_input(ev, live_rect);
                    std::thread::sleep(std::time::Duration::from_millis(25));
                    if has_old_pt {
                        let _ = SetCursorPos(old_pt.x, old_pt.y);
                    }
                    if !prev_fg.is_null() && prev_fg != hwnd && IsWindow(prev_fg) != 0 {
                        let _ = SetForegroundWindow(prev_fg);
                    }
                }
                return;
            }
            // Single-window background mode sends PostMessageW directly without stealing focus or moving the PC cursor.
            unsafe {
                dispatch_window_message_input(hwnd_raw, ev, target_rect);
            }
            return;
        }
        if crate::service::is_secure_desktop_active() {
            let req = crate::service::HelperRequest::SendInputSecure {
                action: ev.action.clone(),
                x: ev.x,
                y: ev.y,
                x2: ev.x2,
                y2: ev.y2,
                duration_ms: ev.duration_ms,
                delta_y: ev.delta_y,
                text: ev.text.clone(),
                rect_left: target_rect.map(|r| r.left),
                rect_top: target_rect.map(|r| r.top),
                rect_width: target_rect.map(|r| r.width),
                rect_height: target_rect.map(|r| r.height),
            };
            if matches!(
                crate::service::send_helper_request(&req),
                Ok(crate::service::HelperResponse::InputApplied)
            ) {
                return;
            }
            let _desk = crate::service::ThreadDesktopGuard::enter_input_desktop();
            dispatch_send_input(ev, target_rect);
            return;
        }
        dispatch_send_input(ev, target_rect);
    }

    pub fn dispatch_send_input_public(ev: &RemoteInputEvent, target_rect: Option<CaptureRect>) {
        dispatch_send_input(ev, target_rect);
    }

    fn dispatch_send_input(ev: &RemoteInputEvent, target_rect: Option<CaptureRect>) {
        let vr = virtual_screen_rect();
        let tr = target_rect.unwrap_or(vr);
        let abs_move = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        let (nx, ny) =
            map_norm_to_virtual_desktop(ev.x.unwrap_or(0.5), ev.y.unwrap_or(0.5), tr, vr);

        match ev.action.as_str() {
            "tap" => {
                // Separate cursor move from button down/up so modern Windows apps (Chrome,
                // Electron, Taskbar, UWP) update hover hit-testing before receiving the click.
                send_inputs(&[mouse_input(nx, ny, 0, abs_move)]);
                std::thread::sleep(std::time::Duration::from_millis(4));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTDOWN)]);
                std::thread::sleep(std::time::Duration::from_millis(15));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTUP)]);
            }
            "right_click" | "long_press" => {
                send_inputs(&[mouse_input(nx, ny, 0, abs_move)]);
                std::thread::sleep(std::time::Duration::from_millis(4));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_RIGHTDOWN)]);
                std::thread::sleep(std::time::Duration::from_millis(15));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_RIGHTUP)]);
            }
            "double_click" => {
                send_inputs(&[mouse_input(nx, ny, 0, abs_move)]);
                std::thread::sleep(std::time::Duration::from_millis(4));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTDOWN)]);
                std::thread::sleep(std::time::Duration::from_millis(12));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTUP)]);
                std::thread::sleep(std::time::Duration::from_millis(35));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTDOWN)]);
                std::thread::sleep(std::time::Duration::from_millis(12));
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTUP)]);
            }
            "mouse_move" => {
                send_inputs(&[mouse_input(nx, ny, 0, abs_move)]);
            }
            "mouse_down" => {
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTDOWN)]);
            }
            "mouse_up" => {
                send_inputs(&[mouse_input(nx, ny, 0, abs_move | MOUSEEVENTF_LEFTUP)]);
            }
            "swipe" => {
                let x1 = ev.x.unwrap_or(0.5);
                let y1 = ev.y.unwrap_or(0.5);
                let x2 = ev.x2.unwrap_or(x1);
                let y2 = ev.y2.unwrap_or(y1);
                let steps = 6usize;
                let dur_ms = ev.duration_ms.unwrap_or(180).clamp(40, 800) as u64;
                let step_sleep = std::time::Duration::from_millis((dur_ms / steps as u64).max(5));

                let (sx, sy) = map_norm_to_virtual_desktop(x1, y1, tr, vr);
                send_inputs(&[mouse_input(sx, sy, 0, abs_move | MOUSEEVENTF_LEFTDOWN)]);
                for i in 1..=steps {
                    std::thread::sleep(step_sleep);
                    let t = i as f64 / steps as f64;
                    let (ix, iy) =
                        map_norm_to_virtual_desktop(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, tr, vr);
                    send_inputs(&[mouse_input(ix, iy, 0, abs_move)]);
                }
                let (ex, ey) = map_norm_to_virtual_desktop(x2, y2, tr, vr);
                send_inputs(&[mouse_input(ex, ey, 0, abs_move | MOUSEEVENTF_LEFTUP)]);
            }
            "scroll" => {
                if ev.x.is_some() && ev.y.is_some() {
                    send_inputs(&[mouse_input(nx, ny, 0, abs_move)]);
                }
                let delta = ev.delta_y.unwrap_or(0.0);
                if delta.is_finite() && delta.abs() > 0.001 {
                    let wheel_units = (delta * 120.0).round() as i32;
                    send_inputs(&[mouse_input(0, 0, wheel_units as u32, MOUSEEVENTF_WHEEL)]);
                }
            }
            "key_text" => {
                if let Some(ref text) = ev.text {
                    let mut inputs = Vec::new();
                    let mut prev_cr = false;
                    for unit in text.encode_utf16() {
                        if unit == b'\r' as u16 {
                            inputs.push(key_vk_input(VK_RETURN, false));
                            inputs.push(key_vk_input(VK_RETURN, true));
                            prev_cr = true;
                            continue;
                        }
                        if unit == b'\n' as u16 {
                            if !prev_cr {
                                inputs.push(key_vk_input(VK_RETURN, false));
                                inputs.push(key_vk_input(VK_RETURN, true));
                            }
                            prev_cr = false;
                            continue;
                        }
                        prev_cr = false;
                        if unit == b'\x08' as u16 {
                            inputs.push(key_vk_input(VK_BACK, false));
                            inputs.push(key_vk_input(VK_BACK, true));
                        } else if unit == b'\t' as u16 {
                            inputs.push(key_vk_input(VK_TAB, false));
                            inputs.push(key_vk_input(VK_TAB, true));
                        } else {
                            inputs.push(key_unicode_input(unit, false));
                            inputs.push(key_unicode_input(unit, true));
                        }
                    }
                    send_inputs(&inputs);
                }
            }
            "screen_dim_toggle" => {
                let _ = toggle_pc_screen_dim();
            }
            _ => {}
        }
    }

    const SPI_GETWINARRANGING: u32 = 0x0082;
    const SPI_SETWINARRANGING: u32 = 0x0083;
    const SPI_GETDOCKMOVING: u32 = 0x0090;
    const SPI_SETDOCKMOVING: u32 = 0x0091;
    const SPIF_SENDCHANGE: u32 = 0x0002;

    fn get_spi_bool(get_action: u32) -> bool {
        let mut val: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                get_action,
                0,
                (&mut val as *mut i32).cast::<c_void>(),
                0,
            )
        };
        if ok != 0 {
            val != 0
        } else {
            true
        }
    }

    fn set_spi_bool_with_flags(
        get_action: u32,
        set_action: u32,
        enabled: bool,
        flags: u32,
    ) -> bool {
        let _ = unsafe {
            SystemParametersInfoW(
                set_action,
                u32::from(enabled),
                std::ptr::null_mut(),
                flags,
            )
        };
        if get_spi_bool(get_action) == enabled {
            return true;
        }
        let pv = std::ptr::null_mut::<u8>()
            .wrapping_add(usize::from(enabled))
            .cast::<c_void>();
        let _ = unsafe { SystemParametersInfoW(set_action, 0, pv, flags) };
        get_spi_bool(get_action) == enabled
    }

    pub fn get_dock_moving_enabled() -> bool {
        get_spi_bool(SPI_GETDOCKMOVING)
    }

    pub fn set_dock_moving_session(enabled: bool) -> bool {
        set_spi_bool_with_flags(SPI_GETDOCKMOVING, SPI_SETDOCKMOVING, enabled, SPIF_SENDCHANGE)
    }

    pub fn get_win_arranging_enabled() -> bool {
        get_spi_bool(SPI_GETWINARRANGING)
    }

    pub fn set_win_arranging_session(enabled: bool) -> bool {
        set_spi_bool_with_flags(
            SPI_GETWINARRANGING,
            SPI_SETWINARRANGING,
            enabled,
            SPIF_SENDCHANGE,
        )
    }
}

#[cfg(not(windows))]
mod win32 {
    use super::*;

    pub fn list_monitors() -> Vec<MonitorInfo> {
        Vec::new()
    }

    pub fn set_monitor_resolution(
        _device_name: &str,
        _width: u32,
        _height: u32,
        _hz: u32,
    ) -> Result<(), String> {
        Err("Yalnızca Windows üzerinde desteklenir".to_string())
    }

    pub fn list_capturable_windows() -> Vec<WindowInfo> {
        Vec::new()
    }

    pub fn list_window_thumbnails(_thumb_max_w: u32) -> Vec<WindowThumbnail> {
        Vec::new()
    }

    pub fn restore_window_if_minimized(_hwnd: isize) -> bool {
        false
    }

    pub fn capture_window_encoded_if_changed(
        _hwnd: isize,
        _max_width: u16,
        _last_hash: Option<u64>,
        _force_keepalive: bool,
        _force_keyframe: bool,
        _encoder: &mut crate::video_hw::ScreenStreamEncoder,
    ) -> Result<ScreenStreamCaptureOutput, String> {
        Err("Windows ekran yakalama yalnızca Windows üzerinde desteklenir".to_string())
    }

    pub struct ScreenCapturer;
    impl Default for ScreenCapturer {
        fn default() -> Self {
            Self::new()
        }
    }
    impl ScreenCapturer {
        pub fn new() -> Self {
            Self
        }
        pub fn capture_rect_if_changed(
            &mut self,
            _rect: CaptureRect,
            _max_width: u16,
            _last_hash: Option<u64>,
            _force_keepalive: bool,
            _force_keyframe: bool,
            _encoder: &mut crate::video_hw::ScreenStreamEncoder,
        ) -> Result<ScreenStreamCaptureOutput, String> {
            Err("Yalnızca Windows üzerinde desteklenir".to_string())
        }
    }

    pub fn capture_rect_jpeg_on_current_desktop(
        _rect: CaptureRect,
        _max_width: u16,
        _quality: u8,
    ) -> Result<(u16, u16, Vec<u8>), String> {
        Err("Yalnızca Windows üzerinde desteklenir".to_string())
    }

    pub fn dispatch_send_input_public(_ev: &RemoteInputEvent, _target_rect: Option<CaptureRect>) {}

    pub fn apply_remote_input_for_window_with_mode(
        _ev: &RemoteInputEvent,
        _target_rect: Option<CaptureRect>,
        _target_hwnd: Option<isize>,
        _window_focus_and_return: bool,
    ) {
    }

    pub fn virtual_screen_rect() -> CaptureRect {
        CaptureRect {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        }
    }

    pub fn toggle_pc_screen_dim() -> bool {
        false
    }

    pub fn restore_pc_screen_dim() {}

    pub fn get_dock_moving_enabled() -> bool {
        true
    }

    pub fn set_dock_moving_session(_enabled: bool) -> bool {
        false
    }

    pub fn get_win_arranging_enabled() -> bool {
        true
    }

    pub fn set_win_arranging_session(_enabled: bool) -> bool {
        false
    }
}

pub use win32::{
    apply_remote_input_for_window_with_mode, capture_rect_jpeg_on_current_desktop,
    capture_window_encoded_if_changed, dispatch_send_input_public, get_dock_moving_enabled,
    get_win_arranging_enabled, list_capturable_windows, list_monitors, list_window_thumbnails,
    restore_pc_screen_dim, restore_window_if_minimized, set_dock_moving_session,
    set_monitor_resolution, set_win_arranging_session, toggle_pc_screen_dim, virtual_screen_rect,
    ScreenCapturer,
};

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    struct DockMovingTestGuard {
        dock_moving: bool,
        win_arranging: bool,
    }
    impl Drop for DockMovingTestGuard {
        fn drop(&mut self) {
            let _ = set_dock_moving_session(self.dock_moving);
            let _ = set_win_arranging_session(self.win_arranging);
        }
    }

    #[test]
    fn smooth_edge_crossing_disables_and_restores_dock_moving() {
        let orig_dock = get_dock_moving_enabled();
        let orig_win_arr = get_win_arranging_enabled();
        let _guard = DockMovingTestGuard {
            dock_moving: orig_dock,
            win_arranging: orig_win_arr,
        };
        assert!(apply_smooth_edge_crossing());
        assert!(!get_dock_moving_enabled());
        assert!(!get_win_arranging_enabled());
        restore_smooth_edge_crossing();
        assert_eq!(get_dock_moving_enabled(), orig_dock);
        assert_eq!(get_win_arranging_enabled(), orig_win_arr);
    }
}
