#[derive(Debug, Clone, Default)]
pub struct SystemSample {
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub battery_percent: Option<u8>,
    pub battery_charging: Option<bool>,
}

pub struct SystemMonitor {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev: bool,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut m = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev: false,
        };
        let _ = m.sample();
        m
    }

    #[cfg(windows)]
    pub fn sample(&mut self) -> SystemSample {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        use windows::Win32::System::Threading::GetSystemTimes;

        let mut cpu_percent = 0.0f32;
        unsafe {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let i = ft_to_u64(idle);
                let k = ft_to_u64(kernel);
                let u = ft_to_u64(user);
                if self.has_prev {
                    let di = i.saturating_sub(self.prev_idle);
                    let dk = k.saturating_sub(self.prev_kernel);
                    let du = u.saturating_sub(self.prev_user);
                    let total = dk.saturating_add(du);
                    if total > 0 {
                        let active = total.saturating_sub(di);
                        cpu_percent = ((active as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32;
                    }
                }
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.has_prev = true;
            }
        }

        let mut mem_percent = 0.0f32;
        let mut mem_used_bytes = 0u64;
        let mut mem_total_bytes = 0u64;
        unsafe {
            let mut status = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut status).is_ok() {
                mem_total_bytes = status.ullTotalPhys;
                mem_used_bytes = status.ullTotalPhys.saturating_sub(status.ullAvailPhys);
                if mem_total_bytes > 0 {
                    mem_percent = ((mem_used_bytes as f64 / mem_total_bytes as f64) * 100.0)
                        .clamp(0.0, 100.0) as f32;
                } else {
                    mem_percent = status.dwMemoryLoad as f32;
                }
            }
        }

        let mut battery_percent = None;
        let mut battery_charging = None;
        unsafe {
            let mut power = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut power).is_ok() {
                // BatteryFlag bit 128 = No system battery; BatteryLifePercent 255 = Unknown
                if (power.BatteryFlag & 128) == 0 && power.BatteryLifePercent <= 100 {
                    battery_percent = Some(power.BatteryLifePercent);
                    battery_charging = Some(power.ACLineStatus == 1 || (power.BatteryFlag & 8) != 0);
                }
            }
        }

        SystemSample {
            cpu_percent,
            mem_percent,
            mem_used_bytes,
            mem_total_bytes,
            battery_percent,
            battery_charging,
        }
    }

    #[cfg(not(windows))]
    pub fn sample(&mut self) -> SystemSample {
        SystemSample::default()
    }
}

#[cfg(windows)]
fn ft_to_u64(ft: windows::Win32::Foundation::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}
