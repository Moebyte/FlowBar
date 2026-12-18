use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedUnit {
    BytesPerSec,
    BitsPerSec,
}

impl Default for SpeedUnit {
    fn default() -> Self {
        Self::BytesPerSec
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarLayout {
    TwoRow,
    SingleRow,
}

impl Default for TaskbarLayout {
    fn default() -> Self {
        Self::TwoRow
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelStyle {
    Chinese,
    Compact,
}

impl Default for LabelStyle {
    fn default() -> Self {
        Self::Chinese
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTheme {
    System,
    Light,
    Dark,
}

impl Default for UiTheme {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppLanguage {
    Auto,
    ZhCn,
    EnUs,
}

impl Default for AppLanguage {
    fn default() -> Self {
        Self::Auto
    }
}

impl AppLanguage {
    pub fn is_chinese(self) -> bool {
        match self {
            AppLanguage::ZhCn => true,
            AppLanguage::EnUs => false,
            AppLanguage::Auto => is_cjk_locale(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarMonitorMode {
    Primary,
    Secondary,
    All,
}

impl Default for TaskbarMonitorMode {
    fn default() -> Self {
        Self::Primary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricItemKind {
    Net,
    Cpu,
    Mem,
    Gpu,
    Disk,
    Temp,
}

pub const DEFAULT_ITEM_ORDER: [MetricItemKind; 6] = [
    MetricItemKind::Net,
    MetricItemKind::Cpu,
    MetricItemKind::Mem,
    MetricItemKind::Gpu,
    MetricItemKind::Disk,
    MetricItemKind::Temp,
];

pub fn default_item_order() -> Vec<MetricItemKind> {
    DEFAULT_ITEM_ORDER.to_vec()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// None = auto-aggregate active physical interfaces; Some(luid_str) = specific adapter
    pub selected_interface: Option<String>,
    /// None = auto-select primary GPU; Some("nvml:0" | "adl:0") = specific GPU
    pub selected_gpu: Option<String>,
    pub refresh_interval_ms: u64,
    pub speed_unit: SpeedUnit,
    pub ui_theme: UiTheme,
    pub language: AppLanguage,
    pub auto_start: bool,
    pub start_minimized: bool,
    pub hide_in_fullscreen: bool,
    /// Optional LibreHardwareMonitor HTTP JSON endpoint (e.g. "http://127.0.0.1:8085/data.json")
    pub lhm_url: String,
    /// GitHub repository for online update checks (format: "owner/repo")
    pub update_repo: String,
    /// Optional GitHub download mirror prefix (e.g. "https://gh-proxy.com/")
    pub update_mirror: String,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            selected_interface: None,
            selected_gpu: None,
            refresh_interval_ms: 1000,
            speed_unit: SpeedUnit::BytesPerSec,
            ui_theme: UiTheme::System,
            language: AppLanguage::Auto,
            auto_start: false,
            start_minimized: false,
            hide_in_fullscreen: true,
            lhm_url: String::new(),
            update_repo: "Moebyte/FlowBar".to_string(),
            update_mirror: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub show_tooltip: bool,
    pub monitor_mode: TaskbarMonitorMode,
    pub smart_avoid: bool,
    pub layout: TaskbarLayout,
    pub label_style: LabelStyle,
    pub uniform_color: bool,
    pub enable_alerts: bool,
    pub alert_cpu_percent: u8,
    pub alert_mem_percent: u8,
    pub alert_temp_c: u8,
    pub color_alert: String,
    pub show_net: bool,
    pub show_cpu: bool,
    pub show_mem: bool,
    pub show_gpu: bool,
    pub show_disk: bool,
    pub show_temp: bool,
    pub item_order: Vec<MetricItemKind>,
    pub font_family: String,
    pub font_size: i32,
    pub font_bold: bool,
    pub follow_system_theme: bool,
    pub color_up: String,
    pub color_down: String,
    pub color_cpu: String,
    pub color_mem: String,
    pub color_gpu: String,
    pub color_disk: String,
    pub color_temp: String,
    pub color_label: String,
    pub bg_color: String,
    pub bg_opacity: u8,
    pub align_right: bool,
    pub horizontal_offset: i32,
    pub vertical_offset: i32,
    pub item_spacing: i32,
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        let is_cjk = is_cjk_locale();
        Self {
            enabled: true,
            show_tooltip: true,
            monitor_mode: TaskbarMonitorMode::Primary,
            smart_avoid: true,
            layout: TaskbarLayout::TwoRow,
            label_style: if is_cjk {
                LabelStyle::Chinese
            } else {
                LabelStyle::Compact
            },
            uniform_color: true,
            enable_alerts: true,
            alert_cpu_percent: 85,
            alert_mem_percent: 85,
            alert_temp_c: 80,
            color_alert: "#EF4444".to_string(),
            show_net: true,
            show_cpu: true,
            show_mem: true,
            show_gpu: false,
            show_disk: false,
            show_temp: false,
            item_order: default_item_order(),
            // "Microsoft YaHei" is the canonical Windows face name for 微软雅黑 and works across all locales
            font_family: if is_cjk {
                "Microsoft YaHei".to_string()
            } else {
                "Segoe UI".to_string()
            },
            font_size: 9,
            font_bold: true,
            follow_system_theme: true,
            color_up: "#38BDF8".to_string(),
            color_down: "#34D399".to_string(),
            color_cpu: "#FBBF24".to_string(),
            color_mem: "#C084FC".to_string(),
            color_gpu: "#FB7185".to_string(),
            color_disk: "#60A5FA".to_string(),
            color_temp: "#FB923C".to_string(),
            color_label: "#E2E8F0".to_string(),
            bg_color: "#0F172A".to_string(),
            bg_opacity: 0,
            align_right: true,
            horizontal_offset: 0,
            vertical_offset: 0,
            item_spacing: 6,
        }
    }
}

#[cfg(windows)]
fn is_cjk_locale() -> bool {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x3FF;
    // 0x04 = Chinese, 0x11 = Japanese, 0x12 = Korean
    primary == 0x04 || primary == 0x11 || primary == 0x12
}

#[cfg(not(windows))]
fn is_cjk_locale() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub taskbar: TaskbarConfig,
}

impl AppConfig {
    /// Returns true if running in Portable Mode (either `portable.txt`, `.portable`, or
    /// `config.toml` exists alongside the executable).
    pub fn is_portable_mode() -> bool {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("portable.txt").exists()
                    || dir.join(".portable").exists()
                    || dir.join("config.toml").exists();
            }
        }
        false
    }

    pub fn data_dir() -> PathBuf {
        if Self::is_portable_mode() {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    return dir.to_path_buf();
                }
            }
        }
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("FlowBar");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.toml")
    }

    pub fn sanitize(&mut self) {
        self.general.refresh_interval_ms = self.general.refresh_interval_ms.clamp(500, 5000);
        self.taskbar.font_size = self.taskbar.font_size.clamp(7, 16);
        self.taskbar.horizontal_offset = self.taskbar.horizontal_offset.clamp(-1200, 1200);
        self.taskbar.vertical_offset = self.taskbar.vertical_offset.clamp(-20, 20);
        self.taskbar.item_spacing = self.taskbar.item_spacing.clamp(4, 32);
        self.taskbar.alert_cpu_percent = self.taskbar.alert_cpu_percent.clamp(50, 100);
        self.taskbar.alert_mem_percent = self.taskbar.alert_mem_percent.clamp(50, 100);
        self.taskbar.alert_temp_c = self.taskbar.alert_temp_c.clamp(45, 110);

        let mut normalized = Vec::with_capacity(DEFAULT_ITEM_ORDER.len());
        for item in &self.taskbar.item_order {
            if !normalized.contains(item) {
                normalized.push(*item);
            }
        }
        for item in DEFAULT_ITEM_ORDER {
            if !normalized.contains(&item) {
                normalized.push(item);
            }
        }
        self.taskbar.item_order = normalized;
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = toml::from_str::<AppConfig>(&content) {
                cfg.sanitize();
                return cfg;
            }
        }
        let cfg = AppConfig::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let content = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, content).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Parse "#RRGGBB" into (R, G, B). Falls back to white if malformed.
pub fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return (r, g, b);
        }
    }
    (226, 232, 240)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hex_rgb() {
        assert_eq!(parse_hex_rgb("#38BDF8"), (56, 189, 248));
        assert_eq!(parse_hex_rgb("34D399"), (52, 211, 153));
        assert_eq!(parse_hex_rgb("bad"), (226, 232, 240));
    }

    #[test]
    fn test_config_roundtrip() {
        let mut cfg = AppConfig::default();
        cfg.general.refresh_interval_ms = 200;
        cfg.sanitize();
        assert_eq!(cfg.general.refresh_interval_ms, 500);
        let s = toml::to_string(&cfg).unwrap();
        let parsed: AppConfig = toml::from_str(&s).unwrap();
        assert_eq!(parsed.general.refresh_interval_ms, 500);
        assert!(
            parsed.taskbar.font_family == "Microsoft YaHei"
                || parsed.taskbar.font_family == "Segoe UI"
        );
    }
}
