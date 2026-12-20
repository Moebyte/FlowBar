use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuDeviceInfo {
    pub id: String,
    pub name: String,
    pub vendor: String,
}

#[derive(Debug, Clone, Default)]
pub struct GpuTempSample {
    pub gpu_name: String,
    pub gpu_percent: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_mem_used_mb: Option<u64>,
    pub gpu_mem_total_mb: Option<u64>,
    pub cpu_temp_c: Option<f32>,
    pub temp_source: String,
}

// =========================================================================
// 1. Dynamic NVIDIA NVML loader (works WITHOUT admin on NVIDIA GPUs)
// =========================================================================
#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type NvmlReturn = i32;
type NvmlDevice = *mut c_void;

type FnNvmlInit = unsafe extern "C" fn() -> NvmlReturn;
type FnNvmlShutdown = unsafe extern "C" fn() -> NvmlReturn;
type FnNvmlDeviceGetCount = unsafe extern "C" fn(*mut u32) -> NvmlReturn;
type FnNvmlDeviceGetHandleByIndex = unsafe extern "C" fn(u32, *mut NvmlDevice) -> NvmlReturn;
type FnNvmlDeviceGetUtilization =
    unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> NvmlReturn;
type FnNvmlDeviceGetTemperature = unsafe extern "C" fn(NvmlDevice, u32, *mut u32) -> NvmlReturn;
type FnNvmlDeviceGetMemoryInfo = unsafe extern "C" fn(NvmlDevice, *mut NvmlMemory) -> NvmlReturn;
type FnNvmlDeviceGetName = unsafe extern "C" fn(NvmlDevice, *mut u8, u32) -> NvmlReturn;

struct NvmlDeviceEntry {
    id: String,
    handle: NvmlDevice,
    name: String,
}

struct NvmlBackend {
    _lib: libloading::Library,
    devices: Vec<NvmlDeviceEntry>,
    fn_shutdown: FnNvmlShutdown,
    fn_util: FnNvmlDeviceGetUtilization,
    fn_temp: FnNvmlDeviceGetTemperature,
    fn_mem: FnNvmlDeviceGetMemoryInfo,
}

unsafe impl Send for NvmlBackend {}

impl NvmlBackend {
    fn try_load() -> Option<Self> {
        unsafe {
            let lib = libloading::Library::new("nvml.dll")
                .or_else(|_| libloading::Library::new(r"C:\Windows\System32\nvml.dll"))
                .ok()?;

            let fn_init: FnNvmlInit = *lib.get(b"nvmlInit_v2\0").ok()?;
            let fn_shutdown: FnNvmlShutdown = *lib.get(b"nvmlShutdown\0").ok()?;
            let fn_count: FnNvmlDeviceGetCount = *lib.get(b"nvmlDeviceGetCount_v2\0").ok()?;
            let fn_handle: FnNvmlDeviceGetHandleByIndex =
                *lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let fn_util: FnNvmlDeviceGetUtilization =
                *lib.get(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let fn_temp: FnNvmlDeviceGetTemperature =
                *lib.get(b"nvmlDeviceGetTemperature\0").ok()?;
            let fn_mem: FnNvmlDeviceGetMemoryInfo =
                *lib.get(b"nvmlDeviceGetMemoryInfo\0").ok()?;
            let fn_name: Option<FnNvmlDeviceGetName> =
                lib.get(b"nvmlDeviceGetName\0").ok().map(|s| *s);

            if fn_init() != 0 {
                return None;
            }

            let mut count = 0u32;
            if fn_count(&mut count) != 0 || count == 0 {
                let _ = fn_shutdown();
                return None;
            }

            let mut devices = Vec::new();
            for idx in 0..count.min(16) {
                let mut device: NvmlDevice = std::ptr::null_mut();
                if fn_handle(idx, &mut device) != 0 || device.is_null() {
                    continue;
                }
                let mut gpu_name = format!("NVIDIA GPU #{idx}");
                if let Some(f) = fn_name {
                    let mut buf = [0u8; 96];
                    if f(device, buf.as_mut_ptr(), buf.len() as u32) == 0 {
                        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                        if let Ok(s) = std::str::from_utf8(&buf[..end]) {
                            if !s.trim().is_empty() {
                                gpu_name = s.trim().to_string();
                            }
                        }
                    }
                }
                devices.push(NvmlDeviceEntry {
                    id: format!("nvml:{idx}"),
                    handle: device,
                    name: gpu_name,
                });
            }

            if devices.is_empty() {
                let _ = fn_shutdown();
                return None;
            }

            Some(Self {
                _lib: lib,
                devices,
                fn_shutdown,
                fn_util,
                fn_temp,
                fn_mem,
            })
        }
    }

    fn device_infos(&self) -> Vec<GpuDeviceInfo> {
        self.devices
            .iter()
            .map(|d| GpuDeviceInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                vendor: "NVIDIA".to_string(),
            })
            .collect()
    }

