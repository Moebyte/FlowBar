#[cfg(windows)]
use super::layout::SampledTaskbarTheme;
#[cfg(windows)]
use crate::config::{
    parse_hex_rgb, AppConfig, LabelStyle, MetricItemKind, SpeedUnit, TaskbarLayout,
};
#[cfg(windows)]
use crate::monitor::{format_speed, SystemMetrics};

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellKind {
    Speed,
    Percent,
    Temp,
}

#[cfg(windows)]
#[derive(Debug, Clone)]
struct MetricCell {
    label: String,
    value: String,
    color_hex: String,
    kind: CellKind,
    color_label_as_value: bool,
    is_alert: bool,
}

#[cfg(windows)]
#[derive(Debug, Clone)]
struct ColumnPair {
    top: MetricCell,
    bottom: Option<MetricCell>,
}

#[cfg(windows)]
fn build_cells(metrics: &SystemMetrics, cfg: &AppConfig) -> Vec<MetricCell> {
    let tb = &cfg.taskbar;
    let unit = cfg.general.speed_unit;
    let cn = tb.label_style == LabelStyle::Chinese;
    let mut cells = Vec::new();

    for kind in &tb.item_order {
        match kind {
            MetricItemKind::Net if tb.show_net => {
                cells.push(MetricCell {
                    label: if cn { "上传:" } else { "↑" }.to_string(),
                    value: format_speed(metrics.upload_bps, unit),
                    color_hex: tb.color_up.clone(),
                    kind: CellKind::Speed,
                    color_label_as_value: !cn,
                    is_alert: false,
                });
                cells.push(MetricCell {
                    label: if cn { "下载:" } else { "↓" }.to_string(),
                    value: format_speed(metrics.download_bps, unit),
                    color_hex: tb.color_down.clone(),
                    kind: CellKind::Speed,
                    color_label_as_value: !cn,
                    is_alert: false,
                });
            }
            MetricItemKind::Cpu if tb.show_cpu => {
                let is_alert = tb.enable_alerts && metrics.cpu_percent >= tb.alert_cpu_percent as f32;
                cells.push(MetricCell {
                    label: if cn { "CPU:" } else { "CPU" }.to_string(),
                    value: format!("{:>3.0}%", metrics.cpu_percent),
                    color_hex: tb.color_cpu.clone(),
                    kind: CellKind::Percent,
                    color_label_as_value: false,
                    is_alert,
                });
            }
            MetricItemKind::Mem if tb.show_mem => {
                let is_alert = tb.enable_alerts && metrics.mem_percent >= tb.alert_mem_percent as f32;
                cells.push(MetricCell {
                    label: if cn { "内存:" } else { "MEM" }.to_string(),
                    value: format!("{:>3.0}%", metrics.mem_percent),
                    color_hex: tb.color_mem.clone(),
                    kind: CellKind::Percent,
                    color_label_as_value: false,
                    is_alert,
                });
            }
            MetricItemKind::Gpu if tb.show_gpu => {
                let val = metrics
                    .gpu_percent
                    .map(|v| format!("{:>3.0}%", v))
                    .unwrap_or_else(|| " --%".to_string());
                cells.push(MetricCell {
                    label: if cn { "显卡:" } else { "GPU" }.to_string(),
                    value: val,
                    color_hex: tb.color_gpu.clone(),
                    kind: CellKind::Percent,
                    color_label_as_value: false,
                    is_alert: false,
                });
            }
            MetricItemKind::Disk if tb.show_disk => {
                let total_bps = metrics.disk_read_bps + metrics.disk_write_bps;
                cells.push(MetricCell {
                    label: if cn { "硬盘:" } else { "DSK" }.to_string(),
                    value: format_speed(total_bps, SpeedUnit::BytesPerSec),
                    color_hex: tb.color_disk.clone(),
                    kind: CellKind::Speed,
                    color_label_as_value: false,
                    is_alert: false,
                });
            }
            MetricItemKind::Temp if tb.show_temp => {
                let temp_num = metrics.cpu_temp_c.or(metrics.gpu_temp_c);
                let temp_val = temp_num
                    .map(|t| format!("{:>2.0}°C", t))
                    .unwrap_or_else(|| "--°C".to_string());
                let is_alert = tb.enable_alerts
                    && temp_num
                        .map(|t| t >= tb.alert_temp_c as f32)
                        .unwrap_or(false);
                let label = if cn {
                    if metrics.cpu_temp_c.is_some() {
                        "CPU:"
                    } else if metrics.gpu_temp_c.is_some() {
                        "显卡:"
                    } else {
                        "温度:"
                    }
                } else if metrics.cpu_temp_c.is_some() {
                    "TMP"
                } else if metrics.gpu_temp_c.is_some() {
                    "G°C"
                } else {
                    "TMP"
                };
                cells.push(MetricCell {
                    label: label.to_string(),
                    value: temp_val,
                    color_hex: tb.color_temp.clone(),
                    kind: CellKind::Temp,
                    color_label_as_value: false,
                    is_alert,
                });
            }
            _ => {}
        }
    }

    if cells.is_empty() {
        cells.push(MetricCell {
            label: if cn { "上传:" } else { "↑" }.to_string(),
            value: format_speed(metrics.upload_bps, unit),
            color_hex: tb.color_up.clone(),
            kind: CellKind::Speed,
            color_label_as_value: !cn,
            is_alert: false,
        });
        cells.push(MetricCell {
            label: if cn { "下载:" } else { "↓" }.to_string(),
            value: format_speed(metrics.download_bps, unit),
            color_hex: tb.color_down.clone(),
            kind: CellKind::Speed,
            color_label_as_value: !cn,
            is_alert: false,
        });
    }

    cells
}

