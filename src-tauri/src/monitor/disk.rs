#[derive(Debug, Clone, Default)]
pub struct DiskSample {
    pub read_bps: f64,
    pub write_bps: f64,
    pub active_percent: f32,
}

#[cfg(windows)]
pub struct DiskMonitor {
    query: isize,
    read_counter: isize,
    write_counter: isize,
    time_counter: isize,
    initialized: bool,
}

#[cfg(windows)]
impl DiskMonitor {
    pub fn new() -> Self {
        use windows::core::w;
        use windows::Win32::System::Performance::{
            PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW,
        };

        let mut query = 0isize;
        let mut read_counter = 0isize;
        let mut write_counter = 0isize;
        let mut time_counter = 0isize;
        let mut initialized = false;

        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) == 0 {
                let r1 = PdhAddEnglishCounterW(
                    query,
                    w!("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec"),
                    0,
                    &mut read_counter,
                );
                let r2 = PdhAddEnglishCounterW(
                    query,
                    w!("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec"),
                    0,
                    &mut write_counter,
                );
                let r3 = PdhAddEnglishCounterW(
                    query,
                    w!("\\PhysicalDisk(_Total)\\% Disk Time"),
                    0,
                    &mut time_counter,
                );
                if r1 == 0 && r2 == 0 && r3 == 0 {
                    let _ = PdhCollectQueryData(query);
                    initialized = true;
                }
            }
        }

        Self {
            query,
            read_counter,
            write_counter,
            time_counter,
            initialized,
        }
    }

    pub fn sample(&mut self) -> DiskSample {
        if !self.initialized {
            return DiskSample::default();
        }
        use windows::Win32::System::Performance::PdhCollectQueryData;

        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return DiskSample::default();
            }

            let read_bps = read_pdh_double(self.read_counter).max(0.0);
            let write_bps = read_pdh_double(self.write_counter).max(0.0);
            let active_percent = read_pdh_double(self.time_counter).clamp(0.0, 100.0) as f32;

            DiskSample {
                read_bps,
                write_bps,
                active_percent,
            }
        }
    }
}

#[cfg(windows)]
unsafe fn read_pdh_double(counter: isize) -> f64 {
    use windows::Win32::System::Performance::{
        PdhGetFormattedCounterValue, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
    };

    let mut val = PDH_FMT_COUNTERVALUE::default();
    if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut val) == 0 {
        val.Anonymous.doubleValue
    } else {
        0.0
    }
}

#[cfg(windows)]
impl Drop for DiskMonitor {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct DiskMonitor;

#[cfg(not(windows))]
impl DiskMonitor {
    pub fn new() -> Self {
        Self
    }
    pub fn sample(&mut self) -> DiskSample {
        DiskSample::default()
    }
}
