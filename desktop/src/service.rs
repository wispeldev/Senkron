use crate::protocol::RemoteInputEvent;
use crate::screen::{capture_rect_jpeg_on_current_desktop, dispatch_send_input_public};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener as StdTcpListener, TcpStream as StdTcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const SERVICE_NAME: &str = "SenkronService";
pub const SERVICE_DISPLAY_NAME: &str = "Senkron Uzaktan Erişim ve Sistem Hizmeti";
pub const SERVICE_DESCRIPTION: &str =
    "Senkron için UAC istemleri ve Windows Kilit Ekranı üzerinde kesintisiz ekran yakalama ve girdi desteği sağlar.";
pub const SERVICE_BRIDGE_ADDR: &str = "127.0.0.1:45873";

const IPC_KEY_FILE_NAME: &str = "ipc.key";
const MAX_HELPER_WORKERS: usize = 4;
const MAX_HELPER_LINE_BYTES: u64 = 65_536;
const HELPER_CONNECT_TIMEOUT: Duration = Duration::from_millis(120);
const HELPER_IO_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceInstallStatus {
    Running,
    Stopped,
    NotInstalled,
}

impl ServiceInstallStatus {
    pub fn badge_text(self) -> &'static str {
        match self {
            Self::Running => "Kurulu ve Çalışıyor",
            Self::Stopped => "Kurulu (Durduruldu)",
            Self::NotInstalled => "Kurulu Değil",
        }
    }

    pub fn is_installed(self) -> bool {
        matches!(self, Self::Running | Self::Stopped)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum HelperRequest {
    Ping,
    YieldWsPort,
    CaptureSecure {
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        max_width: u16,
        quality: u8,
    },
    SendInputSecure {
        action: String,
        x: Option<f64>,
        y: Option<f64>,
        x2: Option<f64>,
        y2: Option<f64>,
        duration_ms: Option<i64>,
        delta_y: Option<f64>,
        text: Option<String>,
        rect_left: Option<i32>,
        rect_top: Option<i32>,
        rect_width: Option<i32>,
        rect_height: Option<i32>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "res", rename_all = "snake_case")]
pub enum HelperResponse {
    Pong {
        secure_desktop: bool,
    },
    Yielded,
    Captured {
        width: u16,
        height: u16,
        jpeg_b64: String,
    },
    InputApplied,
    Error {
        message: String,
    },
}

#[cfg(windows)]
mod win32 {
    use super::*;

    pub type ScHandle = *mut c_void;
    pub type ServiceStatusHandle = *mut c_void;
    pub type Hdesk = *mut c_void;

    pub const SC_MANAGER_CONNECT: u32 = 0x0001;
    pub const SC_MANAGER_CREATE_SERVICE: u32 = 0x0002;
    pub const SERVICE_QUERY_CONFIG: u32 = 0x0001;
    pub const SERVICE_CHANGE_CONFIG: u32 = 0x0002;
    pub const SERVICE_QUERY_STATUS: u32 = 0x0004;
    pub const SERVICE_START: u32 = 0x0010;
    pub const SERVICE_STOP: u32 = 0x0020;
    pub const DELETE: u32 = 0x0001_0000;
    pub const SERVICE_ALL_ACCESS: u32 = 0x000F_01FF;

    pub const SERVICE_WIN32_OWN_PROCESS: u32 = 0x0000_0010;
    pub const SERVICE_AUTO_START: u32 = 0x0000_0002;
    pub const SERVICE_ERROR_NORMAL: u32 = 0x0000_0001;
    pub const SERVICE_CONFIG_DESCRIPTION: u32 = 1;

    pub const SERVICE_STOPPED: u32 = 0x0000_0001;
    pub const SERVICE_START_PENDING: u32 = 0x0000_0002;
    pub const SERVICE_STOP_PENDING: u32 = 0x0000_0003;
    pub const SERVICE_RUNNING: u32 = 0x0000_0004;
    pub const SERVICE_CONTINUE_PENDING: u32 = 0x0000_0005;

    pub const SERVICE_ACCEPT_STOP: u32 = 0x0000_0001;
    pub const SERVICE_ACCEPT_SHUTDOWN: u32 = 0x0000_0004;
    pub const SERVICE_ACCEPT_SESSIONCHANGE: u32 = 0x0000_0080;

    pub const SERVICE_CONTROL_STOP: u32 = 0x0000_0001;
    pub const SERVICE_CONTROL_INTERROGATE: u32 = 0x0000_0004;
    pub const SERVICE_CONTROL_SHUTDOWN: u32 = 0x0000_0005;
    pub const SERVICE_CONTROL_SESSIONCHANGE: u32 = 0x0000_000E;

    pub const NO_ERROR: u32 = 0;
    pub const ERROR_ACCESS_DENIED: u32 = 5;
    pub const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
    pub const ERROR_SERVICE_ALREADY_RUNNING: u32 = 1056;
    pub const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
    pub const ERROR_SERVICE_EXISTS: u32 = 1073;

    pub const UOI_NAME: u32 = 2;
    pub const DESKTOP_READOBJECTS: u32 = 0x0001;
    pub const DESKTOP_ACCESS_ALL: u32 = 0x0200_0000; // MAXIMUM_ALLOWED

    pub const SDDL_REVISION_1: u32 = 1;
    pub const SE_FILE_OBJECT: u32 = 1;
    pub const DACL_SECURITY_INFORMATION: u32 = 0x0000_0004;
    pub const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;

    #[repr(C)]
    pub struct ServiceStatus {
        pub dw_service_type: u32,
        pub dw_current_state: u32,
        pub dw_controls_accepted: u32,
        pub dw_win32_exit_code: u32,
        pub dw_service_specific_exit_code: u32,
        pub dw_check_point: u32,
        pub dw_wait_hint: u32,
    }

    #[repr(C)]
    pub struct ServiceTableEntryW {
        pub lp_service_name: *const u16,
        pub lp_service_proc: Option<extern "system" fn(u32, *mut *mut u16)>,
    }

    #[repr(C)]
    pub struct ServiceDescriptionW {
        pub lp_description: *const u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        pub fn OpenSCManagerW(
            lpMachineName: *const u16,
            lpDatabaseName: *const u16,
            dwDesiredAccess: u32,
        ) -> ScHandle;
        pub fn OpenServiceW(
            hSCManager: ScHandle,
            lpServiceName: *const u16,
            dwDesiredAccess: u32,
        ) -> ScHandle;
        pub fn CreateServiceW(
            hSCManager: ScHandle,
            lpServiceName: *const u16,
            lpDisplayName: *const u16,
            dwDesiredAccess: u32,
            dwServiceType: u32,
            dwStartType: u32,
            dwErrorControl: u32,
            lpBinaryPathName: *const u16,
            lpLoadOrderGroup: *const u16,
            lpdwTagId: *mut u32,
            lpDependencies: *const u16,
            lpServiceStartName: *const u16,
            lpPassword: *const u16,
        ) -> ScHandle;
        pub fn ChangeServiceConfigW(
            hService: ScHandle,
            dwServiceType: u32,
            dwStartType: u32,
            dwErrorControl: u32,
            lpBinaryPathName: *const u16,
            lpLoadOrderGroup: *const u16,
            lpdwTagId: *mut u32,
            lpDependencies: *const u16,
            lpServiceStartName: *const u16,
            lpPassword: *const u16,
            lpDisplayName: *const u16,
        ) -> i32;
        pub fn ChangeServiceConfig2W(
            hService: ScHandle,
            dwInfoLevel: u32,
            lpInfo: *const c_void,
        ) -> i32;
        pub fn StartServiceW(
            hService: ScHandle,
            dwNumServiceArgs: u32,
            lpServiceArgVectors: *const *const u16,
        ) -> i32;
        pub fn ControlService(
            hService: ScHandle,
            dwControl: u32,
            lpServiceStatus: *mut ServiceStatus,
        ) -> i32;
        pub fn DeleteService(hService: ScHandle) -> i32;
        pub fn QueryServiceStatus(hService: ScHandle, lpServiceStatus: *mut ServiceStatus) -> i32;
        pub fn CloseServiceHandle(hSCObject: ScHandle) -> i32;
        pub fn StartServiceCtrlDispatcherW(lpServiceStartTable: *const ServiceTableEntryW) -> i32;
        pub fn RegisterServiceCtrlHandlerExW(
            lpServiceName: *const u16,
            lpHandlerProc: extern "system" fn(u32, u32, *mut c_void, *mut c_void) -> u32,
            lpContext: *mut c_void,
        ) -> ServiceStatusHandle;
        pub fn SetServiceStatus(
            hServiceStatus: ServiceStatusHandle,
            lpServiceStatus: *const ServiceStatus,
        ) -> i32;
        pub fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            StringSecurityDescriptor: *const u16,
            StringSDRevision: u32,
            SecurityDescriptor: *mut *mut c_void,
            SecurityDescriptorSize: *mut u32,
        ) -> i32;
        pub fn GetSecurityDescriptorDacl(
            pSecurityDescriptor: *mut c_void,
            lpbDaclPresent: *mut i32,
            pDacl: *mut *mut c_void,
            lpbDaclDefaulted: *mut i32,
        ) -> i32;
        pub fn SetNamedSecurityInfoW(
            pObjectName: *mut u16,
            ObjectType: u32,
            SecurityInfo: u32,
            psidOwner: *mut c_void,
            psidGroup: *mut c_void,
            pDacl: *mut c_void,
            pSacl: *mut c_void,
        ) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn OpenInputDesktop(dwFlags: u32, fInherit: i32, dwDesiredAccess: u32) -> Hdesk;
        pub fn SetThreadDesktop(hDesktop: Hdesk) -> i32;
        pub fn GetThreadDesktop(dwThreadId: u32) -> Hdesk;
        pub fn CloseDesktop(hDesktop: Hdesk) -> i32;
        pub fn GetUserObjectInformationW(
            hObj: Hdesk,
            nIndex: i32,
            pvInfo: *mut c_void,
            nLength: u32,
            lpnLengthNeeded: *mut u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn ShellExecuteW(
            hwnd: *mut c_void,
            lpOperation: *const u16,
            lpFile: *const u16,
            lpParameters: *const u16,
            lpDirectory: *const u16,
            nShowCmd: i32,
        ) -> isize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThreadId() -> u32;
        pub fn GetCurrentProcessId() -> u32;
        pub fn ProcessIdToSessionId(dwProcessId: u32, pSessionId: *mut u32) -> i32;
        pub fn WTSGetActiveConsoleSessionId() -> u32;
        pub fn LocalFree(hMem: *mut c_void) -> *mut c_void;
        pub fn GetLastError() -> u32;
    }

    pub struct ScGuard(pub ScHandle);
    impl Drop for ScGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseServiceHandle(self.0);
                }
            }
        }
    }
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Queries the current installation/running state of `SenkronService` without requiring admin privileges.
pub fn query_service_status_safe() -> ServiceInstallStatus {
    #[cfg(windows)]
    {
        use win32::*;
        unsafe {
            let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
            if scm.is_null() {
                return ServiceInstallStatus::NotInstalled;
            }
            let _scm_guard = ScGuard(scm);
            let name_w = to_wide_null(SERVICE_NAME);
            let svc = OpenServiceW(scm, name_w.as_ptr(), SERVICE_QUERY_STATUS);
            if svc.is_null() {
                return ServiceInstallStatus::NotInstalled;
            }
            let _svc_guard = ScGuard(svc);
            let mut st = ServiceStatus {
                dw_service_type: 0,
                dw_current_state: 0,
                dw_controls_accepted: 0,
                dw_win32_exit_code: 0,
                dw_service_specific_exit_code: 0,
                dw_check_point: 0,
                dw_wait_hint: 0,
            };
            if QueryServiceStatus(svc, &mut st) == 0 {
                return ServiceInstallStatus::Stopped;
            }
            match st.dw_current_state {
                SERVICE_RUNNING | SERVICE_START_PENDING | SERVICE_CONTINUE_PENDING => {
                    ServiceInstallStatus::Running
                }
                _ => ServiceInstallStatus::Stopped,
            }
        }
    }
    #[cfg(not(windows))]
    {
        ServiceInstallStatus::NotInstalled
    }
}

