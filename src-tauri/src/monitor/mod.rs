pub mod disk;
pub mod gpu_temp;
pub mod network;
pub mod system;

use crate::config::SpeedUnit;
use gpu_temp::GpuDeviceInfo;
use network::NetworkAdapterInfo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemMetrics {
    pub upload_bps: f64,
    pub download_bps: f64,
    pub active_adapter_name: String,
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub battery_percent: Option<u8>,
    pub battery_charging: Option<bool>,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_active_percent: f32,
    pub gpu_name: String,
    pub gpu_percent: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_mem_used_mb: Option<u64>,
    pub gpu_mem_total_mb: Option<u64>,
    pub cpu_temp_c: Option<f32>,
    pub temp_source: String,
    pub today_upload_bytes: u64,
    pub today_download_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CollectNeeds {
    pub need_disk: bool,
    pub need_gpu_temp: bool,
}

pub struct MetricsCollector {
    net: network::NetworkMonitor,
    sys: system::SystemMonitor,
    disk: Option<disk::DiskMonitor>,
    gpu_temp: Option<gpu_temp::GpuTempMonitor>,
}

impl MetricsCollector {
    pub fn new() -> Self {
        Self {
            net: network::NetworkMonitor::new(),
            sys: system::SystemMonitor::new(),
            disk: None,
            gpu_temp: None,
        }
    }

    pub fn collect(
        &mut self,
        selected_interface: Option<&str>,
        selected_gpu: Option<&str>,
        lhm_url: &str,
        needs: CollectNeeds,
    ) -> (SystemMetrics, Vec<NetworkAdapterInfo>, Vec<GpuDeviceInfo>, u64, u64) {
        let net_s = self.net.sample(selected_interface);
        let sys_s = self.sys.sample();

        // Lazy-initialize heavy collectors only when actually needed (low-spec PC friendly)
        let disk_s = if needs.need_disk {
            self.disk.get_or_insert_with(disk::DiskMonitor::new).sample()
        } else {
            if self.disk.is_some() {
                self.disk = None;
            }
            disk::DiskSample::default()
        };

        let (gpu_s, gpus) = if needs.need_gpu_temp {
            let mon = self.gpu_temp.get_or_insert_with(gpu_temp::GpuTempMonitor::new);
            let sample = mon.sample(lhm_url, selected_gpu);
            let list = mon.available_gpus();
            (sample, list)
        } else {
            if self.gpu_temp.is_some() {
                self.gpu_temp = None;
            }
            (
                gpu_temp::GpuTempSample {
                    temp_source: "按需休眠 (开启 GPU/温度显示后启用)".to_string(),
                    ..Default::default()
                },
                Vec::new(),
            )
        };

        let metrics = SystemMetrics {
            upload_bps: net_s.upload_bps,
            download_bps: net_s.download_bps,
            active_adapter_name: net_s.active_adapter_name,
            cpu_percent: sys_s.cpu_percent,
            mem_percent: sys_s.mem_percent,
            mem_used_bytes: sys_s.mem_used_bytes,
            mem_total_bytes: sys_s.mem_total_bytes,
            battery_percent: sys_s.battery_percent,
            battery_charging: sys_s.battery_charging,
            disk_read_bps: disk_s.read_bps,
            disk_write_bps: disk_s.write_bps,
            disk_active_percent: disk_s.active_percent,
            gpu_name: gpu_s.gpu_name,
            gpu_percent: gpu_s.gpu_percent,
            gpu_temp_c: gpu_s.gpu_temp_c,
            gpu_mem_used_mb: gpu_s.gpu_mem_used_mb,
            gpu_mem_total_mb: gpu_s.gpu_mem_total_mb,
            cpu_temp_c: gpu_s.cpu_temp_c,
            temp_source: gpu_s.temp_source,
            today_upload_bytes: 0,
            today_download_bytes: 0,
        };

        (
            metrics,
            net_s.adapters,
            gpus,
            net_s.delta_up_bytes,
            net_s.delta_down_bytes,
        )
    }
}

/// Compact fixed-width-friendly speed formatter for the Windows taskbar.
pub fn format_speed(bytes_per_sec: f64, unit: SpeedUnit) -> String {
    let (val, units) = match unit {
        SpeedUnit::BytesPerSec => (bytes_per_sec.max(0.0), ["B/s", "K/s", "M/s", "G/s"]),
        SpeedUnit::BitsPerSec => (
            (bytes_per_sec.max(0.0)) * 8.0,
            ["bps", "Kbp", "Mbp", "Gbp"],
        ),
    };

    if val < 1024.0 {
        format!("{:>4.0} {}", val, units[0])
    } else if val < 1024.0 * 1024.0 {
        let kb = val / 1024.0;
        if kb < 100.0 {
            format!("{:>4.1} {}", kb, units[1])
        } else {
            format!("{:>4.0} {}", kb, units[1])
        }
    } else if val < 1024.0 * 1024.0 * 1024.0 {
        let mb = val / (1024.0 * 1024.0);
        if mb < 100.0 {
            format!("{:>4.1} {}", mb, units[2])
        } else {
            format!("{:>4.0} {}", mb, units[2])
        }
    } else {
        let gb = val / (1024.0 * 1024.0 * 1024.0);
        format!("{:>4.2} {}", gb, units[3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_speed() {
        assert_eq!(format_speed(0.0, SpeedUnit::BytesPerSec).trim(), "0 B/s");
        assert_eq!(
            format_speed(1536.0, SpeedUnit::BytesPerSec).trim(),
            "1.5 K/s"
        );
        assert_eq!(
            format_speed(12.5 * 1024.0 * 1024.0, SpeedUnit::BytesPerSec).trim(),
            "12.5 M/s"
        );
        assert_eq!(
            format_speed(128.0 * 1024.0, SpeedUnit::BitsPerSec).trim(),
            "1.0 Mbp"
        );
    }
}