#[cfg(windows)]
fn group_columns(cells: Vec<MetricCell>, layout: TaskbarLayout) -> Vec<ColumnPair> {
    match layout {
        TaskbarLayout::SingleRow => cells
            .into_iter()
            .map(|c| ColumnPair {
                top: c,
                bottom: None,
            })
            .collect(),
        TaskbarLayout::TwoRow => {
            let mut cols = Vec::new();
            let mut iter = cells.into_iter();
            while let Some(top) = iter.next() {
                let bottom = iter.next();
                cols.push(ColumnPair { top, bottom });
            }
            cols
        }
    }
}

#[cfg(windows)]
fn rgb_to_colorref(r: u8, g: u8, b: u8) -> windows::Win32::Foundation::COLORREF {
    windows::Win32::Foundation::COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

#[cfg(windows)]
fn adapt_color_for_theme(
    hex: &str,
    light_theme: bool,
    follow_theme: bool,
    uniform_color: bool,
) -> (u8, u8, u8) {
    if uniform_color {
        if follow_theme && light_theme {
            return (0, 0, 0);
        }
        return (255, 255, 255);
    }

    let (r, g, b) = parse_hex_rgb(hex);
    if follow_theme && light_theme {
        (
            ((r as f32) * 0.55) as u8,
            ((g as f32) * 0.55) as u8,
            ((b as f32) * 0.55) as u8,
        )
    } else {
        (r, g, b)
    }
}

#[cfg(windows)]
fn resolve_value_rgb(
    cell: &MetricCell,
    alert_hex: &str,
    light_theme: bool,
    follow_theme: bool,
    uniform_color: bool,
) -> (u8, u8, u8) {
    if cell.is_alert {
        let (ar, ag, ab) = parse_hex_rgb(alert_hex);
        if light_theme {
            (
                ((ar as f32) * 0.88) as u8,
                ((ag as f32) * 0.72) as u8,
                ((ab as f32) * 0.72) as u8,
            )
        } else {
            (ar, ag, ab)
        }
    } else {
        adapt_color_for_theme(&cell.color_hex, light_theme, follow_theme, uniform_color)
    }
}

#[cfg(windows)]
fn resolve_label_rgb(cfg: &AppConfig, light_theme: bool) -> (u8, u8, u8) {
    if cfg.taskbar.uniform_color {
        if cfg.taskbar.follow_system_theme && light_theme {
            (0, 0, 0)
        } else {
            (255, 255, 255)
        }
    } else if cfg.taskbar.follow_system_theme && light_theme {
        (15, 23, 42)
    } else {
        parse_hex_rgb(&cfg.taskbar.color_label)
    }
}

#[cfg(windows)]
unsafe fn create_ui_font(
    font_family: &str,
    font_size_pt: i32,
    bold: bool,
    dpi: u32,
    grayscale_aa: bool,
) -> windows::Win32::Graphics::Gdi::HFONT {
    use windows::Win32::Graphics::Gdi::{
        CreateFontW, ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        DEFAULT_QUALITY, FF_DONTCARE, FW_BOLD, FW_NORMAL, OUT_DEFAULT_PRECIS,
    };

    let height = -((font_size_pt as f32 * dpi as f32) / 72.0).round() as i32;
    let weight = if bold { FW_BOLD.0 } else { FW_NORMAL.0 } as i32;
    let quality = if grayscale_aa {
        ANTIALIASED_QUALITY.0 as u32
    } else {
        DEFAULT_QUALITY.0 as u32
    };
    let mut face = [0u16; 32];
    for (i, ch) in font_family.encode_utf16().take(31).enumerate() {
        face[i] = ch;
    }

    CreateFontW(
        height,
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
        quality,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        windows::core::PCWSTR(face.as_ptr()),
    )
}

#[cfg(windows)]
unsafe fn measure_text(hdc: windows::Win32::Graphics::Gdi::HDC, text: &str) -> (i32, i32) {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::GetTextExtentPoint32W;

    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    if !wide.is_empty() {
        let _ = GetTextExtentPoint32W(hdc, &wide, &mut sz);
    }
    (sz.cx, sz.cy)
}

#[cfg(windows)]
fn speed_sample_str(unit: SpeedUnit) -> &'static str {
    match unit {
        SpeedUnit::BytesPerSec => "999.9 M/s",
        SpeedUnit::BitsPerSec => "999.9 Mbp",
    }
}