#[cfg(windows)]
fn query_input_desktop_name_win32() -> Result<String, u32> {
    use win32::*;
    unsafe {
        let hdesk = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if hdesk.is_null() {
            return Err(GetLastError());
        }
        let mut buf = [0u16; 128];
        let mut needed: u32 = 0;
        let ok = GetUserObjectInformationW(
            hdesk,
            UOI_NAME as i32,
            buf.as_mut_ptr() as *mut c_void,
            (buf.len() * 2) as u32,
            &mut needed,
        );
        let err = if ok == 0 { GetLastError() } else { 0 };
        let _ = CloseDesktop(hdesk);
        if ok == 0 {
            return Err(err);
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(String::from_utf16_lossy(&buf[..end]))
    }
}

/// Returns the name of the active Windows input desktop (e.g. `"Default"` or `"Winlogon"`).
pub fn active_input_desktop_name() -> Option<String> {
    #[cfg(windows)]
    {
        query_input_desktop_name_win32().ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Returns `true` when the active input desktop is Windows Secure Desktop / Lock Screen (`Winlogon` / `Screen-saver`),
/// or when `OpenInputDesktop(DESKTOP_READOBJECTS)` fails with `ERROR_ACCESS_DENIED` from an unprivileged GUI process.
pub fn is_secure_desktop_active() -> bool {
    #[cfg(windows)]
    {
        match query_input_desktop_name_win32() {
            Ok(name) => {
                name.eq_ignore_ascii_case("Winlogon") || name.eq_ignore_ascii_case("Screen-saver")
            }
            Err(err) => err == win32::ERROR_ACCESS_DENIED,
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Returns `true` when the current process is running in Windows Session 0 (service session).
pub fn is_running_in_session_zero() -> bool {
    #[cfg(windows)]
    {
        let mut sid: u32 = u32::MAX;
        let ok = unsafe { win32::ProcessIdToSessionId(win32::GetCurrentProcessId(), &mut sid) };
        ok != 0 && sid == 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Returns `true` when running inside Session 0 while an active interactive console session (> 0)
/// exists, meaning direct `OpenInputDesktop`/`BitBlt` calls are blocked by Session 0 isolation.
pub fn is_session_zero_isolated() -> bool {
    #[cfg(windows)]
    {
        if !is_running_in_session_zero() {
            return false;
        }
        let active_sid = unsafe { win32::WTSGetActiveConsoleSessionId() };
        active_sid != 0 && active_sid != u32::MAX
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Temporarily switches the calling worker thread to the active Windows input desktop (`Winlogon` / `Default`).
pub struct ThreadDesktopGuard {
    #[cfg(windows)]
    prev_desk: win32::Hdesk,
    #[cfg(windows)]
    new_desk: win32::Hdesk,
}

impl ThreadDesktopGuard {
    pub fn enter_input_desktop() -> Self {
        #[cfg(windows)]
        {
            use win32::*;
            unsafe {
                let prev = GetThreadDesktop(GetCurrentThreadId());
                let hdesk = OpenInputDesktop(0, 0, DESKTOP_ACCESS_ALL);
                if !hdesk.is_null() && SetThreadDesktop(hdesk) != 0 {
                    Self {
                        prev_desk: prev,
                        new_desk: hdesk,
                    }
                } else {
                    if !hdesk.is_null() {
                        let _ = CloseDesktop(hdesk);
                    }
                    Self {
                        prev_desk: std::ptr::null_mut(),
                        new_desk: std::ptr::null_mut(),
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            Self {}
        }
    }

    pub fn switched(&self) -> bool {
        #[cfg(windows)]
        {
            !self.new_desk.is_null()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

impl Drop for ThreadDesktopGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use win32::*;
            unsafe {
                if !self.new_desk.is_null() {
                    if !self.prev_desk.is_null() && self.prev_desk != self.new_desk {
                        let _ = SetThreadDesktop(self.prev_desk);
                    }
                    let _ = CloseDesktop(self.new_desk);
                }
            }
        }
    }
}

/// Installs (or updates) and starts `SenkronService` as `LocalSystem` with `SERVICE_AUTO_START`.
pub fn install_and_start_service(data_dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use win32::*;
        let exe = std::env::current_exe()
            .map_err(|e| format!("Çalıştırılabilir dosya yolu alınamadı: {e}"))?;
        let bin_cmd = format!(
            "\"{}\" --service --data-dir \"{}\"",
            exe.display(),
            data_dir.display()
        );
        let scm_w = unsafe {
            OpenSCManagerW(
                std::ptr::null(),
                std::ptr::null(),
                SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE,
            )
        };
        if scm_w.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format!(
                "Hizmet Yöneticisi açılamadı (yönetici izni gerekli, kod {err})"
            ));
        }
        let _scm_guard = ScGuard(scm_w);

        let name_w = to_wide_null(SERVICE_NAME);
        let display_w = to_wide_null(SERVICE_DISPLAY_NAME);
        let bin_w = to_wide_null(&bin_cmd);
        let desc_w = to_wide_null(SERVICE_DESCRIPTION);

        let mut svc = unsafe {
            CreateServiceW(
                scm_w,
                name_w.as_ptr(),
                display_w.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };

        if svc.is_null() {
            let err = unsafe { GetLastError() };
            if err == ERROR_SERVICE_EXISTS {
                svc = unsafe {
                    OpenServiceW(
                        scm_w,
                        name_w.as_ptr(),
                        SERVICE_CHANGE_CONFIG | SERVICE_START | SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG,
                    )
                };
                if svc.is_null() {
                    let e2 = unsafe { GetLastError() };
                    return Err(format!("Mevcut hizmet açılamadı (kod {e2})"));
                }
                let ok = unsafe {
                    ChangeServiceConfigW(
                        svc,
                        SERVICE_WIN32_OWN_PROCESS,
                        SERVICE_AUTO_START,
                        SERVICE_ERROR_NORMAL,
                        bin_w.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null_mut(),
                        std::ptr::null(),
                        std::ptr::null(),
                        std::ptr::null(),
                        display_w.as_ptr(),
                    )
                };
                if ok == 0 {
                    let e2 = unsafe { GetLastError() };
                    let _ = ScGuard(svc);
                    return Err(format!("Hizmet yapılandırması güncellenemedi (kod {e2})"));
                }
            } else {
                return Err(format!("Hizmet oluşturulamadı (kod {err})"));
            }
        }
        let _svc_guard = ScGuard(svc);

        let desc_info = ServiceDescriptionW {
            lp_description: desc_w.as_ptr(),
        };
        unsafe {
            let _ = ChangeServiceConfig2W(
                svc,
                SERVICE_CONFIG_DESCRIPTION,
                &desc_info as *const ServiceDescriptionW as *const c_void,
            );
        }

        let started = unsafe { StartServiceW(svc, 0, std::ptr::null()) };
        if started == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_SERVICE_ALREADY_RUNNING {
                return Err(format!("Hizmet başlatılamadı (kod {err})"));
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = data_dir;
        Err("Windows hizmetleri yalnızca Windows'ta desteklenir".to_string())
    }
}

/// Stops and uninstalls `SenkronService` cleanly.
pub fn stop_and_uninstall_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        use win32::*;
        let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        if scm.is_null() {
            let err = unsafe { GetLastError() };
            return Err(format!(
                "Hizmet Yöneticisi açılamadı (yönetici izni gerekli, kod {err})"
            ));
        }
        let _scm_guard = ScGuard(scm);
        let name_w = to_wide_null(SERVICE_NAME);
        let svc = unsafe {
            OpenServiceW(
                scm,
                name_w.as_ptr(),
                SERVICE_STOP | SERVICE_QUERY_STATUS | DELETE,
            )
        };
        if svc.is_null() {
            let err = unsafe { GetLastError() };
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                return Ok(());
            }
            return Err(format!("Hizmet açılamadı (kod {err})"));
        }
        let _svc_guard = ScGuard(svc);

        let mut st = ServiceStatus {
            dw_service_type: 0,
            dw_current_state: 0,
            dw_controls_accepted: 0,
            dw_win32_exit_code: 0,
            dw_service_specific_exit_code: 0,
            dw_check_point: 0,
            dw_wait_hint: 0,
        };
        unsafe {
            let _ = ControlService(svc, SERVICE_CONTROL_STOP, &mut st);
        }
        for _ in 0..25 {
            if unsafe { QueryServiceStatus(svc, &mut st) } == 0
                || st.dw_current_state == SERVICE_STOPPED
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        if unsafe { DeleteService(svc) } == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("Hizmet kaldırılamadı (kod {err})"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Windows hizmetleri yalnızca Windows'ta desteklenir".to_string())
    }
}

/// Triggers an elevated (`runas`) child invocation of the current binary to install or uninstall `SenkronService`.
pub fn launch_elevated_service_action(
    install: bool,
    data_dir: Option<&Path>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use win32::*;
        let exe = std::env::current_exe()
            .map_err(|e| format!("Çalıştırılabilir dosya yolu alınamadı: {e}"))?;
        let verb = to_wide_null("runas");
        let file = to_wide_null(&exe.to_string_lossy());
        let params_str = if install {
            if let Some(dir) = data_dir {
                format!("--install-service --data-dir \"{}\"", dir.display())
            } else {
                "--install-service".to_string()
            }
        } else {
            "--uninstall-service".to_string()
        };
        let params = to_wide_null(&params_str);
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                0, // SW_HIDE
            )
        };
        if res <= 32 {
            return Err(
                "Yönetici izni onaylanmadı veya hizmet işlemi başlatılamadı".to_string(),
            );
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (install, data_dir);
        Err("Windows hizmetleri yalnızca Windows'ta desteklenir".to_string())
    }
}

// ---- Loopback Helper Bridge Authentication & Client (used by GUI when UAC/Secure Desktop is active) ----

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HelperEnvelope {
    token: String,
    req: HelperRequest,
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn generate_ipc_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn is_valid_ipc_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn ipc_key_candidates(data_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::with_capacity(3);
    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        let trimmed = program_data.trim();
        if !trimmed.is_empty() {
            out.push(PathBuf::from(trimmed).join("Senkron").join(IPC_KEY_FILE_NAME));
        }
    }
    if let Some(dir) = data_dir {
        let p = dir.join(IPC_KEY_FILE_NAME);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if let Some(local) = dirs::data_dir() {
        let p = local.join("Senkron").join(IPC_KEY_FILE_NAME);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

static CUSTOM_IPC_DATA_DIR: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Registers a custom `--data-dir` path so `load_ipc_token()` checks it alongside `%PROGRAMDATA%\Senkron`.
pub fn set_ipc_data_dir(dir: &Path) {
    let mut guard = CUSTOM_IPC_DATA_DIR
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *guard = Some(dir.to_path_buf());
}

fn apply_ipc_key_dacl(path: &Path) {
    #[cfg(windows)]
    {
        use win32::*;
        // Protected DACL: LocalSystem (GA), Administrators (GA), Interactive Users (GR)
        let sddl_w = to_wide_null("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GR;;;IU)");
        let mut path_w = to_wide_null(&path.to_string_lossy());
        unsafe {
            let mut sd: *mut c_void = std::ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl_w.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                std::ptr::null_mut(),
            ) != 0
                && !sd.is_null()
            {
                let mut dacl_present: i32 = 0;
                let mut dacl_defaulted: i32 = 0;
                let mut dacl: *mut c_void = std::ptr::null_mut();
                if GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted)
                    != 0
                    && dacl_present != 0
                {
                    let _ = SetNamedSecurityInfoW(
                        path_w.as_mut_ptr(),
                        SE_FILE_OBJECT,
                        DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        dacl,
                        std::ptr::null_mut(),
                    );
                }
                let _ = LocalFree(sd);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

fn write_ipc_token_atomic(path: &Path, token: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("key.tmp");
    std::fs::write(&tmp, token.as_bytes())?;
    apply_ipc_key_dacl(&tmp);
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(path);
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err(err);
        }
    }
    apply_ipc_key_dacl(path);
    Ok(())
}

fn init_and_persist_ipc_token(data_dir: &Path) -> String {
    let token = generate_ipc_token();
    for path in ipc_key_candidates(Some(data_dir)).into_iter().take(2) {
        let _ = write_ipc_token_atomic(&path, &token);
    }
    token
}

fn remove_ipc_tokens(data_dir: &Path) {
    for path in ipc_key_candidates(Some(data_dir)).into_iter().take(2) {
        let _ = std::fs::remove_file(path);
    }
}

fn load_ipc_token() -> Result<String, String> {
    let custom_dir = CUSTOM_IPC_DATA_DIR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    for path in ipc_key_candidates(custom_dir.as_deref()) {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let trimmed = raw.trim();
            if is_valid_ipc_token(trimmed) {
                return Ok(trimmed.to_string());
            }
        }
    }
    Err("Sistem servisi köprü kimlik anahtarı bulunamadı".to_string())
}

fn verify_helper_envelope(line: &str, expected_token: &str) -> Result<HelperRequest, String> {
    if !is_valid_ipc_token(expected_token) {
        return Err("Yetkisiz köprü isteği".to_string());
    }
    let env: HelperEnvelope =
        serde_json::from_str(line.trim()).map_err(|_| "Yetkisiz köprü isteği".to_string())?;
    let provided = env.token.trim();
    if !is_valid_ipc_token(provided)
        || !constant_time_eq(provided.as_bytes(), expected_token.as_bytes())
    {
        return Err("Yetkisiz köprü isteği".to_string());
    }
    Ok(env.req)
}

pub fn send_helper_request(req: &HelperRequest) -> Result<HelperResponse, String> {
    let token = load_ipc_token()?;
    let addr: SocketAddr = SERVICE_BRIDGE_ADDR
        .parse()
        .map_err(|e| format!("Köprü adresi hatası: {e}"))?;
    let mut stream = StdTcpStream::connect_timeout(&addr, HELPER_CONNECT_TIMEOUT)
        .map_err(|e| format!("Sistem servisi köprüsüne bağlanılamadı: {e}"))?;
    let _ = stream.set_read_timeout(Some(HELPER_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HELPER_IO_TIMEOUT));
    let _ = stream.set_nodelay(true);

    let env = HelperEnvelope {
        token,
        req: req.clone(),
    };
    let line = serde_json::to_string(&env).map_err(|e| format!("İstek JSON hatası: {e}"))?;
    stream
        .write_all(line.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Köprü yazma hatası: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader
        .read_line(&mut resp_line)
        .map_err(|e| format!("Köprü okuma hatası: {e}"))?;
    serde_json::from_str::<HelperResponse>(resp_line.trim())
        .map_err(|e| format!("Köprü yanıtı çözümlenemedi: {e}"))
}

// ---- Windows Service Runtime & Conflict-Free Port 45872/45873 Host ----

#[cfg(windows)]
static SERVICE_DATA_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
#[cfg(windows)]
static SERVICE_STOP_FLAG: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static SERVICE_STATUS_HANDLE: std::sync::atomic::AtomicIsize =
    std::sync::atomic::AtomicIsize::new(0);

#[cfg(windows)]
fn set_scm_state(state: u32, controls_accepted: u32, exit_code: u32, wait_hint: u32) {
    use win32::*;
    let handle = SERVICE_STATUS_HANDLE.load(Ordering::SeqCst) as ServiceStatusHandle;
    if handle.is_null() {
        return;
    }
    let st = ServiceStatus {
        dw_service_type: SERVICE_WIN32_OWN_PROCESS,
        dw_current_state: state,
        dw_controls_accepted: controls_accepted,
        dw_win32_exit_code: exit_code,
        dw_service_specific_exit_code: 0,
        dw_check_point: 0,
        dw_wait_hint: wait_hint,
    };
    unsafe {
        let _ = SetServiceStatus(handle, &st);
    }
}

#[cfg(windows)]
extern "system" fn service_ctrl_handler(
    dw_control: u32,
    _dw_event_type: u32,
    _lp_event_data: *mut c_void,
    _lp_context: *mut c_void,
) -> u32 {
    use win32::*;
    match dw_control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            set_scm_state(SERVICE_STOP_PENDING, 0, 0, 4000);
            SERVICE_STOP_FLAG.store(true, Ordering::SeqCst);
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE | SERVICE_CONTROL_SESSIONCHANGE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

#[cfg(windows)]
extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
    use win32::*;
    let name_w = to_wide_null(SERVICE_NAME);
    let handle = unsafe {
        RegisterServiceCtrlHandlerExW(name_w.as_ptr(), service_ctrl_handler, std::ptr::null_mut())
    };
    if handle.is_null() {
        return;
    }
    SERVICE_STATUS_HANDLE.store(handle as isize, Ordering::SeqCst);
    set_scm_state(SERVICE_START_PENDING, 0, 0, 3000);
    set_scm_state(
        SERVICE_RUNNING,
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | SERVICE_ACCEPT_SESSIONCHANGE,
        0,
        0,
    );

    let data_dir = SERVICE_DATA_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."));
    run_service_worker_loop(data_dir, &SERVICE_STOP_FLAG);

    set_scm_state(SERVICE_STOPPED, 0, 0, 0);
}

/// Runs the Windows SCM service dispatcher (`--service --data-dir <path>`).
pub fn run_windows_service_dispatcher(data_dir: PathBuf) -> Result<(), String> {
    #[cfg(windows)]
    {
        use win32::*;
        let _ = SERVICE_DATA_DIR.set(data_dir);
        let name_w = to_wide_null(SERVICE_NAME);
        let table = [
            ServiceTableEntryW {
                lp_service_name: name_w.as_ptr(),
                lp_service_proc: Some(service_main),
            },
            ServiceTableEntryW {
                lp_service_name: std::ptr::null(),
                lp_service_proc: None,
            },
        ];
        if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("SCM dispatcher başlatılamadı (kod {err})"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = data_dir;
        Err("Windows hizmetleri yalnızca Windows'ta desteklenir".to_string())
    }
}

/// Service worker loop:
/// 1) Runs the elevated loopback helper bridge (`127.0.0.1:45873`) for UAC / Winlogon capture & input.
/// 2) When port `45872` is free (Lock Screen / GUI closed), hosts the headless `SyncEngine` (`45871`/`45872` + P2P).
/// 3) Yields `45872` immediately if the user's GUI asks via `YieldWsPort`, staying alive as the UAC helper!
pub fn run_service_worker_loop(data_dir: PathBuf, stop_flag: &AtomicBool) {
    let yield_requested = Arc::new(AtomicBool::new(false));
    let bridge_stop = Arc::new(AtomicBool::new(false));
    let ipc_token = Arc::new(init_and_persist_ipc_token(&data_dir));

    let yr_bridge = Arc::clone(&yield_requested);
    let bs_bridge = Arc::clone(&bridge_stop);
    let tok_bridge = Arc::clone(&ipc_token);
    let bridge_thread = std::thread::spawn(move || {
        run_loopback_helper_server(yr_bridge, bs_bridge, tok_bridge);
    });

    while !stop_flag.load(Ordering::Relaxed) {
        if yield_requested.swap(false, Ordering::SeqCst) {
            // Give GUI a short window to claim port 45872
            for _ in 0..20 {
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            continue;
        }

        // Check whether port 45872 is currently free before spinning up headless SyncEngine
        let ws_addr = format!("0.0.0.0:{}", crate::protocol::WS_SERVER_PORT);
        let probe = StdTcpListener::bind(&ws_addr);
        let port_free = match probe {
            Ok(l) => {
                drop(l);
                true
            }
            Err(_) => false,
        };

        if !port_free {
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }

        let Ok(store) = crate::store::NoteStore::load_or_init(data_dir.clone()) else {
            std::thread::sleep(Duration::from_millis(2000));
            continue;
        };
        let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(6)
            .thread_stack_size(512 * 1024)
            .enable_all()
            .build()
        else {
            std::thread::sleep(Duration::from_millis(2000));
            continue;
        };

        let yr_loop = Arc::clone(&yield_requested);
        rt.block_on(async move {
            let (ui_tx, mut ui_rx) = tokio::sync::mpsc::unbounded_channel();
            let engine = crate::network::SyncEngine::new_with_options(
                store,
                crate::protocol::WS_SERVER_PORT,
                ui_tx,
                false,
                crate::protocol::PAIR_TTL_MS,
            );
            tokio::spawn(async move { while ui_rx.recv().await.is_some() {} });

            if engine.start_ws_server().await.is_err() {
                return;
            }
            let _ = engine
                .start_udp_discovery(crate::network::default_udp_port())
                .await;
            engine.start_p2p_listener().await;

            while !stop_flag.load(Ordering::Relaxed) && !yr_loop.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            engine.shutdown_all().await;
        });
    }

    bridge_stop.store(true, Ordering::SeqCst);
    let _ = bridge_thread.join();
    remove_ipc_tokens(&data_dir);
}

#[cfg(windows)]
fn bind_exclusive_loopback_listener(addr: &str) -> std::io::Result<StdTcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    use std::os::windows::io::AsRawSocket;
    #[link(name = "ws2_32")]
    extern "system" {
        fn setsockopt(
            s: usize,
            level: i32,
            optname: i32,
            optval: *const u8,
            optlen: i32,
        ) -> i32;
    }
    const SOL_SOCKET: i32 = 0xFFFF;
    const SO_EXCLUSIVEADDRUSE: i32 = -5;

    let sock_addr: SocketAddr = addr
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    let on: i32 = 1;
    let rc = unsafe {
        setsockopt(
            socket.as_raw_socket() as usize,
            SOL_SOCKET,
            SO_EXCLUSIVEADDRUSE,
            (&on as *const i32).cast::<u8>(),
            std::mem::size_of::<i32>() as i32,
        )
    };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    socket.bind(&sock_addr.into())?;
    socket.listen(16)?;
    Ok(socket.into())
}

#[cfg(not(windows))]
fn bind_exclusive_loopback_listener(addr: &str) -> std::io::Result<StdTcpListener> {
    StdTcpListener::bind(addr)
}

struct WorkerSlotGuard(Arc<AtomicUsize>);

impl Drop for WorkerSlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn try_acquire_worker_slot(active: &Arc<AtomicUsize>) -> Option<WorkerSlotGuard> {
    let mut cur = active.load(Ordering::Acquire);
    loop {
        if cur >= MAX_HELPER_WORKERS {
            return None;
        }
        match active.compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(WorkerSlotGuard(Arc::clone(active))),
            Err(actual) => cur = actual,
        }
    }
}

fn send_helper_response(stream: &mut StdTcpStream, resp: &HelperResponse) {
    if let Ok(out) = serde_json::to_string(resp) {
        let _ = stream.write_all(out.as_bytes());
        let _ = stream.write_all(b"\n");
        let _ = stream.flush();
    }
}

fn run_loopback_helper_server(
    yield_requested: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    ipc_token: Arc<String>,
) {
    let listener = loop {
        if stop_flag.load(Ordering::Relaxed) {
            return;
        }
        match bind_exclusive_loopback_listener(SERVICE_BRIDGE_ADDR) {
            Ok(l) => break l,
            Err(_) => {
                for _ in 0..10 {
                    if stop_flag.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    };
    let _ = listener.set_nonblocking(true);
    let active_workers = Arc::new(AtomicUsize::new(0));

    while !stop_flag.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                // On Windows, accepted sockets inherit nonblocking mode from the listener;
                // reset immediately so read_line/write_all never fail with WSAEWOULDBLOCK.
                let _ = stream.set_nonblocking(false);
                let Some(slot_guard) = try_acquire_worker_slot(&active_workers) else {
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(100)));
                    send_helper_response(
                        &mut stream,
                        &HelperResponse::Error {
                            message: "Köprü meşgul".to_string(),
                        },
                    );
                    continue;
                };
                let yr = Arc::clone(&yield_requested);
                let tok = Arc::clone(&ipc_token);
                std::thread::spawn(move || {
                    let _guard = slot_guard;
                    handle_helper_client(stream, &yr, &tok);
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

fn handle_helper_client(
    mut stream: StdTcpStream,
    yield_requested: &AtomicBool,
    expected_token: &str,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(HELPER_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HELPER_IO_TIMEOUT));
    let _ = stream.set_nodelay(true);

    let mut line = String::new();
    {
        let mut reader = BufReader::new((&stream).take(MAX_HELPER_LINE_BYTES + 1));
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            return;
        }
    }
    if line.len() as u64 > MAX_HELPER_LINE_BYTES {
        send_helper_response(
            &mut stream,
            &HelperResponse::Error {
                message: "Köprü isteği boyut sınırını aştı".to_string(),
            },
        );
        return;
    }

    let resp = match verify_helper_envelope(&line, expected_token) {
        Ok(HelperRequest::Ping) => HelperResponse::Pong {
            secure_desktop: is_secure_desktop_active(),
        },
        Ok(HelperRequest::YieldWsPort) => {
            yield_requested.store(true, Ordering::SeqCst);
            HelperResponse::Yielded
        }
        Ok(HelperRequest::CaptureSecure {
            left,
            top,
            width,
            height,
            max_width,
            quality,
        }) => {
            let desk = ThreadDesktopGuard::enter_input_desktop();
            if !desk.switched() && is_session_zero_isolated() {
                HelperResponse::Error {
                    message: "Session 0 izolasyonu — aktif masaüstü oturumuna erişilemedi"
                        .to_string(),
                }
            } else {
                let rect = crate::protocol::CaptureRect {
                    left,
                    top,
                    width,
                    height,
                };
                match capture_rect_jpeg_on_current_desktop(rect, max_width, quality) {
                    Ok((w, h, jpeg)) => {
                        use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
                        HelperResponse::Captured {
                            width: w,
                            height: h,
                            jpeg_b64: BASE64_STD.encode(&jpeg),
                        }
                    }
                    Err(message) => HelperResponse::Error { message },
                }
            }
        }
        Ok(HelperRequest::SendInputSecure {
            action,
            x,
            y,
            x2,
            y2,
            duration_ms,
            delta_y,
            text,
            rect_left,
            rect_top,
            rect_width,
            rect_height,
        }) => {
            let desk = ThreadDesktopGuard::enter_input_desktop();
            if !desk.switched() && is_session_zero_isolated() {
                HelperResponse::Error {
                    message: "Session 0 izolasyonu — aktif masaüstü oturumuna erişilemedi"
                        .to_string(),
                }
            } else {
                let target_rect = match (rect_left, rect_top, rect_width, rect_height) {
                    (Some(left), Some(top), Some(width), Some(height)) => {
                        Some(crate::protocol::CaptureRect {
                            left,
                            top,
                            width,
                            height,
                        })
                    }
                    _ => None,
                };
                let ev = RemoteInputEvent {
                    target: "pc".to_string(),
                    action,
                    x,
                    y,
                    x2,
                    y2,
                    duration_ms,
                    delta_y,
                    text,
                };
                dispatch_send_input_public(&ev, target_rect);
                HelperResponse::InputApplied
            }
        }
        Err(message) => HelperResponse::Error { message },
    };

    send_helper_response(&mut stream, &resp);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_service_status_safe_does_not_require_admin_and_returns_valid_state() {
        let st = query_service_status_safe();
        assert!(!st.badge_text().is_empty());
        assert!(matches!(
            st,
            ServiceInstallStatus::Running
                | ServiceInstallStatus::Stopped
                | ServiceInstallStatus::NotInstalled
        ));
    }

    #[test]
    fn helper_protocol_roundtrip_serializes_cleanly() {
        let req = HelperRequest::CaptureSecure {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            max_width: 1600,
            quality: 76,
        };
        let txt = serde_json::to_string(&req).unwrap();
        let parsed: HelperRequest = serde_json::from_str(&txt).unwrap();
        assert!(matches!(parsed, HelperRequest::CaptureSecure { width: 1920, .. }));
    }

    #[test]
    fn verify_helper_envelope_accepts_valid_and_rejects_invalid_or_raw_tokens() {
        let expected = generate_ipc_token();
        assert_eq!(expected.len(), 64);

        let valid_env = HelperEnvelope {
            token: expected.clone(),
            req: HelperRequest::Ping,
        };
        let valid_json = serde_json::to_string(&valid_env).unwrap();
        assert!(matches!(
            verify_helper_envelope(&valid_json, &expected),
            Ok(HelperRequest::Ping)
        ));

        // Flip one hex character -> must be rejected
        let mut bad_token = expected.clone().into_bytes();
        bad_token[0] = if bad_token[0] == b'a' { b'b' } else { b'a' };
        let bad_token = String::from_utf8(bad_token).unwrap();
        let bad_env = HelperEnvelope {
            token: bad_token,
            req: HelperRequest::Ping,
        };
        let bad_json = serde_json::to_string(&bad_env).unwrap();
        assert!(verify_helper_envelope(&bad_json, &expected).is_err());

        // Empty token -> must be rejected
        let empty_env = HelperEnvelope {
            token: String::new(),
            req: HelperRequest::YieldWsPort,
        };
        let empty_json = serde_json::to_string(&empty_env).unwrap();
        assert!(verify_helper_envelope(&empty_json, &expected).is_err());

        // Raw unauthenticated HelperRequest without HelperEnvelope -> must be rejected
        let raw_json = serde_json::to_string(&HelperRequest::Ping).unwrap();
        assert!(verify_helper_envelope(&raw_json, &expected).is_err());
    }
}
