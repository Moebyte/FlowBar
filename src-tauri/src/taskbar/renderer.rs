#[cfg(windows)]
use super::layout::SampledTaskbarTheme;
#[cfg(windows)]
use crate::config::{parse_hex_rgb, AppConfig, LabelStyle, TaskbarLayout};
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

    if tb.show_net {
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

    if tb.show_cpu {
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

    if tb.show_mem {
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

    if tb.show_gpu {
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

    if tb.show_disk {
        let total_bps = metrics.disk_read_bps + metrics.disk_write_bps;
        cells.push(MetricCell {
            label: if cn { "硬盘:" } else { "DSK" }.to_string(),
            value: format_speed(total_bps, crate::config::SpeedUnit::BytesPerSec),
            color_hex: tb.color_disk.clone(),
            kind: CellKind::Speed,
            color_label_as_value: false,
            is_alert: false,
        });
    }

    if tb.show_temp {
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
unsafe fn create_ui_font(
    font_family: &str,
    font_size_pt: i32,
    bold: bool,
    dpi: u32,
) -> windows::Win32::Graphics::Gdi::HFONT {
    use windows::Win32::Graphics::Gdi::{
        CreateFontW, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DEFAULT_QUALITY,
        FF_DONTCARE, FW_BOLD, FW_NORMAL, OUT_DEFAULT_PRECIS,
    };

    let height = -((font_size_pt as f32 * dpi as f32) / 72.0).round() as i32;
    let weight = if bold { FW_BOLD.0 } else { FW_NORMAL.0 } as i32;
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
        DEFAULT_QUALITY.0 as u32,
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
        );
        let old = SelectObject(hdc, hfont);

        let (speed_w, _) = measure_text(hdc, "999.9 M/s");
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
        );
        let old_font = SelectObject(mem_dc, hfont);
        let _ = SetBkMode(mem_dc, TRANSPARENT);

        let (speed_w, line_h) = measure_text(mem_dc, "999.9 M/s");
        let (pct_w, _) = measure_text(mem_dc, "100%");
        let (temp_w, _) = measure_text(mem_dc, "99°C");

        let (lr, lg, lb) = if uniform_color {
            if follow_theme && light_theme {
                (0, 0, 0)
            } else {
                (255, 255, 255)
            }
        } else if follow_theme && light_theme {
            (15, 23, 42)
        } else {
            parse_hex_rgb(&cfg.taskbar.color_label)
        };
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

    let (vr, vg, vb) = if cell.is_alert {
        let (ar, ag, ab) = parse_hex_rgb(alert_hex);
        if light_theme {
            // Deepen slightly on light taskbar for crisp contrast
            (((ar as f32) * 0.88) as u8, ((ag as f32) * 0.72) as u8, ((ab as f32) * 0.72) as u8)
        } else {
            (ar, ag, ab)
        }
    } else {
        adapt_color_for_theme(&cell.color_hex, light_theme, follow_theme, uniform_color)
    };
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