    fn sample_handle(&self, handle: NvmlDevice) -> (Option<f32>, Option<f32>, Option<u64>, Option<u64>) {
        unsafe {
            let mut util = NvmlUtilization::default();
            let gpu_pct = if (self.fn_util)(handle, &mut util) == 0 {
                Some((util.gpu as f32).clamp(0.0, 100.0))
            } else {
                None
            };

            let mut temp = 0u32;
            let gpu_temp = if (self.fn_temp)(handle, 0, &mut temp) == 0 {
                Some(temp as f32)
            } else {
                None
            };

            let mut mem = NvmlMemory::default();
            let (mem_used, mem_total) = if (self.fn_mem)(handle, &mut mem) == 0 {
                (Some(mem.used / (1024 * 1024)), Some(mem.total / (1024 * 1024)))
            } else {
                (None, None)
            };

            (gpu_pct, gpu_temp, mem_used, mem_total)
        }
    }

    fn sample(
        &self,
        selected_id: Option<&str>,
    ) -> Option<(String, Option<f32>, Option<f32>, Option<u64>, Option<u64>)> {
        if let Some(id) = selected_id {
            let dev = self.devices.iter().find(|d| d.id == id)?;
            let (pct, temp, mu, mt) = self.sample_handle(dev.handle);
            return Some((dev.name.clone(), pct, temp, mu, mt));
        }

        // Auto mode: pick the NVIDIA GPU with highest active utilization (fallback to index 0)
        let mut best: Option<(String, Option<f32>, Option<f32>, Option<u64>, Option<u64>)> = None;
        for dev in &self.devices {
            let (pct, temp, mu, mt) = self.sample_handle(dev.handle);
            let replace = match &best {
                None => true,
                Some((_, best_pct, _, _, _)) => pct.unwrap_or(-1.0) > best_pct.unwrap_or(-1.0),
            };
            if replace {
                best = Some((dev.name.clone(), pct, temp, mu, mt));
            }
        }
        best
    }
}

impl Drop for NvmlBackend {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.fn_shutdown)();
        }
    }
}

// =========================================================================
// 2. Dynamic AMD ADL2 loader (`atiadlxx.dll`, works WITHOUT admin on AMD GPUs)
//    Supports RDNA1-4 & Ryzen APUs (PMLog), Polaris/Vega (OverdriveN), and
//    legacy GCN Radeon GPUs (Overdrive5).
// =========================================================================
extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

unsafe extern "system" fn adl_malloc_callback(size: i32) -> *mut c_void {
    if size <= 0 {
        std::ptr::null_mut()
    } else {
        malloc(size as usize)
    }
}

type AdlContextHandle = *mut c_void;
type AdlMainMallocCallback = unsafe extern "system" fn(i32) -> *mut c_void;

