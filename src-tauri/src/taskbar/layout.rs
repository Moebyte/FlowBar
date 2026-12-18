#[cfg(windows)]
use crate::config::TaskbarConfig;

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarEdge {
    Bottom,
    Top,
    Left,
    Right,
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarPlacement {
    pub parent: isize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub edge: TaskbarEdge,
    pub screen_x: i32,
    pub screen_y: i32,
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampledTaskbarTheme {
    pub key_color: u32,
    pub is_light: bool,
}

#[cfg(windows)]
pub fn find_shell_tray() -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    unsafe {
        let hwnd = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        if hwnd.0.is_null() {
            None
        } else {
            Some(hwnd)
        }
    }
}

/// Detects whether a fullscreen game, video, or presentation app is currently active.
#[cfg(windows)]
pub fn is_fullscreen_app_active() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    unsafe {
        match SHQueryUserNotificationState() {
            Ok(state) => {
                state == QUNS_BUSY
                    || state == QUNS_RUNNING_D3D_FULL_SCREEN
                    || state == QUNS_PRESENTATION_MODE
            }
            Err(_) => false,
        }
    }
}

#[cfg(not(windows))]
pub fn is_fullscreen_app_active() -> bool {
    false
}

/// Samples the real taskbar surface color at an unobscured edge pixel so antialiased text
/// blends cleanly on Windows 10/11 light, dark, and custom accent-colored taskbars.
#[cfg(windows)]
pub fn sample_taskbar_theme(
    tb_hwnd: windows::Win32::Foundation::HWND,
    fallback_light: bool,
) -> SampledTaskbarTheme {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    const CLR_INVALID: u32 = 0xFFFF_FFFF;

    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(tb_hwnd, &mut rect).is_ok() {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 8 && h > 8 {
                let hdc = GetDC(None);
                if !hdc.is_invalid() {
                    let px = GetPixel(hdc, rect.right - 2, rect.bottom - 2).0;
                    let _ = ReleaseDC(None, hdc);
                    if px != CLR_INVALID {
                        let r = px & 0xFF;
                        let g = (px >> 8) & 0xFF;
                        let b = (px >> 16) & 0xFF;
                        let luma = (299 * r + 587 * g + 114 * b) / 1000;
                        let is_light = luma >= 145;
                        let is_pure_black = r == 0 && g == 0 && b == 0;
                        let is_pure_white = r == 255 && g == 255 && b == 255;
                        let (sr, sg, sb) = if is_pure_black {
                            (1, 1, 1)
                        } else if is_pure_white {
                            (254, 254, 254)
                        } else {
                            (r, g, b)
                        };
                        return SampledTaskbarTheme {
                            key_color: sr | (sg << 8) | (sb << 16),
                            is_light,
                        };
                    }
                }
            }
        }
    }

    SampledTaskbarTheme {
        key_color: if fallback_light { 0x00EAEAEA } else { 0x00211F1D },
        is_light: fallback_light,
    }
}

