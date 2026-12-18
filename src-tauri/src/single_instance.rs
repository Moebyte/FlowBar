#[cfg(windows)]
mod imp {
    use windows::core::w;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, LPARAM, WPARAM,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, PostMessageW, RegisterWindowMessageW,
    };

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }

    pub fn show_dashboard_message_id() -> u32 {
        unsafe { RegisterWindowMessageW(w!("FlowBar_ShowDashboard_Msg")) }
    }

    /// Attempts to acquire the per-user single-instance mutex.
    /// Returns `Some(guard)` if this is the primary instance, or `None` if another instance is
    /// already running (after signaling the running daemon to open/focus its dashboard).
    pub fn acquire_or_signal_existing() -> Option<SingleInstanceGuard> {
        unsafe {
            let handle = CreateMutexW(None, false, w!("Local\\FlowBar_SingleInstance_v1")).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let msg = show_dashboard_message_id();
                if msg != 0 {
                    // Taskbar widget is parented under Shell_TrayWnd, so look it up explicitly
                    // (HWND_BROADCAST only reaches top-level windows).
                    let target = FindWindowW(w!("Shell_TrayWnd"), None)
                        .ok()
                        .and_then(|tb| {
                            FindWindowExW(tb, None, w!("FlowBarTaskbarWidgetClass"), None).ok()
                        })
                        .filter(|h| !h.0.is_null())
                        .or_else(|| {
                            FindWindowW(w!("FlowBarTaskbarWidgetClass"), None)
                                .ok()
                                .filter(|h| !h.0.is_null())
                        });
                    if let Some(hwnd) = target {
                        let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
                    }
                }
                let _ = CloseHandle(handle);
                return None;
            }
            Some(SingleInstanceGuard { handle })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct SingleInstanceGuard;
    pub fn show_dashboard_message_id() -> u32 {
        0
    }
    pub fn acquire_or_signal_existing() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
}

pub use imp::{acquire_or_signal_existing, show_dashboard_message_id};
