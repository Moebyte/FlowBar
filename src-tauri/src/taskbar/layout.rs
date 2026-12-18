#[cfg(windows)]
use crate::config::{TaskbarConfig, TaskbarMonitorMode};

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
    pub hidden_by_autohide: bool,
}

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampledTaskbarTheme {
    pub key_color: u32,
    pub is_light: bool,
}

/// Stabilizes widget width on an 8px grid with shrink hysteresis to prevent horizontal jitter.
pub fn stabilize_width(raw_w: i32, prev_w: Option<i32>, dpi: u32) -> i32 {
    let scale = (dpi.max(96) as f32) / 96.0;
    let step = (8.0 * scale).round().max(4.0) as i32;
    let snapped = ((raw_w + step - 1) / step) * step;
    if let Some(prev) = prev_w {
        if snapped <= prev && (prev - snapped) <= step * 2 {
            return prev;
        }
    }
    snapped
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

#[cfg(windows)]
pub fn find_secondary_trays() -> Vec<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW};

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<HWND>);
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf) as usize;
        if len > 0 {
            let cls = String::from_utf16_lossy(&buf[..len]);
            if cls == "Shell_SecondaryTrayWnd" {
                list.push(hwnd);
            }
        }
        BOOL(1)
    }

    let mut trays = Vec::new();
    unsafe {
        let ptr = &mut trays as *mut Vec<HWND> as isize;
        let _ = EnumWindows(Some(enum_proc), LPARAM(ptr));
    }
    trays
}