#[repr(C)]
#[derive(Clone)]
struct AdlAdapterInfo {
    i_size: i32,
    i_adapter_index: i32,
    str_udid: [u8; 256],
    i_bus_number: i32,
    i_device_number: i32,
    i_function_number: i32,
    i_vendor_id: i32,
    str_adapter_name: [u8; 256],
    str_display_name: [u8; 256],
    i_present: i32,
    i_exist: i32,
    str_driver_path: [u8; 256],
    str_driver_path_ext: [u8; 256],
    str_pnp_string: [u8; 256],
    i_os_display_index: i32,
}

impl Default for AdlAdapterInfo {
    fn default() -> Self {
        Self {
            i_size: std::mem::size_of::<Self>() as i32,
            i_adapter_index: 0,
            str_udid: [0; 256],
            i_bus_number: 0,
            i_device_number: 0,
            i_function_number: 0,
            i_vendor_id: 0,
            str_adapter_name: [0; 256],
            str_display_name: [0; 256],
            i_present: 0,
            i_exist: 0,
            str_driver_path: [0; 256],
            str_driver_path_ext: [0; 256],
            str_pnp_string: [0; 256],
            i_os_display_index: 0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct AdlSingleSensorData {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct AdlPmLogDataOutput {
    size: i32,
    sensors: [AdlSingleSensorData; 256],
}

impl Default for AdlPmLogDataOutput {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as i32,
            sensors: [AdlSingleSensorData::default(); 256],
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct AdlODNPerformanceStatus {
    i_core_clock: i32,
    i_memory_clock: i32,
    i_dcef_clock: i32,
    i_gfx_clock: i32,
    i_uvd_clock: i32,
    i_vce_clock: i32,
    i_gpu_activity_percent: i32,
    i_current_core_performance_level: i32,
    i_current_memory_performance_level: i32,
    i_current_dcef_performance_level: i32,
    i_current_gfx_performance_level: i32,
    i_uvd_performance_level: i32,
    i_vce_performance_level: i32,
    i_current_bus_speed: i32,
    i_current_bus_lanes: i32,
    i_maximum_bus_lanes: i32,
    i_vdsc_voltage: i32,
    i_mvdd_voltage: i32,
}

#[repr(C)]
#[derive(Default)]
struct AdlTemperature {
    i_size: i32,
    i_temperature: i32,
}

#[repr(C)]
#[derive(Default)]
struct AdlPmActivity {
    i_size: i32,
    i_engine_clock: i32,
    i_memory_clock: i32,
    i_vddc: i32,
    i_activity_percent: i32,
    i_current_performance_level: i32,
    i_current_bus_speed: i32,
    i_current_bus_lanes: i32,
    i_maximum_bus_lanes: i32,
    i_reserved: i32,
}

type FnAdl2Create =
    unsafe extern "system" fn(AdlMainMallocCallback, i32, *mut AdlContextHandle) -> i32;
type FnAdl2Destroy = unsafe extern "system" fn(AdlContextHandle) -> i32;
type FnAdl2NumAdapters = unsafe extern "system" fn(AdlContextHandle, *mut i32) -> i32;
type FnAdl2AdapterInfo =
    unsafe extern "system" fn(AdlContextHandle, *mut AdlAdapterInfo, i32) -> i32;
type FnAdl2PmLog =
    unsafe extern "system" fn(AdlContextHandle, i32, *mut AdlPmLogDataOutput) -> i32;
type FnAdl2OdnTemp = unsafe extern "system" fn(AdlContextHandle, i32, i32, *mut i32) -> i32;
type FnAdl2OdnPerf =
    unsafe extern "system" fn(AdlContextHandle, i32, *mut AdlODNPerformanceStatus) -> i32;
type FnAdl2Od5Temp =
    unsafe extern "system" fn(AdlContextHandle, i32, i32, *mut AdlTemperature) -> i32;
type FnAdl2Od5Activity =
    unsafe extern "system" fn(AdlContextHandle, i32, *mut AdlPmActivity) -> i32;

struct AmdAdapterEntry {
    id: String,
    adapter_index: i32,
    name: String,
    has_sensors: bool,
}

struct AmdAdlBackend {
    _lib: libloading::Library,
    context: AdlContextHandle,
    adapters: Vec<AmdAdapterEntry>,
    fn_destroy: FnAdl2Destroy,
    fn_pmlog: Option<FnAdl2PmLog>,
    fn_odn_temp: Option<FnAdl2OdnTemp>,
    fn_odn_perf: Option<FnAdl2OdnPerf>,
    fn_od5_temp: Option<FnAdl2Od5Temp>,
    fn_od5_activity: Option<FnAdl2Od5Activity>,
}

unsafe impl Send for AmdAdlBackend {}

impl AmdAdlBackend {
    fn try_load() -> Option<Self> {
        unsafe {
            let lib = libloading::Library::new("atiadlxx.dll")
                .or_else(|_| libloading::Library::new(r"C:\Windows\System32\atiadlxx.dll"))
                .ok()?;

            let fn_create: FnAdl2Create = *lib.get(b"ADL2_Main_Control_Create\0").ok()?;
            let fn_destroy: FnAdl2Destroy = *lib.get(b"ADL2_Main_Control_Destroy\0").ok()?;
            let fn_num: FnAdl2NumAdapters =
                *lib.get(b"ADL2_Adapter_NumberOfAdapters_Get\0").ok()?;
            let fn_info: FnAdl2AdapterInfo =
                *lib.get(b"ADL2_Adapter_AdapterInfo_Get\0").ok()?;

            let fn_pmlog: Option<FnAdl2PmLog> =
                lib.get(b"ADL2_New_QueryPMLogData_Get\0").ok().map(|s| *s);
            let fn_odn_temp: Option<FnAdl2OdnTemp> =
                lib.get(b"ADL2_OverdriveN_Temperature_Get\0").ok().map(|s| *s);
            let fn_odn_perf: Option<FnAdl2OdnPerf> = lib
                .get(b"ADL2_OverdriveN_PerformanceStatus_Get\0")
                .ok()
                .map(|s| *s);
            let fn_od5_temp: Option<FnAdl2Od5Temp> =
                lib.get(b"ADL2_Overdrive5_Temperature_Get\0").ok().map(|s| *s);
            let fn_od5_activity: Option<FnAdl2Od5Activity> = lib
                .get(b"ADL2_Overdrive5_CurrentActivity_Get\0")
                .ok()
                .map(|s| *s);

            let mut context: AdlContextHandle = std::ptr::null_mut();
            if fn_create(adl_malloc_callback, 1, &mut context) != 0 || context.is_null() {
                return None;
            }

            let mut count = 0i32;
            if fn_num(context, &mut count) != 0 || count <= 0 || count > 64 {
                let _ = fn_destroy(context);
                return None;
            }

            let mut infos = vec![AdlAdapterInfo::default(); count as usize];
            let total_bytes = (infos.len() * std::mem::size_of::<AdlAdapterInfo>()) as i32;
            if fn_info(context, infos.as_mut_ptr(), total_bytes) != 0 {
                let _ = fn_destroy(context);
                return None;
            }

            // Deduplicate physical AMD adapters by PCI (bus, device, function)
            let mut seen_pci: Vec<(i32, i32, i32)> = Vec::new();
            let mut adapters: Vec<AmdAdapterEntry> = Vec::new();
            for info in &infos {
                if info.i_present == 0 && info.i_exist == 0 {
                    continue;
                }
                let pci_key = (info.i_bus_number, info.i_device_number, info.i_function_number);
                if seen_pci.contains(&pci_key) {
                    continue;
                }
                seen_pci.push(pci_key);

                let idx = info.i_adapter_index;
                let end = info
                    .str_adapter_name
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(info.str_adapter_name.len());
                let name = std::str::from_utf8(&info.str_adapter_name[..end])
                    .unwrap_or("AMD Radeon GPU")
                    .trim()
                    .to_string();
                let name = if name.is_empty() {
                    "AMD Radeon GPU".to_string()
                } else {
                    name
                };

                let probe = Self::probe_sensors(
                    context,
                    idx,
                    fn_pmlog,
                    fn_odn_temp,
                    fn_odn_perf,
                    fn_od5_temp,
                    fn_od5_activity,
                );
                adapters.push(AmdAdapterEntry {
                    id: format!("adl:{idx}"),
                    adapter_index: idx,
                    name,
                    has_sensors: probe.0.is_some() || probe.1.is_some(),
                });
            }

            if adapters.is_empty() {
                let _ = fn_destroy(context);
                return None;
            }

            Some(Self {
                _lib: lib,
                context,
                adapters,
                fn_destroy,
                fn_pmlog,
                fn_odn_temp,
                fn_odn_perf,
                fn_od5_temp,
                fn_od5_activity,
            })
        }
    }

    unsafe fn probe_sensors(
        context: AdlContextHandle,
        adapter_index: i32,
        fn_pmlog: Option<FnAdl2PmLog>,
        fn_odn_temp: Option<FnAdl2OdnTemp>,
        fn_odn_perf: Option<FnAdl2OdnPerf>,
        fn_od5_temp: Option<FnAdl2Od5Temp>,
        fn_od5_activity: Option<FnAdl2Od5Activity>,
    ) -> (Option<f32>, Option<f32>) {
        let mut gpu_pct: Option<f32> = None;
        let mut gpu_temp: Option<f32> = None;

        // 1. Modern RDNA / Ryzen APU PMLog API
        if let Some(f) = fn_pmlog {
            let mut out = AdlPmLogDataOutput::default();
            if f(context, adapter_index, &mut out) == 0 {
                // ADL_PMLOG_TEMPERATURE_EDGE = 4, ADL_PMLOG_TEMPERATURE_HOTSPOT = 5
                if out.sensors[4].supported != 0 {
                    gpu_temp = normalize_amd_temp(out.sensors[4].value);
                } else if out.sensors[5].supported != 0 {
                    gpu_temp = normalize_amd_temp(out.sensors[5].value);
                }
                // ADL_PMLOG_INFO_ACTIVITY_GFX = 19
                if out.sensors[19].supported != 0 {
                    let v = out.sensors[19].value;
                    if (0..=100).contains(&v) {
                        gpu_pct = Some(v as f32);
                    }
                }
            }
        }

        // 2. OverdriveN (RX 400/500, Vega, RX 5000+)
        if gpu_temp.is_none() {
            if let Some(f) = fn_odn_temp {
                let mut raw_temp = 0i32;
                // 1 = EDGE temperature
                if f(context, adapter_index, 1, &mut raw_temp) == 0 {
                    gpu_temp = normalize_amd_temp(raw_temp);
                }
            }
        }
        if gpu_pct.is_none() {
            if let Some(f) = fn_odn_perf {
                let mut perf = AdlODNPerformanceStatus::default();
                if f(context, adapter_index, &mut perf) == 0
                    && (0..=100).contains(&perf.i_gpu_activity_percent)
                {
                    gpu_pct = Some(perf.i_gpu_activity_percent as f32);
                }
            }
        }

        // 3. Legacy Overdrive5 (older GCN Radeon GPUs on low-spec/older PCs)
        if gpu_temp.is_none() {
            if let Some(f) = fn_od5_temp {
                let mut t = AdlTemperature {
                    i_size: std::mem::size_of::<AdlTemperature>() as i32,
                    i_temperature: 0,
                };
                if f(context, adapter_index, 0, &mut t) == 0 {
                    gpu_temp = normalize_amd_temp(t.i_temperature);
                }
            }
        }
        if gpu_pct.is_none() {
            if let Some(f) = fn_od5_activity {
                let mut act = AdlPmActivity {
                    i_size: std::mem::size_of::<AdlPmActivity>() as i32,
                    ..Default::default()
                };
                if f(context, adapter_index, &mut act) == 0
                    && (0..=100).contains(&act.i_activity_percent)
                {
                    gpu_pct = Some(act.i_activity_percent as f32);
                }
            }
        }

        (gpu_pct, gpu_temp)
    }

    fn device_infos(&self) -> Vec<GpuDeviceInfo> {
        self.adapters
            .iter()
            .map(|a| GpuDeviceInfo {
                id: a.id.clone(),
                name: a.name.clone(),
                vendor: "AMD".to_string(),
            })
            .collect()
    }

    fn sample(&self, selected_id: Option<&str>) -> Option<(String, Option<f32>, Option<f32>)> {
        let target = if let Some(id) = selected_id {
            self.adapters.iter().find(|a| a.id == id)?
        } else {
            self.adapters
                .iter()
                .find(|a| a.has_sensors)
                .or_else(|| self.adapters.first())?
        };
        let (pct, temp) = unsafe {
            Self::probe_sensors(
                self.context,
                target.adapter_index,
                self.fn_pmlog,
                self.fn_odn_temp,
                self.fn_odn_perf,
                self.fn_od5_temp,
                self.fn_od5_activity,
            )
        };
        Some((target.name.clone(), pct, temp))
    }
}

impl Drop for AmdAdlBackend {
    fn drop(&mut self) {
        if !self.context.is_null() {
            unsafe {
                let _ = (self.fn_destroy)(self.context);
            }
        }
    }
}

fn normalize_amd_temp(raw: i32) -> Option<f32> {
    if raw <= 0 {
        return None;
    }
    let c = if raw > 1000 {
        raw as f32 / 1000.0
    } else {
        raw as f32
    };
    if (1.0..150.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

// =========================================================================
// 3. PDH GPU Engine fallback (works for Intel iGPU/Arc, AMD, NVIDIA)
// =========================================================================
#[cfg(windows)]
struct PdhGpuFallback {
    query: isize,
    counter: isize,
    initialized: bool,
    buffer: Vec<u8>,
}

#[cfg(windows)]
impl PdhGpuFallback {
    fn new() -> Self {
        use windows::core::w;
        use windows::Win32::System::Performance::{
            PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW,
        };

        let mut query = 0isize;
        let mut counter = 0isize;
        let mut initialized = false;
        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) == 0 {
                if PdhAddEnglishCounterW(
                    query,
                    w!("\\GPU Engine(*)\\Utilization Percentage"),
                    0,
                    &mut counter,
                ) == 0
                {
                    let _ = PdhCollectQueryData(query);
                    initialized = true;
                }
            }
        }
        Self {
            query,
            counter,
            initialized,
            buffer: Vec::new(),
        }
    }

    fn sample(&mut self) -> Option<f32> {
        if !self.initialized {
            return None;
        }
        use windows::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE,
        };

        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut buf_size = 0u32;
            let mut item_count = 0u32;
            let _ = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                None,
            );
            if buf_size == 0 || item_count == 0 {
                return Some(0.0);
            }

            let needed = buf_size as usize;
            if self.buffer.len() < needed {
                self.buffer.resize(needed, 0);
            }
            let items_ptr = self.buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                Some(items_ptr),
            ) != 0
            {
                return None;
            }

            let items = std::slice::from_raw_parts(items_ptr, item_count as usize);
            let mut total_3d = 0.0f64;
            let mut total_any = 0.0f64;
            for item in items {
                let v = item.FmtValue.Anonymous.doubleValue;
                if v.is_finite() && v > 0.0 {
                    let name = if !item.szName.is_null() {
                        item.szName.to_string().unwrap_or_default()
                    } else {
                        String::new()
                    };
                    if name.contains("engtype_3D") {
                        total_3d += v;
                    }
                    total_any += v;
                }
            }
            let pct = if total_3d > 0.0 { total_3d } else { total_any };
            Some(pct.clamp(0.0, 100.0) as f32)
        }
    }
}

#[cfg(windows)]
impl Drop for PdhGpuFallback {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
            }
        }
    }
}