/// Computes the exact pixel width needed by the taskbar widget at the given DPI.
#[cfg(windows)]
pub fn measure_required_width(
    hwnd: windows::Win32::Foundation::HWND,
    metrics: &SystemMetrics,
    cfg: &AppConfig,
    dpi: u32,
) -> i32 {
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, ReleaseDC, SelectObject};

    let scale = dpi as f32 / 96.0;
    let pad_x = (6.0 * scale).round() as i32;
    let col_gap = (cfg.taskbar.item_spacing as f32 * scale).round() as i32;
    let label_gap = (3.0 * scale).round() as i32;

    let cells = build_cells(metrics, cfg);
    let cols = group_columns(cells, cfg.taskbar.layout);

    unsafe {
        let hdc = GetDC(hwnd);
        if hdc.is_invalid() {
            return (160.0 * scale) as i32;
        }
        let hfont = create_ui_font(
            &cfg.taskbar.font_family,
            cfg.taskbar.font_size,
            cfg.taskbar.font_bold,
            dpi,
            true,
        );
        let old = SelectObject(hdc, hfont);

        let (speed_w, _) = measure_text(hdc, speed_sample_str(cfg.general.speed_unit));
        let (pct_w, _) = measure_text(hdc, "100%");
        let (temp_w, _) = measure_text(hdc, "99°C");

        let mut total = pad_x * 2;
        for (idx, col) in cols.iter().enumerate() {
            if idx > 0 {
                total += col_gap;
            }
            let w1 = measure_cell_stable_width(hdc, &col.top, speed_w, pct_w, temp_w, label_gap);
            let w2 = col
                .bottom
                .as_ref()
                .map(|c| measure_cell_stable_width(hdc, c, speed_w, pct_w, temp_w, label_gap))
                .unwrap_or(0);
            total += w1.max(w2);
        }

        SelectObject(hdc, old);
        let _ = DeleteObject(hfont);
        let _ = ReleaseDC(hwnd, hdc);
        total
    }
}