#[cfg(windows)]
pub fn compute_placement(
    tb_hwnd: windows::Win32::Foundation::HWND,
    content_width: i32,
    cfg: &TaskbarConfig,
) -> Option<TaskbarPlacement> {
    use windows::core::w;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect};

    unsafe {
        let mut tb_rect = RECT::default();
        GetWindowRect(tb_hwnd, &mut tb_rect).ok()?;
        let tb_w = (tb_rect.right - tb_rect.left).max(40);
        let tb_h = (tb_rect.bottom - tb_rect.top).max(24);

        // Determine taskbar edge (handles Windows 10 top/bottom/left/right and Windows 11 bottom)
        let mut mon_rect = RECT {
            left: 0,
            top: 0,
            right: tb_w,
            bottom: tb_h,
        };
        let hmon = MonitorFromWindow(tb_hwnd, MONITOR_DEFAULTTOPRIMARY);
        if !hmon.is_invalid() {
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                mon_rect = mi.rcMonitor;
            }
        }

        let is_vertical = tb_h > tb_w;
        let edge = if is_vertical {
            if (tb_rect.left - mon_rect.left).abs() <= (mon_rect.right - tb_rect.right).abs() {
                TaskbarEdge::Left
            } else {
                TaskbarEdge::Right
            }
        } else if (tb_rect.top - mon_rect.top).abs() < (mon_rect.bottom - tb_rect.bottom).abs() {
            TaskbarEdge::Top
        } else {
            TaskbarEdge::Bottom
        };

        let dpi = GetDpiForWindow(tb_hwnd);
        let dpi = if dpi == 0 { 96 } else { dpi };
        let scale = dpi as f32 / 96.0;

        let margin_x = (8.0 * scale).round() as i32;
        let pad_v = (4.0 * scale).round() as i32;
        let offset_x = (cfg.horizontal_offset as f32 * scale).round() as i32;
        let offset_y = (cfg.vertical_offset as f32 * scale).round() as i32;

        if is_vertical {
            // Windows 10 vertical taskbar (left or right screen edge)
            let width = (tb_w - (4.0 * scale).round() as i32).max(48);
            let height = (40.0 * scale).round() as i32;
            let tray_top_rel = match FindWindowExW(tb_hwnd, None, w!("TrayNotifyWnd"), None) {
                Ok(tray_hwnd) if !tray_hwnd.0.is_null() => {
                    let mut tr = RECT::default();
                    if GetWindowRect(tray_hwnd, &mut tr).is_ok() {
                        (tr.top - tb_rect.top).clamp(height + pad_v, tb_h)
                    } else {
                        tb_h - (160.0 * scale) as i32
                    }
                }
                _ => tb_h - (160.0 * scale) as i32,
            };
            let x = ((tb_w - width) / 2 + offset_x).clamp(0, (tb_w - width).max(0));
            let y = (tray_top_rel - height - pad_v + offset_y).clamp(0, (tb_h - height).max(0));
            return Some(TaskbarPlacement {
                parent: tb_hwnd.0 as isize,
                x,
                y,
                width,
                height,
                dpi,
                edge,
                screen_x: tb_rect.left + x,
                screen_y: tb_rect.top + y,
            });
        }

        // Horizontal taskbar (Windows 10 & Windows 11)
        let height = (tb_h - pad_v * 2).max(20);
        let width = content_width.clamp((60.0 * scale) as i32, (tb_w / 2).max(120));

        let tray_left_rel = match FindWindowExW(tb_hwnd, None, w!("TrayNotifyWnd"), None) {
            Ok(tray_hwnd) if !tray_hwnd.0.is_null() => {
                let mut tr = RECT::default();
                if GetWindowRect(tray_hwnd, &mut tr).is_ok() {
                    (tr.left - tb_rect.left).clamp(width + margin_x, tb_w)
                } else {
                    tb_w - (220.0 * scale) as i32
                }
            }
            _ => tb_w - (220.0 * scale) as i32,
        };

        // On Win10 left-aligned dock, stay to the right of the Start button if present
        let start_right_rel = if !cfg.align_right {
            match FindWindowExW(tb_hwnd, None, w!("Start"), None) {
                Ok(sh) if !sh.0.is_null() => {
                    let mut sr = RECT::default();
                    if GetWindowRect(sh, &mut sr).is_ok() && sr.right > tb_rect.left {
                        (sr.right - tb_rect.left + margin_x).clamp(margin_x, tb_w / 3)
                    } else {
                        margin_x
                    }
                }
                _ => margin_x,
            }
        } else {
            margin_x
        };

        let raw_x = if cfg.align_right {
            tray_left_rel - width - margin_x + offset_x
        } else {
            start_right_rel + offset_x
        };

        let x = raw_x.clamp(0, (tb_w - width).max(0));
        let y = ((tb_h - height) / 2 + offset_y).clamp(0, (tb_h - height).max(0));

        Some(TaskbarPlacement {
            parent: tb_hwnd.0 as isize,
            x,
            y,
            width,
            height,
            dpi,
            edge,
            screen_x: tb_rect.left + x,
            screen_y: tb_rect.top + y,
        })
    }
}
