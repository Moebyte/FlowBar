//! Pure Win32 system tray icon & context menu (zero Tauri/WebView2 overhead in daemon mode).

#[cfg(windows)]
pub mod win_tray {
    use crate::config::AppConfig;
    use crate::monitor::network::NetworkAdapterInfo;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
        GetCursorPos, PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON, LR_DEFAULTCOLOR,
        MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
    };

    pub const WM_TRAY_CALLBACK: u32 = WM_APP + 10;
    const TRAY_UID: u32 = 0x464C_4F57;

    pub const CMD_OPEN_DASHBOARD: u32 = 1001;
    pub const CMD_TOGGLE_TASKBAR: u32 = 1002;
    pub const CMD_TOGGLE_AUTOSTART: u32 = 1003;
    pub const CMD_QUIT: u32 = 1004;
    pub const CMD_CHECK_UPDATE: u32 = 1005;
    pub const CMD_OPEN_ABOUT: u32 = 1006;
    pub const CMD_NIC_AUTO: u32 = 2000;
    pub const CMD_NIC_BASE: u32 = 2001;

    pub struct NativeTray {
        hwnd: HWND,
        hicon: HICON,
        added: bool,
    }

    impl NativeTray {
        pub fn new(hwnd: HWND) -> Self {
            let hicon = create_png_icon(include_bytes!("../icons/32x32.png"));
            let mut tray = Self {
                hwnd,
                hicon,
                added: false,
            };
            tray.add();
            tray
        }

        pub fn add(&mut self) {
            unsafe {
                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: TRAY_UID,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    uCallbackMessage: WM_TRAY_CALLBACK,
                    hIcon: self.hicon,
                    ..Default::default()
                };
                let tip = "FlowBar - 系统与网络监控";
                for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                    nid.szTip[i] = ch;
                }
                self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            }
        }

        pub fn re_add(&mut self) {
            self.add();
        }

        pub fn remove(&mut self) {
            if self.added {
                unsafe {
                    let nid = NOTIFYICONDATAW {
                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                        hWnd: self.hwnd,
                        uID: TRAY_UID,
                        ..Default::default()
                    };
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                }
                self.added = false;
            }
        }

        /// Displays the Win32 popup context menu at the cursor and returns the chosen command ID.
        pub fn show_context_menu(
            &self,
            cfg: &AppConfig,
            adapters: &[NetworkAdapterInfo],
        ) -> Option<u32> {
            let zh = cfg.general.language.is_chinese();
            unsafe {
                let hmenu = CreatePopupMenu().ok()?;
                let nic_menu = CreatePopupMenu().ok()?;

                let auto_flag = if cfg.general.selected_interface.is_none() {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING | MF_UNCHECKED
                };
                append_str(
                    nic_menu,
                    auto_flag,
                    CMD_NIC_AUTO as usize,
                    if zh { "自动 (活跃物理网卡)" } else { "Auto (Active Physical NICs)" },
                );

                if !adapters.is_empty() {
                    let _ = AppendMenuW(nic_menu, MF_SEPARATOR, 0, PCWSTR::null());
                    for (idx, a) in adapters.iter().take(24).enumerate() {
                        let checked = cfg.general.selected_interface.as_deref() == Some(a.id.as_str());
                        let flag = if checked {
                            MF_STRING | MF_CHECKED
                        } else {
                            MF_STRING | MF_UNCHECKED
                        };
                        let type_tag = if a.is_physical {
                            ""
                        } else if zh {
                            " (虚拟)"
                        } else {
                            " (Virtual)"
                        };
                        let up_tag = if a.is_up {
                            ""
                        } else if zh {
                            " [离线]"
                        } else {
                            " [Offline]"
                        };
                        let label = format!("{}{}{}", a.name, type_tag, up_tag);
                        append_str(nic_menu, flag, (CMD_NIC_BASE as usize) + idx, &label);
                    }
                }

                append_str(
                    hmenu,
                    MF_STRING,
                    CMD_OPEN_DASHBOARD as usize,
                    if zh { "打开控制面板" } else { "Open Dashboard" },
                );
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());

                let tb_flag = if cfg.taskbar.enabled {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING | MF_UNCHECKED
                };
                append_str(
                    hmenu,
                    tb_flag,
                    CMD_TOGGLE_TASKBAR as usize,
                    if zh { "显示任务栏监控" } else { "Show Taskbar Widget" },
                );

                let nic_title = to_wide(if zh { "选择监控网卡" } else { "Select Network Adapter" });
                let _ = AppendMenuW(
                    hmenu,
                    MF_POPUP,
                    nic_menu.0 as usize,
                    PCWSTR(nic_title.as_ptr()),
                );

                let auto_start_flag = if cfg.general.auto_start {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING | MF_UNCHECKED
                };
                append_str(
                    hmenu,
                    auto_start_flag,
                    CMD_TOGGLE_AUTOSTART as usize,
                    if zh { "开机自启动" } else { "Launch at Startup" },
                );
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                append_str(
                    hmenu,
                    MF_STRING,
                    CMD_CHECK_UPDATE as usize,
                    if zh { "检查更新" } else { "Check for Updates" },
                );
                append_str(
                    hmenu,
                    MF_STRING,
                    CMD_OPEN_ABOUT as usize,
                    if zh { "关于 FlowBar" } else { "About FlowBar" },
                );
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                append_str(
                    hmenu,
                    MF_STRING,
                    CMD_QUIT as usize,
                    if zh { "退出 FlowBar" } else { "Quit FlowBar" },
                );

                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = SetForegroundWindow(self.hwnd);

                let cmd = TrackPopupMenuEx(
                    hmenu,
                    (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                    pt.x,
                    pt.y,
                    self.hwnd,
                    None,
                );
                let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));

                let _ = DestroyMenu(hmenu);
                if cmd.0 > 0 {
                    Some(cmd.0 as u32)
                } else {
                    None
                }
            }
        }
    }

    impl Drop for NativeTray {
        fn drop(&mut self) {
            self.remove();
            if !self.hicon.is_invalid() {
                unsafe {
                    let _ = DestroyIcon(self.hicon);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn append_str(
        menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
        flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
        id: usize,
        text: &str,
    ) {
        let wide = to_wide(text);
        let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
    }

    fn create_png_icon(png_bytes: &[u8]) -> HICON {
        unsafe {
            CreateIconFromResourceEx(png_bytes, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR)
                .unwrap_or_default()
        }
    }
}
