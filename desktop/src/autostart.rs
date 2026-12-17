use std::path::Path;

pub const RUN_VALUE_NAME: &str = "Senkron";

pub fn format_run_command(exe_path: &Path) -> String {
    format!("\"{}\" --minimized", exe_path.display())
}

pub fn is_windows_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        win_reg::is_enabled_impl()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_windows_autostart_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_reg::set_enabled_impl(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("Windows otomatik başlatma yalnızca Windows üzerinde desteklenir".to_string())
    }
}

#[cfg(windows)]
mod win_reg {
    use super::*;
    use std::ffi::c_void;

    type Hkey = *mut c_void;

    const HKEY_CURRENT_USER: Hkey = std::ptr::without_provenance_mut(0x8000_0001);
    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hKey: Hkey,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut Hkey,
        ) -> i32;
        fn RegQueryValueExW(
            hKey: Hkey,
            lpValueName: *const u16,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hKey: Hkey,
            lpValueName: *const u16,
            Reserved: u32,
            dwType: u32,
            lpData: *const u8,
            cbData: u32,
        ) -> i32;
        fn RegDeleteValueW(hKey: Hkey, lpValueName: *const u16) -> i32;
        fn RegCloseKey(hKey: Hkey) -> i32;
    }

    fn encode_wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct RegKeyGuard(Hkey);
    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
    }

    pub fn is_enabled_impl() -> bool {
        let subkey = encode_wide(RUN_SUBKEY);
        let value_name = encode_wide(RUN_VALUE_NAME);
        let mut hkey: Hkey = std::ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            ) != ERROR_SUCCESS
            {
                return false;
            }
            let _guard = RegKeyGuard(hkey);
            let mut value_type = 0u32;
            let mut data_len = 0u32;
            let rc = RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null_mut(),
                &mut value_type,
                std::ptr::null_mut(),
                &mut data_len,
            );
            rc == ERROR_SUCCESS && value_type == REG_SZ && data_len >= 4
        }
    }

    pub fn set_enabled_impl(enabled: bool) -> Result<(), String> {
        let subkey = encode_wide(RUN_SUBKEY);
        let value_name = encode_wide(RUN_VALUE_NAME);
        let mut hkey: Hkey = std::ptr::null_mut();
        unsafe {
            let open_rc = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if open_rc != ERROR_SUCCESS {
                return Err(format!("Başlangıç kayıt defteri açılamadı (kod {open_rc})"));
            }
            let _guard = RegKeyGuard(hkey);

            if enabled {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("Uygulama yolu okunamadı: {e}"))?;
                let cmd = format_run_command(&exe);
                let wide = encode_wide(&cmd);
                let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
                let rc = RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                );
                if rc != ERROR_SUCCESS {
                    return Err(format!("Otomatik başlatma kaydedilemedi (kod {rc})"));
                }
            } else {
                let rc = RegDeleteValueW(hkey, value_name.as_ptr());
                if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
                    return Err(format!("Otomatik başlatma kaldırılamadı (kod {rc})"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn format_run_command_quotes_exe_path_and_adds_minimized_flag() {
        let cmd = format_run_command(&PathBuf::from(r"C:\Program Files\Senkron\senkron-desktop.exe"));
        assert_eq!(
            cmd,
            r#""C:\Program Files\Senkron\senkron-desktop.exe" --minimized"#
        );
    }
}
