//! Lightweight native Win32 hover tooltip card (zero WebView2 / zero extra RAM).

#[cfg(windows)]
pub mod imp {
    use super::super::layout::{SampledTaskbarTheme, TaskbarEdge, TaskbarPlacement};
    use crate::config::AppConfig;
    use crate::monitor::{format_speed, SystemMetrics};
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect, GetMonitorInfoW,
        GetTextExtentPoint32W, InvalidateRect, MonitorFromPoint, Rectangle, SelectObject,
        SetBkMode, SetTextColor, TextOutW, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        DEFAULT_QUALITY, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HFONT, MONITORINFO,
        MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
        RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_DROPSHADOW, CS_HREDRAW,
        CS_VREDRAW, GWLP_USERDATA, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
        WM_ERASEBKGND, WM_PAINT, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP,
    };

    struct TooltipRenderData {
        metrics: SystemMetrics,
        config: AppConfig,
        dpi: u32,
        light_theme: bool,
    }

    pub struct NativeTooltip {
        hwnd: HWND,
        visible: bool,
        data_ptr: *mut TooltipRenderData,
    }

    impl NativeTooltip {
        pub fn new() -> Option<Self> {
            unsafe {
                let hinstance = GetModuleHandleW(None).ok()?;
                let class_name = w!("FlowBarTooltipClass");
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                    lpfnWndProc: Some(tooltip_wnd_proc),
                    hInstance: hinstance.into(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                let _ = RegisterClassExW(&wc);

                let hwnd = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    class_name,
                    w!("FlowBarTooltip"),
                    WS_POPUP,
                    0,
                    0,
                    240,
                    160,
                    None,
                    None,
                    hinstance,
                    None,
                )
                .ok()?;

                // Apply native Windows 11 rounded corners (gracefully ignored on Windows 10)
                let pref = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref as *const _ as *const _,
                    std::mem::size_of_val(&pref) as u32,
                );

                let data = Box::new(TooltipRenderData {
                    metrics: SystemMetrics::default(),
                    config: AppConfig::default(),
                    dpi: 96,
                    light_theme: false,
                });
                let data_ptr = Box::into_raw(data);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, data_ptr as isize);

                Some(Self {
                    hwnd,
                    visible: false,
                    data_ptr,
                })
            }
        }

        pub fn is_visible(&self) -> bool {
            self.visible
        }

        pub fn show_near(
            &mut self,
            placement: TaskbarPlacement,
            metrics: &SystemMetrics,
            config: &AppConfig,
            theme: SampledTaskbarTheme,
        ) {
            unsafe {
                if !self.data_ptr.is_null() {
                    let d = &mut *self.data_ptr;
                    d.metrics = metrics.clone();
                    d.config = config.clone();
                    d.dpi = placement.dpi;
                    d.light_theme = theme.is_light;
                }

                let scale = placement.dpi as f32 / 96.0;
                let rows = build_rows(metrics, config);
                let tip_w = (264.0 * scale).round() as i32;
                let header_h = (32.0 * scale).round() as i32;
                let row_h = (20.0 * scale).round() as i32;
                let pad_v = (12.0 * scale).round() as i32;
                let tip_h = header_h + (rows.len() as i32) * row_h + pad_v;
                let gap = (8.0 * scale).round() as i32;

                // Anchor inside the same monitor work area
                let anchor_pt = windows::Win32::Foundation::POINT {
                    x: placement.screen_x + placement.width / 2,
                    y: placement.screen_y + placement.height / 2,
                };
                let hmon = MonitorFromPoint(anchor_pt, MONITOR_DEFAULTTONEAREST);
                let mut mon_rc = RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                };
                if !hmon.is_invalid() {
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                        mon_rc = mi.rcMonitor;
                    }
                }

                let (raw_x, raw_y) = match placement.edge {
                    TaskbarEdge::Bottom => (
                        placement.screen_x + (placement.width - tip_w) / 2,
                        placement.screen_y - tip_h - gap,
                    ),
                    TaskbarEdge::Top => (
                        placement.screen_x + (placement.width - tip_w) / 2,
                        placement.screen_y + placement.height + gap,
                    ),
                    TaskbarEdge::Left => (
                        placement.screen_x + placement.width + gap,
                        placement.screen_y + (placement.height - tip_h) / 2,
                    ),
                    TaskbarEdge::Right => (
                        placement.screen_x - tip_w - gap,
                        placement.screen_y + (placement.height - tip_h) / 2,
                    ),
                };

                let edge_pad = (6.0 * scale).round() as i32;
                let x = raw_x.clamp(mon_rc.left + edge_pad, (mon_rc.right - tip_w - edge_pad).max(mon_rc.left));
                let y = raw_y.clamp(mon_rc.top + edge_pad, (mon_rc.bottom - tip_h - edge_pad).max(mon_rc.top));

                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    tip_w,
                    tip_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.visible = true;
                let _ = InvalidateRect(self.hwnd, None, false);
            }
        }

        pub fn refresh(&mut self, metrics: &SystemMetrics, config: &AppConfig, theme: SampledTaskbarTheme) {
            if !self.visible {
                return;
            }
            unsafe {
                if !self.data_ptr.is_null() {
                    let d = &mut *self.data_ptr;
                    d.metrics = metrics.clone();
                    d.config = config.clone();
                    d.light_theme = theme.is_light;
                }
                let _ = InvalidateRect(self.hwnd, None, false);
            }
        }

        pub fn hide(&mut self) {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
        }
    }

    impl Drop for NativeTooltip {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
                if !self.data_ptr.is_null() {
                    drop(Box::from_raw(self.data_ptr));
                    self.data_ptr = std::ptr::null_mut();
                }
            }
        }
    }

    struct TipRow {
        label: String,
        value: String,
        accent: Option<COLORREF>,
    }

    fn format_bytes_short(bytes: u64) -> String {
        let b = bytes as f64;
        if b < 1024.0 {
            format!("{bytes} B")
        } else if b < 1024.0 * 1024.0 {
            format!("{:.1} KB", b / 1024.0)
        } else if b < 1024.0 * 1024.0 * 1024.0 {
            format!("{:.2} MB", b / (1024.0 * 1024.0))
        } else {
            format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
        }
    }

    fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    fn build_rows(m: &SystemMetrics, cfg: &AppConfig) -> Vec<TipRow> {
        let zh = cfg.general.language.is_chinese();
        let unit = cfg.general.speed_unit;
        let mut rows = Vec::with_capacity(8);

        rows.push(TipRow {
            label: if zh { "实时上传 / 下载" } else { "Up / Down" }.to_string(),
            value: format!(
                "{} / {}",
                format_speed(m.upload_bps, unit).trim(),
                format_speed(m.download_bps, unit).trim()
            ),
            accent: None,
        });

        rows.push(TipRow {
            label: if zh { "今日累计流量" } else { "Today Traffic" }.to_string(),
            value: format!(
                "↑{}  ↓{}",
                format_bytes_short(m.today_upload_bytes),
                format_bytes_short(m.today_download_bytes)
            ),
            accent: None,
        });

        let cpu_val = match m.cpu_temp_c {
            Some(t) => format!("{:.1}%  ({:.0}°C)", m.cpu_percent, t),
            None => format!("{:.1}%", m.cpu_percent),
        };
        let cpu_hot = cfg.taskbar.enable_alerts
            && (m.cpu_percent >= cfg.taskbar.alert_cpu_percent as f32
                || m.cpu_temp_c
                    .map(|t| t >= cfg.taskbar.alert_temp_c as f32)
                    .unwrap_or(false));
        rows.push(TipRow {
            label: if zh { "处理器 (CPU)" } else { "CPU" }.to_string(),
            value: cpu_val,
            accent: if cpu_hot { Some(rgb(220, 38, 38)) } else { None },
        });

        let used_gb = m.mem_used_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        let total_gb = m.mem_total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        let mem_hot =
            cfg.taskbar.enable_alerts && m.mem_percent >= cfg.taskbar.alert_mem_percent as f32;
        rows.push(TipRow {
            label: if zh { "物理内存 (RAM)" } else { "Memory" }.to_string(),
            value: format!("{:.1}%  ({:.1}/{:.1} GB)", m.mem_percent, used_gb, total_gb),
            accent: if mem_hot { Some(rgb(220, 38, 38)) } else { None },
        });

        if m.gpu_percent.is_some() || m.gpu_temp_c.is_some() {
            let mut parts = Vec::new();
            if let Some(p) = m.gpu_percent {
                parts.push(format!("{:.0}%", p));
            }
            if let Some(t) = m.gpu_temp_c {
                parts.push(format!("{:.0}°C", t));
            }
            if let (Some(u), Some(tot)) = (m.gpu_mem_used_mb, m.gpu_mem_total_mb) {
                parts.push(format!("{:.1}/{:.1}G", u as f64 / 1024.0, tot as f64 / 1024.0));
            }
            let gpu_hot = cfg.taskbar.enable_alerts
                && m.gpu_temp_c
                    .map(|t| t >= cfg.taskbar.alert_temp_c as f32)
                    .unwrap_or(false);
            rows.push(TipRow {
                label: if zh { "显卡 (GPU)" } else { "GPU" }.to_string(),
                value: parts.join(" · "),
                accent: if gpu_hot { Some(rgb(220, 38, 38)) } else { None },
            });
        }

        if cfg.taskbar.show_disk || m.disk_read_bps > 0.0 || m.disk_write_bps > 0.0 {
            rows.push(TipRow {
                label: if zh { "磁盘 读 / 写" } else { "Disk R / W" }.to_string(),
                value: format!(
                    "{} / {}",
                    format_speed(m.disk_read_bps, crate::config::SpeedUnit::BytesPerSec).trim(),
                    format_speed(m.disk_write_bps, crate::config::SpeedUnit::BytesPerSec).trim()
                ),
                accent: None,
            });
        }

        if let Some(pct) = m.battery_percent {
            let charging = m.battery_charging.unwrap_or(false);
            let status_txt = if zh {
                if charging {
                    if pct >= 100 { "已充满" } else { "充电中" }
                } else {
                    "使用电池"
                }
            } else if charging {
                if pct >= 100 { "Full" } else { "Charging" }
            } else {
                "Battery"
            };
            let low_bat = !charging && pct <= 15;
            rows.push(TipRow {
                label: if zh { "电池 (Battery)" } else { "Battery" }.to_string(),
                value: format!("{pct}% · {status_txt}"),
                accent: if low_bat { Some(rgb(220, 38, 38)) } else { None },
            });
        }

        rows
    }

    unsafe fn make_font(face: &str, pt: i32, weight: i32, dpi: u32) -> HFONT {
        let h = -((pt as f32 * dpi as f32) / 72.0).round() as i32;
        let mut buf = [0u16; 32];
        for (i, ch) in face.encode_utf16().take(31).enumerate() {
            buf[i] = ch;
        }
        CreateFontW(
            h,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            DEFAULT_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            windows::core::PCWSTR(buf.as_ptr()),
        )
    }

    unsafe fn text_width(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str) -> i32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = windows::Win32::Foundation::SIZE::default();
        if !wide.is_empty() {
            let _ = GetTextExtentPoint32W(hdc, &wide, &mut sz);
        }
        sz.cx
    }

    unsafe extern "system" fn tooltip_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TooltipRenderData;
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !hdc.is_invalid() && !ptr.is_null() {
                    let data = &*ptr;
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let w = (rc.right - rc.left).max(1);
                    let h = (rc.bottom - rc.top).max(1);
                    let scale = data.dpi as f32 / 96.0;

                    let mem_dc = CreateCompatibleDC(hdc);
                    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
                    let old_bmp = SelectObject(mem_dc, mem_bmp);

                    let (bg, border, title_col, lbl_col, val_col, accent_col) = if data.light_theme {
                        (
                            rgb(255, 255, 255),
                            rgb(214, 224, 236),
                            rgb(23, 43, 77),
                            rgb(100, 116, 139),
                            rgb(15, 23, 42),
                            rgb(37, 99, 235),
                        )
                    } else {
                        (
                            rgb(24, 30, 42),
                            rgb(51, 65, 85),
                            rgb(241, 245, 249),
                            rgb(148, 163, 184),
                            rgb(248, 250, 252),
                            rgb(59, 130, 246),
                        )
                    };

                    // Background + crisp 1px border
                    let bg_brush = CreateSolidBrush(bg);
                    let border_pen = CreatePen(PS_SOLID, 1, border);
                    let old_brush = SelectObject(mem_dc, bg_brush);
                    let old_pen = SelectObject(mem_dc, border_pen);
                    let _ = Rectangle(mem_dc, 0, 0, w, h);
                    SelectObject(mem_dc, old_pen);
                    SelectObject(mem_dc, old_brush);
                    let _ = DeleteObject(border_pen);
                    let _ = DeleteObject(bg_brush);

                    // Top brand accent strip (Moebyte royal blue)
                    let bar_h = (3.0 * scale).round().max(2.0) as i32;
                    let accent_rc = RECT {
                        left: 1,
                        top: 1,
                        right: w - 1,
                        bottom: 1 + bar_h,
                    };
                    let accent_brush = CreateSolidBrush(accent_col);
                    let _ = FillRect(mem_dc, &accent_rc, accent_brush);
                    let _ = DeleteObject(accent_brush);

                    let _ = SetBkMode(mem_dc, TRANSPARENT);
                    let face = if data.config.general.language.is_chinese() {
                        "Microsoft YaHei"
                    } else {
                        "Segoe UI"
                    };

                    let f_title = make_font(face, 9, FW_BOLD.0 as i32, data.dpi);
                    let f_label = make_font(face, 8, FW_NORMAL.0 as i32, data.dpi);
                    let f_val = make_font(face, 8, FW_SEMIBOLD.0 as i32, data.dpi);

                    let pad_x = (12.0 * scale).round() as i32;
                    let header_y = (9.0 * scale).round() as i32;
                    let old_font = SelectObject(mem_dc, f_title);
                    let _ = SetTextColor(mem_dc, title_col);

                    let adapter_short: String =
                        data.metrics.active_adapter_name.chars().take(20).collect();
                    let header = format!("FlowBar · {adapter_short}");
                    let header_w: Vec<u16> = header.encode_utf16().collect();
                    let _ = TextOutW(mem_dc, pad_x, header_y, &header_w);

                    // Subtle divider below header
                    let div_y = (28.0 * scale).round() as i32;
                    let div_rc = RECT {
                        left: pad_x,
                        top: div_y,
                        right: w - pad_x,
                        bottom: div_y + 1,
                    };
                    let div_brush = CreateSolidBrush(border);
                    let _ = FillRect(mem_dc, &div_rc, div_brush);
                    let _ = DeleteObject(div_brush);

                    let rows = build_rows(&data.metrics, &data.config);
                    let row_h = (20.0 * scale).round() as i32;
                    let mut y = div_y + (6.0 * scale).round() as i32;

                    for row in &rows {
                        SelectObject(mem_dc, f_label);
                        let _ = SetTextColor(mem_dc, lbl_col);
                        let lw: Vec<u16> = row.label.encode_utf16().collect();
                        let _ = TextOutW(mem_dc, pad_x, y, &lw);

                        SelectObject(mem_dc, f_val);
                        let _ = SetTextColor(mem_dc, row.accent.unwrap_or(val_col));
                        let vw = text_width(mem_dc, &row.value);
                        let vx = (w - pad_x - vw).max(pad_x);
                        let v_wide: Vec<u16> = row.value.encode_utf16().collect();
                        let _ = TextOutW(mem_dc, vx, y, &v_wide);

                        y += row_h;
                    }

                    let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

                    SelectObject(mem_dc, old_font);
                    let _ = DeleteObject(f_title);
                    let _ = DeleteObject(f_label);
                    let _ = DeleteObject(f_val);
                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(mem_bmp);
                    let _ = DeleteDC(mem_dc);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