// =========================================================================
// 4. Optional LibreHardwareMonitor HTTP JSON parser (user-configurable URL)
// =========================================================================
fn fetch_lhm_temps(url: &str) -> (Option<f32>, Option<f32>) {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    let url = url.trim();
    if url.is_empty() {
        return (None, None);
    }
    let agent = AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_millis(300))
            .build()
    });
    let resp = match agent.get(url).call() {
        Ok(r) => r,
        Err(_) => return (None, None),
    };
    let text = match resp.into_string() {
        Ok(t) => t,
        Err(_) => return (None, None),
    };
    let json: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return (None, None),
    };

    let mut cpu_temp: Option<f32> = None;
    let mut gpu_temp: Option<f32> = None;
    walk_lhm_node(&json, "", &mut cpu_temp, &mut gpu_temp);
    (cpu_temp, gpu_temp)
}

fn walk_lhm_node(
    node: &serde_json::Value,
    parent_ctx: &str,
    cpu_temp: &mut Option<f32>,
    gpu_temp: &mut Option<f32>,
) {
    let text = node.get("Text").and_then(|v| v.as_str()).unwrap_or("");
    let val_str = node.get("Value").and_then(|v| v.as_str()).unwrap_or("");
    let ctx = format!("{parent_ctx} {text}").to_lowercase();

    if val_str.contains("°C") {
        if let Some(temp) = parse_celsius(val_str) {
            if cpu_temp.is_none()
                && (ctx.contains("cpu package")
                    || ctx.contains("core (tctl/tdie)")
                    || (ctx.contains("cpu") && ctx.contains("package"))
                    || (ctx.contains("amd ryzen") && ctx.contains("temperature"))
                    || (ctx.contains("intel core") && ctx.contains("core average")))
            {
                *cpu_temp = Some(temp);
            } else if gpu_temp.is_none()
                && (ctx.contains("gpu core")
                    || (ctx.contains("gpu") && ctx.contains("edge"))
                    || (ctx.contains("gpu") && ctx.contains("hot spot")))
            {
                *gpu_temp = Some(temp);
            }
        }
    }

    if let Some(children) = node.get("Children").and_then(|v| v.as_array()) {
        for child in children {
            walk_lhm_node(child, &ctx, cpu_temp, gpu_temp);
        }
    }
}

