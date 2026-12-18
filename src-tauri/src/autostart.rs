#[cfg(windows)]
mod imp {
    use windows::core::{PCWSTR, w};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE_NAME: PCWSTR = w!("FlowBar");

    pub fn is_enabled() -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let exists = RegQueryValueExW(hkey, VALUE_NAME, None, None, None, None).is_ok();
            let _ = RegCloseKey(hkey);
            exists
        }
    }

    pub fn set_enabled(enable: bool) -> Result<(), String> {
        unsafe {
            let mut hkey = HKEY::default();
            RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_WRITE, &mut hkey)
                .ok()
                .map_err(|e| format!("打开注册表失败: {e}"))?;

            let result = if enable {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("获取程序路径失败: {e}"))?;
                let cmd = format!("\"{}\" --minimized", exe.display());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * std::mem::size_of::<u16>(),
                );
                RegSetValueExW(hkey, VALUE_NAME, 0, REG_SZ, Some(bytes))
                    .ok()
                    .map_err(|e| format!("写入自启动项失败: {e}"))
            } else {
                // Ignore ERROR_FILE_NOT_FOUND when deleting
                let _ = RegDeleteValueW(hkey, VALUE_NAME);
                Ok(())
            };

            let _ = RegCloseKey(hkey);
            result
        }
    }

    pub fn sync_path_if_enabled() {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_READ, &mut hkey).is_err() {
                return;
            }
            let mut buf = [0u16; 1024];
            let mut byte_len = (buf.len() * std::mem::size_of::<u16>()) as u32;
            let ok = RegQueryValueExW(
                hkey,
                VALUE_NAME,
                None,
                None,
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut byte_len),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);

            if !ok {
                return;
            }
            let wchar_len = (byte_len as usize / 2).min(buf.len());
            let current_val = String::from_utf16_lossy(&buf[..wchar_len])
                .trim_end_matches('\0')
                .to_string();
            if let Ok(exe) = std::env::current_exe() {
                let expected = format!("\"{}\" --minimized", exe.display());
                if !current_val.eq_ignore_ascii_case(&expected) {
                    let _ = set_enabled(true);
                }
            }
        }
    }

    /// Returns true if Windows system taskbar uses light theme (`SystemUsesLightTheme == 1`).
    pub fn is_system_light_theme() -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let mut data: u32 = 0;
            let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
            let ok = RegQueryValueExW(
                hkey,
                w!("SystemUsesLightTheme"),
                None,
                None,
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut data_len),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            ok && data == 1
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_enable: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn sync_path_if_enabled() {}
    pub fn is_system_light_theme() -> bool {
        false
    }
}

pub use imp::{is_enabled, is_system_light_theme, set_enabled, sync_path_if_enabled};