#[cfg(windows)]
unsafe fn measure_cell_stable_width(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    cell: &MetricCell,
    speed_w: i32,
    pct_w: i32,
    temp_w: i32,
    label_gap: i32,
) -> i32 {
    let (lbl_w, _) = measure_text(hdc, &cell.label);
    let val_w = match cell.kind {
        CellKind::Speed => speed_w,
        CellKind::Percent => pct_w,
        CellKind::Temp => temp_w,
    };
    lbl_w + label_gap + val_w
}

/// Renders the taskbar widget using true 32-bit premultiplied per-pixel Alpha via
/// `UpdateLayeredWindow` (`ULW_ALPHA`), eliminating color-key fringes on Mica/Acrylic taskbars
/// and rendering crisp opaque text even when a translucent background pill is enabled.
/// Returns `true` if `UpdateLayeredWindow` succeeded; callers fall back to `WM_PAINT` otherwise.
#[cfg(windows)]
pub fn render_taskbar_layered(
    hwnd: windows::Win32::Foundation::HWND,
    width: i32,
    height: i32,
    metrics: &SystemMetrics,
    cfg: &AppConfig,
    dpi: u32,
    theme: SampledTaskbarTheme,
) -> bool {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DeleteDC, DeleteObject, FillRect,
        GdiFlush, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TextOutW, AC_SRC_ALPHA,
        AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
        TRANSPARENT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

    let w = width.max(1);
    let h = height.max(1);
    let light_theme = theme.is_light;
    let follow_theme = cfg.taskbar.follow_system_theme;
    let uniform_color = cfg.taskbar.uniform_color;
    let scale = dpi as f32 / 96.0;
    let pad_x = (6.0 * scale).round() as i32;
    let col_gap = (cfg.taskbar.item_spacing as f32 * scale).round() as i32;
    let label_gap = (3.0 * scale).round() as i32;

    let cells = build_cells(metrics, cfg);
    let cols = group_columns(cells, cfg.taskbar.layout);

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return false;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut dst_bits_ptr: *mut c_void = std::ptr::null_mut();
        let dst_dc = CreateCompatibleDC(screen_dc);
        let dst_bmp = match CreateDIBSection(dst_dc, &bmi, DIB_RGB_COLORS, &mut dst_bits_ptr, None, 0)
        {
            Ok(b) if !dst_bits_ptr.is_null() => b,
            _ => {
                let _ = DeleteDC(dst_dc);
                let _ = ReleaseDC(None, screen_dc);
                return false;
            }
        };
        let old_dst_bmp = SelectObject(dst_dc, dst_bmp);

        let mut mask_bits_ptr: *mut c_void = std::ptr::null_mut();
        let mask_dc = CreateCompatibleDC(screen_dc);
        let mask_bmp =
            match CreateDIBSection(mask_dc, &bmi, DIB_RGB_COLORS, &mut mask_bits_ptr, None, 0) {
                Ok(b) if !mask_bits_ptr.is_null() => b,
                _ => {
                    SelectObject(dst_dc, old_dst_bmp);
                    let _ = DeleteObject(dst_bmp);
                    let _ = DeleteDC(dst_dc);
                    let _ = DeleteDC(mask_dc);
                    let _ = ReleaseDC(None, screen_dc);
                    return false;
                }
            };
        let old_mask_bmp = SelectObject(mask_dc, mask_bmp);

        let pixel_count = (w as usize) * (h as usize);
        let dst_pixels = std::slice::from_raw_parts_mut(dst_bits_ptr as *mut u32, pixel_count);
        let mask_pixels = std::slice::from_raw_parts_mut(mask_bits_ptr as *mut u32, pixel_count);

        // Initialize background:
        // - bg_opacity == 0: alpha = 1 (0.4%, invisible) with RGB = 0 so the entire rectangle
        //   still receives hover/right-click hit tests smoothly.
        // - bg_opacity > 0: premultiplied translucent pill with soft rounded corners.
        if cfg.taskbar.bg_opacity == 0 {
            dst_pixels.fill(0x0100_0000);
        } else {
            let a = cfg.taskbar.bg_opacity as u32;
            let (br, bg, bb) = parse_hex_rgb(&cfg.taskbar.bg_color);
            let pr = (br as u32 * a + 127) / 255;
            let pg = (bg as u32 * a + 127) / 255;
            let pb = (bb as u32 * a + 127) / 255;
            let fill_px = (a << 24) | (pr << 16) | (pg << 8) | pb;
            let radius = (4.0 * scale).round().max(2.0) as i32;
            for py in 0..h {
                for px in 0..w {
                    let dx = if px < radius {
                        radius - px
                    } else if px >= w - radius {
                        px - (w - radius - 1)
                    } else {
                        0
                    };
                    let dy = if py < radius {
                        radius - py
                    } else if py >= h - radius {
                        py - (h - radius - 1)
                    } else {
                        0
                    };
                    let inside = dx == 0 || dy == 0 || (dx * dx + dy * dy <= radius * radius);
                    dst_pixels[(py as usize) * (w as usize) + (px as usize)] =
                        if inside { fill_px } else { 0x0100_0000 };
                }
            }
        }

        let hfont = create_ui_font(
            &cfg.taskbar.font_family,
            cfg.taskbar.font_size,
            cfg.taskbar.font_bold,
            dpi,
            true,
        );
        let old_font = SelectObject(mask_dc, hfont);
        let _ = SetBkMode(mask_dc, TRANSPARENT);
        let _ = SetTextColor(mask_dc, COLORREF(0x00FF_FFFF));
        let black_brush = CreateSolidBrush(COLORREF(0));

        let (speed_w, line_h) = measure_text(mask_dc, speed_sample_str(cfg.general.speed_unit));
        let (pct_w, _) = measure_text(mask_dc, "100%");
        let (temp_w, _) = measure_text(mask_dc, "99°C");
        let label_rgb = resolve_label_rgb(cfg, light_theme);

        let composite_text = |text: &str, x: i32, y: i32, rgb: (u8, u8, u8), dst: &mut [u32], mask: &mut [u32]| {
            if text.is_empty() {
                return;
            }
            let (tw, th) = measure_text(mask_dc, text);
            if tw <= 0 || th <= 0 {
                return;
            }
            let x0 = x.max(0);
            let y0 = y.max(0);
            let x1 = (x + tw + 2).min(w);
            let y1 = (y + th + 2).min(h);
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            let clear_rc = RECT {
                left: x0,
                top: y0,
                right: x1,
                bottom: y1,
            };
            let _ = FillRect(mask_dc, &clear_rc, black_brush);
            let wide: Vec<u16> = text.encode_utf16().collect();
            let _ = TextOutW(mask_dc, x, y, &wide);
            let _ = GdiFlush();

            let (sr, sg, sb) = (rgb.0 as u32, rgb.1 as u32, rgb.2 as u32);
            for py in y0..y1 {
                let row_off = (py as usize) * (w as usize);
                for px in x0..x1 {
                    let idx = row_off + (px as usize);
                    let m = mask[idx];
                    let cov = ((m >> 16) & 0xFF).max((m >> 8) & 0xFF).max(m & 0xFF);
                    if cov == 0 {
                        continue;
                    }
                    let d = dst[idx];
                    let da = (d >> 24) & 0xFF;
                    let dr = (d >> 16) & 0xFF;
                    let dg = (d >> 8) & 0xFF;
                    let db = d & 0xFF;
                    let inv = 255 - cov;
                    let out_r = (sr * cov + dr * inv + 127) / 255;
                    let out_g = (sg * cov + dg * inv + 127) / 255;
                    let out_b = (sb * cov + db * inv + 127) / 255;
                    let out_a = (cov + (da * inv + 127) / 255).min(255);
                    dst[idx] = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
                }
            }
        };

        let mut draw_layered_cell = |x: i32, y: i32, col_w: i32, cell: &MetricCell| {
            let val_rgb = resolve_value_rgb(
                cell,
                &cfg.taskbar.color_alert,
                light_theme,
                follow_theme,
                uniform_color,
            );
            let lbl_rgb = if cell.color_label_as_value {
                val_rgb
            } else {
                label_rgb
            };
            composite_text(&cell.label, x, y, lbl_rgb, dst_pixels, mask_pixels);
            let trimmed = cell.value.trim();
            let (val_w, _) = measure_text(mask_dc, trimmed);
            let val_x = (x + col_w - val_w).max(x);
            composite_text(trimmed, val_x, y, val_rgb, dst_pixels, mask_pixels);
        };

        let mut cur_x = pad_x;
        let is_two_row = cfg.taskbar.layout == TaskbarLayout::TwoRow;

        for (idx, col) in cols.iter().enumerate() {
            if idx > 0 {
                cur_x += col_gap;
            }
            let w1 =
                measure_cell_stable_width(mask_dc, &col.top, speed_w, pct_w, temp_w, label_gap);
            let w2 = col
                .bottom
                .as_ref()
                .map(|c| measure_cell_stable_width(mask_dc, c, speed_w, pct_w, temp_w, label_gap))
                .unwrap_or(0);
            let col_w = w1.max(w2);

            if is_two_row {
                let row_gap = (1.0 * scale).round() as i32;
                let total_h = line_h * 2 + row_gap;
                let top_y = ((h - total_h) / 2).max(0);
                let bot_y = top_y + line_h + row_gap;

                draw_layered_cell(cur_x, top_y, col_w, &col.top);
                if let Some(ref bot) = col.bottom {
                    draw_layered_cell(cur_x, bot_y, col_w, bot);
                }
            } else {
                let mid_y = ((h - line_h) / 2).max(0);
                draw_layered_cell(cur_x, mid_y, col_w, &col.top);
            }

            cur_x += col_w;
        }

        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = UpdateLayeredWindow(
            hwnd,
            screen_dc,
            None,
            Some(&sz),
            dst_dc,
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
        .is_ok();

        let _ = DeleteObject(black_brush);
        SelectObject(mask_dc, old_font);
        let _ = DeleteObject(hfont);
        SelectObject(mask_dc, old_mask_bmp);
        let _ = DeleteObject(mask_bmp);
        let _ = DeleteDC(mask_dc);
        SelectObject(dst_dc, old_dst_bmp);
        let _ = DeleteObject(dst_bmp);
        let _ = DeleteDC(dst_dc);
        let _ = ReleaseDC(None, screen_dc);

        ok
    }
}

