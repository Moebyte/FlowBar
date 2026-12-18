use crate::config::{AppConfig, LabelStyle, SpeedUnit, TaskbarLayout};

/// Parses a TrafficMonitor `config.ini` text and applies matching taskbar & general preferences
/// onto a cloned `AppConfig`.
pub fn apply_traffic_monitor_ini(base: &AppConfig, ini_text: &str) -> Result<AppConfig, String> {
    let mut cfg = base.clone();
    let mut section = String::new();
    let mut matched_keys = 0usize;

    for raw_line in ini_text.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().trim_matches('"').trim();

        match (section.as_str(), key.as_str()) {
            ("general", "monitor_time_span") => {
                if let Ok(ms) = val.parse::<u64>() {
                    cfg.general.refresh_interval_ms = ms;
                    matched_keys += 1;
                }
            }
            ("task_bar", "font_name") if !val.is_empty() => {
                // Canonicalize "微软雅黑" to "Microsoft YaHei" so it works across all Windows locales
                cfg.taskbar.font_family = if val == "微软雅黑" {
                    "Microsoft YaHei".to_string()
                } else {
                    val.to_string()
                };
                matched_keys += 1;
            }
            ("task_bar", "font_size") => {
                if let Ok(sz) = val.parse::<i32>() {
                    cfg.taskbar.font_size = sz;
                    matched_keys += 1;
                }
            }
            ("task_bar", "font_style") => {
                if let Ok(style) = val.parse::<u32>() {
                    cfg.taskbar.font_bold = (style & 1) != 0;
                    matched_keys += 1;
                }
            }
            ("task_bar", "item_space") => {
                if let Ok(sp) = val.parse::<i32>() {
                    cfg.taskbar.item_spacing = sp;
                    matched_keys += 1;
                }
            }
            ("task_bar", "horizontal_arrange") => {
                if let Some(b) = parse_bool(val) {
                    cfg.taskbar.layout = if b {
                        TaskbarLayout::SingleRow
                    } else {
                        TaskbarLayout::TwoRow
                    };
                    matched_keys += 1;
                }
            }
            ("task_bar", "task_bar_wnd_on_left") => {
                if let Some(b) = parse_bool(val) {
                    cfg.taskbar.align_right = !b;
                    matched_keys += 1;
                }
            }
            ("task_bar", "unit_byte") => {
                if let Some(b) = parse_bool(val) {
                    cfg.general.speed_unit = if b {
                        SpeedUnit::BytesPerSec
                    } else {
                        SpeedUnit::BitsPerSec
                    };
                    matched_keys += 1;
                }
            }
            ("task_bar", "specify_each_item_color") => {
                if let Some(b) = parse_bool(val) {
                    cfg.taskbar.uniform_color = !b;
                    matched_keys += 1;
                }
            }
            ("task_bar", "auto_adapt_light_theme") => {
                if let Some(b) = parse_bool(val) {
                    cfg.taskbar.follow_system_theme = b;
                    matched_keys += 1;
                }
            }
            ("task_bar", "up_string") => {
                cfg.taskbar.label_style = if val.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) {
                    LabelStyle::Chinese
                } else {
                    LabelStyle::Compact
                };
                matched_keys += 1;
            }
            ("task_bar", "tbar_display_item") => {
                if let Ok(mask) = val.parse::<u32>() {
                    cfg.taskbar.show_net = (mask & (1 | 2)) != 0;
                    cfg.taskbar.show_cpu = (mask & 4) != 0;
                    cfg.taskbar.show_mem = (mask & 8) != 0;
                    cfg.taskbar.show_gpu = (mask & 16) != 0;
                    cfg.taskbar.show_temp = (mask & (32 | 64)) != 0;
                    cfg.taskbar.show_disk = (mask & (128 | 512)) != 0;
                    matched_keys += 1;
                }
            }
            _ => {}
        }
    }

    if matched_keys == 0 {
        return Err("未在文件中识别到有效的 TrafficMonitor [task_bar] 配置项".to_string());
    }

    cfg.sanitize();
    Ok(cfg)
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_import_traffic_monitor_ini() {
        let sample = r#"
[general]
monitor_time_span = 1000
[task_bar]
tbar_display_item = 119
font_name = 微软雅黑
font_size = 9
font_style = 1
up_string = "上传: "
specify_each_item_color = false
horizontal_arrange = false
task_bar_wnd_on_left = false
unit_byte = true
item_space = 4
"#;
        let base = AppConfig::default();
        let imported = apply_traffic_monitor_ini(&base, sample).unwrap();
        assert_eq!(imported.taskbar.font_family, "Microsoft YaHei");
        assert_eq!(imported.taskbar.font_size, 9);
        assert!(imported.taskbar.font_bold);
        assert!(imported.taskbar.uniform_color);
        assert_eq!(imported.taskbar.label_style, LabelStyle::Chinese);
        assert_eq!(imported.taskbar.item_spacing, 4);
        assert!(imported.taskbar.show_net);
        assert!(imported.taskbar.show_cpu);
        assert!(imported.taskbar.show_gpu);
        assert!(imported.taskbar.show_temp);
    }
}