/// Returns target `(taskbar_hwnd, is_primary)` list according to `TaskbarMonitorMode`.
#[cfg(windows)]
pub fn find_target_taskbars(
    mode: TaskbarMonitorMode,
) -> Vec<(windows::Win32::Foundation::HWND, bool)> {
    let primary = find_shell_tray();
    let secondaries = match mode {
        TaskbarMonitorMode::Primary => Vec::new(),
        TaskbarMonitorMode::Secondary | TaskbarMonitorMode::All => find_secondary_trays(),
    };

    match mode {
        TaskbarMonitorMode::Primary => primary.into_iter().map(|h| (h, true)).collect(),
        TaskbarMonitorMode::Secondary => {
            if secondaries.is_empty() {
                primary.into_iter().map(|h| (h, true)).collect()
            } else {
                secondaries.into_iter().map(|h| (h, false)).collect()
            }
        }
        TaskbarMonitorMode::All => {
            let mut out = Vec::with_capacity(1 + secondaries.len());
            if let Some(p) = primary {
                out.push((p, true));
            }
            for s in secondaries {
                out.push((s, false));
            }
            out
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

#[cfg(windows)]
fn read_explorer_advanced_dword(name: windows::core::PCWSTR) -> Option<u32> {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    unsafe {
        let mut hkey = HKEY::default();
        let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut data: u32 = 0;
        let mut data_len = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            name,
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut data_len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok {
            Some(data)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn is_taskbar_autohide_enabled() -> bool {
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};

    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
        (state & (ABS_AUTOHIDE as usize)) != 0
    }
}

/// Samples multiple edge points on the taskbar and picks the median brightness pixel so
/// light/dark detection and fallback key color remain accurate even if one corner is occluded.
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
            if w > 12 && h > 8 {
                let hdc = GetDC(None);
                if !hdc.is_invalid() {
                    let pts = [
                        (rect.right - 2, rect.bottom - 2),
                        (rect.left + w / 4, rect.bottom - 2),
                        (rect.left + (w * 3) / 4, rect.bottom - 2),
                    ];
                    let mut samples: Vec<(u32, u32)> = Vec::with_capacity(3);
                    for (sx, sy) in pts {
                        let px = GetPixel(hdc, sx, sy).0;
                        if px != CLR_INVALID {
                            let r = px & 0xFF;
                            let g = (px >> 8) & 0xFF;
                            let b = (px >> 16) & 0xFF;
                            let luma = (299 * r + 587 * g + 114 * b) / 1000;
                            samples.push((luma, px));
                        }
                    }
                    let _ = ReleaseDC(None, hdc);

                    if !samples.is_empty() {
                        samples.sort_by_key(|&(luma, _)| luma);
                        let (luma, px) = samples[samples.len() / 2];
                        let r = px & 0xFF;
                        let g = (px >> 8) & 0xFF;
                        let b = (px >> 16) & 0xFF;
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
    is_primary: bool,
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

        // Detect retracted auto-hide taskbar
        let hidden_by_autohide = if is_taskbar_autohide_enabled() {
            match edge {
                TaskbarEdge::Bottom => tb_rect.top >= mon_rect.bottom - 6,
                TaskbarEdge::Top => tb_rect.bottom <= mon_rect.top + 6,
                TaskbarEdge::Left => tb_rect.right <= mon_rect.left + 6,
                TaskbarEdge::Right => tb_rect.left >= mon_rect.right - 6,
            }
        } else {
            false
        };

        let dpi = GetDpiForWindow(tb_hwnd);
        let dpi = if dpi == 0 { 96 } else { dpi };
        let scale = dpi as f32 / 96.0;

        let margin_x = (8.0 * scale).round() as i32;
        let pad_v = (4.0 * scale).round() as i32;
        let offset_x = (cfg.horizontal_offset as f32 * scale).round() as i32;
        let offset_y = (cfg.vertical_offset as f32 * scale).round() as i32;

        if is_vertical {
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
                hidden_by_autohide,
            });
        }

        // Horizontal taskbar (Windows 10 & Windows 11, primary or secondary)
        let height = (tb_h - pad_v * 2).max(20);
        let width = content_width.clamp((60.0 * scale) as i32, (tb_w / 2).max(120));

        let tray_left_rel = if is_primary {
            match FindWindowExW(tb_hwnd, None, w!("TrayNotifyWnd"), None) {
                Ok(tray_hwnd) if !tray_hwnd.0.is_null() => {
                    let mut tr = RECT::default();
                    if GetWindowRect(tray_hwnd, &mut tr).is_ok() {
                        (tr.left - tb_rect.left).clamp(width + margin_x, tb_w)
                    } else {
                        tb_w - (220.0 * scale) as i32
                    }
                }
                _ => tb_w - (220.0 * scale) as i32,
            }
        } else {
            // Secondary monitor taskbar usually only has the clock on the far right (Win11) or empty edge
            match FindWindowExW(tb_hwnd, None, w!("ClockButton"), None) {
                Ok(ch) if !ch.0.is_null() => {
                    let mut cr = RECT::default();
                    if GetWindowRect(ch, &mut cr).is_ok() && cr.left > tb_rect.left {
                        (cr.left - tb_rect.left).clamp(width + margin_x, tb_w)
                    } else {
                        tb_w - (96.0 * scale) as i32
                    }
                }
                _ => tb_w - (96.0 * scale) as i32,
            }
        };

        // Smart boundary avoidance for Windows 11 centered taskbar & Widgets button
        let win11_centered = cfg.smart_avoid
            && read_explorer_advanced_dword(w!("TaskbarAl")).unwrap_or(1) == 1;
        let win11_widgets = cfg.smart_avoid
            && is_primary
            && read_explorer_advanced_dword(w!("TaskbarDa")).unwrap_or(0) != 0;

        let start_right_rel = if !cfg.align_right {
            if win11_centered && win11_widgets {
                // Leave room for Windows 11 left-side Widgets/Weather button
                (164.0 * scale).round() as i32
            } else {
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
            }
        } else {
            margin_x
        };

        let mut raw_x = if cfg.align_right {
            tray_left_rel - width - margin_x + offset_x
        } else {
            start_right_rel + offset_x
        };

        // On Win10/11 classic ReBar taskbars when right-aligned and smart_avoid is on, avoid overlapping ReBar right edge if room exists
        if cfg.smart_avoid && cfg.align_right && is_primary && offset_x == 0 && !win11_centered {
            if let Ok(rebar) = FindWindowExW(tb_hwnd, None, w!("ReBarWindow32"), None) {
                if !rebar.0.is_null() {
                    let mut rr = RECT::default();
                    if GetWindowRect(rebar, &mut rr).is_ok() {
                        let rebar_right = rr.right - tb_rect.left;
                        if rebar_right > 0 && rebar_right + width + margin_x <= tray_left_rel {
                            raw_x = raw_x.max(rebar_right + margin_x);
                        }
                    }
                }
            }
        }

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
            hidden_by_autohide,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stabilize_width_hysteresis() {
        let w1 = stabilize_width(153, None, 96);
        assert_eq!(w1, 160);
        // Small shrink stays locked to prevent horizontal jitter
        assert_eq!(stabilize_width(146, Some(w1), 96), 160);
        // Large shrink unlocks and contracts cleanly
        assert_eq!(stabilize_width(120, Some(w1), 96), 120);
        // Expansion happens immediately
        assert_eq!(stabilize_width(165, Some(w1), 96), 168);
    }
}