#[cfg(windows)]
pub fn paint_taskbar(
    hwnd: windows::Win32::Foundation::HWND,
    metrics: &SystemMetrics,
    cfg: &AppConfig,
    dpi: u32,
    theme: SampledTaskbarTheme,
) {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush,
        DeleteDC, DeleteObject, EndPaint, FillRect, SelectObject, SetBkMode, PAINTSTRUCT, SRCCOPY,
        TRANSPARENT,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

    let light_theme = theme.is_light;
    let follow_theme = cfg.taskbar.follow_system_theme;
    let uniform_color = cfg.taskbar.uniform_color;
    let scale = dpi as f32 / 96.0;
    let pad_x = (6.0 * scale).round() as i32;
    let col_gap = (cfg.taskbar.item_spacing as f32 * scale).round() as i32;
    let label_gap = (3.0 * scale).round() as i32;

    let cells = build_cells(metrics, cfg);
    let cols = group_columns(cells, cfg.taskbar.layout);

    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_invalid() {
            return;
        }

        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, mem_bmp);

        let bg_colorref = if cfg.taskbar.bg_opacity == 0 {
            COLORREF(theme.key_color)
        } else {
            let (r, g, b) = parse_hex_rgb(&cfg.taskbar.bg_color);
            rgb_to_colorref(r, g, b)
        };
        let bg_brush = CreateSolidBrush(bg_colorref);
        let _ = FillRect(mem_dc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush);

        let hfont = create_ui_font(
            &cfg.taskbar.font_family,
            cfg.taskbar.font_size,
            cfg.taskbar.font_bold,
            dpi,
            false,
        );
        let old_font = SelectObject(mem_dc, hfont);
        let _ = SetBkMode(mem_dc, TRANSPARENT);

        let (speed_w, line_h) = measure_text(mem_dc, speed_sample_str(cfg.general.speed_unit));
        let (pct_w, _) = measure_text(mem_dc, "100%");
        let (temp_w, _) = measure_text(mem_dc, "99°C");

        let (lr, lg, lb) = resolve_label_rgb(cfg, light_theme);
        let label_colorref = rgb_to_colorref(lr, lg, lb);

        let mut cur_x = pad_x;
        let is_two_row = cfg.taskbar.layout == TaskbarLayout::TwoRow;

        for (idx, col) in cols.iter().enumerate() {
            if idx > 0 {
                cur_x += col_gap;
            }
            let w1 = measure_cell_stable_width(mem_dc, &col.top, speed_w, pct_w, temp_w, label_gap);
            let w2 = col
                .bottom
                .as_ref()
                .map(|c| measure_cell_stable_width(mem_dc, c, speed_w, pct_w, temp_w, label_gap))
                .unwrap_or(0);
            let col_w = w1.max(w2);

            if is_two_row {
                let row_gap = (1.0 * scale).round() as i32;
                let total_h = line_h * 2 + row_gap;
                let top_y = ((h - total_h) / 2).max(0);
                let bot_y = top_y + line_h + row_gap;

                draw_cell(
                    mem_dc,
                    cur_x,
                    top_y,
                    col_w,
                    &col.top,
                    label_colorref,
                    &cfg.taskbar.color_alert,
                    light_theme,
                    follow_theme,
                    uniform_color,
                );
                if let Some(ref bot) = col.bottom {
                    draw_cell(
                        mem_dc,
                        cur_x,
                        bot_y,
                        col_w,
                        bot,
                        label_colorref,
                        &cfg.taskbar.color_alert,
                        light_theme,
                        follow_theme,
                        uniform_color,
                    );
                }
            } else {
                let mid_y = ((h - line_h) / 2).max(0);
                draw_cell(
                    mem_dc,
                    cur_x,
                    mid_y,
                    col_w,
                    &col.top,
                    label_colorref,
                    &cfg.taskbar.color_alert,
                    light_theme,
                    follow_theme,
                    uniform_color,
                );
            }

            cur_x += col_w;
        }

        let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

        SelectObject(mem_dc, old_font);
        let _ = DeleteObject(hfont);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(mem_bmp);
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
unsafe fn draw_cell(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    x: i32,
    y: i32,
    col_w: i32,
    cell: &MetricCell,
    label_colorref: windows::Win32::Foundation::COLORREF,
    alert_hex: &str,
    light_theme: bool,
    follow_theme: bool,
    uniform_color: bool,
) {
    use windows::Win32::Graphics::Gdi::{SetTextColor, TextOutW};

    let (vr, vg, vb) = resolve_value_rgb(cell, alert_hex, light_theme, follow_theme, uniform_color);
    let val_colorref = rgb_to_colorref(vr, vg, vb);

    let lbl_wide: Vec<u16> = cell.label.encode_utf16().collect();
    let _ = SetTextColor(
        hdc,
        if cell.color_label_as_value {
            val_colorref
        } else {
            label_colorref
        },
    );
    let _ = TextOutW(hdc, x, y, &lbl_wide);

    let trimmed = cell.value.trim();
    let val_wide: Vec<u16> = trimmed.encode_utf16().collect();
    let (val_w, _) = measure_text(hdc, trimmed);
    let val_x = (x + col_w - val_w).max(x);
    let _ = SetTextColor(hdc, val_colorref);
    let _ = TextOutW(hdc, val_x, y, &val_wide);
}