fn parse_celsius(s: &str) -> Option<f32> {
    let cleaned = s.replace("°C", "").replace(',', ".").trim().to_string();
    cleaned.parse::<f32>().ok().filter(|&v| v > 0.0 && v < 150.0)
}

// =========================================================================
// 5. Unified GpuTempMonitor (NVIDIA NVML -> AMD ADL -> Windows PDH + LHM)
// =========================================================================
pub struct GpuTempMonitor {
    nvml: Option<NvmlBackend>,
    amd_adl: Option<AmdAdlBackend>,
    #[cfg(windows)]
    pdh_gpu: Option<PdhGpuFallback>,
    #[cfg(windows)]
    pdh_tried: bool,
    last_lhm_poll: Option<Instant>,
    cached_lhm: (Option<f32>, Option<f32>),
}

impl GpuTempMonitor {
    pub fn new() -> Self {
        let nvml = NvmlBackend::try_load();
        let amd_adl = AmdAdlBackend::try_load();

        Self {
            nvml,
            amd_adl,
            #[cfg(windows)]
            pdh_gpu: None,
            #[cfg(windows)]
            pdh_tried: false,
            last_lhm_poll: None,
            cached_lhm: (None, None),
        }
    }

    pub fn available_gpus(&self) -> Vec<GpuDeviceInfo> {
        let mut out = Vec::new();
        if let Some(ref nv) = self.nvml {
            out.extend(nv.device_infos());
        }
        if let Some(ref amd) = self.amd_adl {
            out.extend(amd.device_infos());
        }
        out
    }

