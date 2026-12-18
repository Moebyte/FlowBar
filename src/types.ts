export type SpeedUnit = "bytes_per_sec" | "bits_per_sec";
export type TaskbarLayout = "two_row" | "single_row";
export type LabelStyle = "chinese" | "compact";
export type UiTheme = "system" | "light" | "dark";
export type AppLanguage = "auto" | "zh_cn" | "en_us";
export type TaskbarMonitorMode = "primary" | "secondary" | "all";
export type MetricItemKind = "net" | "cpu" | "mem" | "gpu" | "disk" | "temp";

export interface GeneralConfig {
  selected_interface: string | null;
  selected_gpu: string | null;
  refresh_interval_ms: number;
  speed_unit: SpeedUnit;
  ui_theme: UiTheme;
  language: AppLanguage;
  auto_start: boolean;
  start_minimized: boolean;
  hide_in_fullscreen: boolean;
  lhm_url: string;
  update_repo: string;
  update_mirror: string;
}

export interface TaskbarConfig {
  enabled: boolean;
  show_tooltip: boolean;
  monitor_mode: TaskbarMonitorMode;
  smart_avoid: boolean;
  layout: TaskbarLayout;
  label_style: LabelStyle;
  uniform_color: boolean;
  enable_alerts: boolean;
  alert_cpu_percent: number;
  alert_mem_percent: number;
  alert_temp_c: number;
  color_alert: string;
  show_net: boolean;
  show_cpu: boolean;
  show_mem: boolean;
  show_gpu: boolean;
  show_disk: boolean;
  show_temp: boolean;
  item_order: MetricItemKind[];
  font_family: string;
  font_size: number;
  font_bold: boolean;
  follow_system_theme: boolean;
  color_up: string;
  color_down: string;
  color_cpu: string;
  color_mem: string;
  color_gpu: string;
  color_disk: string;
  color_temp: string;
  color_label: string;
  bg_color: string;
  bg_opacity: number;
  align_right: boolean;
  horizontal_offset: number;
  vertical_offset: number;
  item_spacing: number;
}

export interface AppConfig {
  general: GeneralConfig;
  taskbar: TaskbarConfig;
}

export interface SystemMetrics {
  upload_bps: number;
  download_bps: number;
  active_adapter_name: string;
  cpu_percent: number;
  mem_percent: number;
  mem_used_bytes: number;
  mem_total_bytes: number;
  battery_percent: number | null;
  battery_charging: boolean | null;
  disk_read_bps: number;
  disk_write_bps: number;
  disk_active_percent: number;
  gpu_name: string;
  gpu_percent: number | null;
  gpu_temp_c: number | null;
  gpu_mem_used_mb: number | null;
  gpu_mem_total_mb: number | null;
  cpu_temp_c: number | null;
  temp_source: string;
  today_upload_bytes: number;
  today_download_bytes: number;
}

export interface NetworkAdapterInfo {
  id: string;
  name: string;
  description: string;
  is_physical: boolean;
  is_up: boolean;
  in_octets: number;
  out_octets: number;
}

export interface GpuDeviceInfo {
  id: string;
  name: string;
  vendor: string;
}

export interface DailyTraffic {
  date: string;
  upload_bytes: number;
  download_bytes: number;
}

export interface TrafficSummary {
  today_upload: number;
  today_download: number;
  month_upload: number;
  month_download: number;
  total_upload: number;
  total_download: number;
  daily_records: DailyTraffic[];
}

export function formatSpeed(bps: number, unit: SpeedUnit = "bytes_per_sec"): string {
  const val = unit === "bits_per_sec" ? Math.max(0, bps) * 8 : Math.max(0, bps);
  const units =
    unit === "bits_per_sec"
      ? ["bps", "Kbps", "Mbps", "Gbps"]
      : ["B/s", "KB/s", "MB/s", "GB/s"];

  if (val < 1024) return `${val.toFixed(0)} ${units[0]}`;
  if (val < 1024 ** 2) return `${(val / 1024).toFixed(val / 1024 < 100 ? 1 : 0)} ${units[1]}`;
  if (val < 1024 ** 3)
    return `${(val / 1024 ** 2).toFixed(val / 1024 ** 2 < 100 ? 1 : 0)} ${units[2]}`;
  return `${(val / 1024 ** 3).toFixed(2)} ${units[3]}`;
}

export function formatBytes(bytes: number): string {
  const val = Math.max(0, bytes);
  if (val < 1024) return `${val.toFixed(0)} B`;
  if (val < 1024 ** 2) return `${(val / 1024).toFixed(1)} KB`;
  if (val < 1024 ** 3) return `${(val / 1024 ** 2).toFixed(2)} MB`;
  if (val < 1024 ** 4) return `${(val / 1024 ** 3).toFixed(2)} GB`;
  return `${(val / 1024 ** 4).toFixed(2)} TB`;
}