    #[cfg(windows)]
    fn sample_pdh_lazy(&mut self) -> Option<f32> {
        if !self.pdh_tried {
            self.pdh_tried = true;
            self.pdh_gpu = Some(PdhGpuFallback::new());
        }
        self.pdh_gpu.as_mut().and_then(|p| p.sample())
    }

    pub fn sample(&mut self, lhm_url: &str, selected_gpu: Option<&str>) -> GpuTempSample {
        let mut out = GpuTempSample::default();
        let mut sources: Vec<&str> = Vec::new();

        let explicit_amd = selected_gpu.map(|s| s.starts_with("adl:")).unwrap_or(false);
        let explicit_nv = selected_gpu.map(|s| s.starts_with("nvml:")).unwrap_or(false);

        let mut sampled_nv = false;
        if !explicit_amd {
            if let Some(ref nv) = self.nvml {
                let nv_sel = if explicit_nv { selected_gpu } else { None };
                if let Some((name, pct, temp, mem_u, mem_t)) = nv.sample(nv_sel) {
                    out.gpu_name = name;
                    out.gpu_percent = pct;
                    out.gpu_temp_c = temp;
                    out.gpu_mem_used_mb = mem_u;
                    out.gpu_mem_total_mb = mem_t;
                    if temp.is_some() {
                        sources.push("NVIDIA NVML");
                    }
                    sampled_nv = true;
                }
            }
        }

        if !sampled_nv {
            if let Some(ref amd) = self.amd_adl {
                let amd_sel = if explicit_amd { selected_gpu } else { None };
                if let Some((name, pct, temp)) = amd.sample(amd_sel) {
                    out.gpu_name = name;
                    out.gpu_percent = pct;
                    out.gpu_temp_c = temp;
                    if temp.is_some() {
                        sources.push("AMD ADL");
                    }
                    #[cfg(windows)]
                    if out.gpu_percent.is_none() {
                        out.gpu_percent = self.sample_pdh_lazy();
                    }
                }
            } else {
                #[cfg(windows)]
                {
                    out.gpu_name = "系统 GPU (PDH)".to_string();
                    out.gpu_percent = self.sample_pdh_lazy();
                }
            }
        }

        if !lhm_url.trim().is_empty() {
            let should_poll = self
                .last_lhm_poll
                .map(|t| t.elapsed() >= Duration::from_secs(2))
                .unwrap_or(true);
            if should_poll {
                self.cached_lhm = fetch_lhm_temps(lhm_url);
                self.last_lhm_poll = Some(Instant::now());
            }
            if let Some(ct) = self.cached_lhm.0 {
                out.cpu_temp_c = Some(ct);
                sources.push("LHM");
            }
            if out.gpu_temp_c.is_none() {
                if let Some(gt) = self.cached_lhm.1 {
                    out.gpu_temp_c = Some(gt);
                    if !sources.contains(&"LHM") {
                        sources.push("LHM");
                    }
                }
            }
        }

        out.temp_source = if sources.is_empty() {
            "无驱动模式 (支持 NVIDIA NVML / AMD ADL 或外部 LHM)".to_string()
        } else {
            sources.join(" + ")
        };

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_amd_temp() {
        assert_eq!(normalize_amd_temp(54000), Some(54.0));
        assert_eq!(normalize_amd_temp(62), Some(62.0));
        assert_eq!(normalize_amd_temp(0), None);
        assert_eq!(normalize_amd_temp(-5), None);
        assert_eq!(normalize_amd_temp(250), None);
    }
}
