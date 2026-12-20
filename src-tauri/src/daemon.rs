//! Pure-Win32 ultra-lightweight background daemon (zero Tauri, zero Tokio, zero WebView2).
//! Spawns `flowbar.exe --ui` on demand whenever the user opens the dashboard; closing the
//! dashboard exits `--ui` immediately so 100% of WebView2 RAM is reclaimed by the OS.

use crate::autostart;
use crate::config::AppConfig;
use crate::import_tm::apply_traffic_monitor_ini;
use crate::ipc::{
    generate_session_token, spawn_ipc_server, IpcCommand, RuntimeInfo, StateSnapshot, UiAction,
};
use crate::monitor::gpu_temp::GpuDeviceInfo;
use crate::monitor::network::NetworkAdapterInfo;
use crate::monitor::{CollectNeeds, MetricsCollector, SystemMetrics};
use crate::single_instance;
use crate::storage::traffic::TrafficStore;
use crate::taskbar::{run_taskbar_and_tray_loop, TaskbarCallbacks, TaskbarNotifier};
use parking_lot::{Mutex, RwLock};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct UiProcessManager {
    ipc_port: u16,
    ipc_token: String,
    child: Mutex<Option<Child>>,
}

impl UiProcessManager {
    fn new(ipc_port: u16, ipc_token: String) -> Self {
        Self {
            ipc_port,
            ipc_token,
            child: Mutex::new(None),
        }
    }

    fn open_or_focus(&self) {
        let mut slot = self.child.lock();
        if let Some(ref mut ch) = *slot {
            match ch.try_wait() {
                Ok(None) => {
                    // Already running: bring existing dashboard window to foreground
                    focus_ui_window();
                    return;
                }
                _ => {
                    *slot = None;
                }
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Ok(child) = Command::new(exe)
                .arg("--ui")
                .arg("--ipc-port")
                .arg(self.ipc_port.to_string())
                .arg("--ipc-token")
                .arg(&self.ipc_token)
                .spawn()
            {
                *slot = Some(child);
            }
        }
    }

    fn terminate(&self) {
        let mut slot = self.child.lock();
        if let Some(ref mut ch) = *slot {
            let _ = ch.kill();
            let _ = ch.wait();
        }
        *slot = None;
    }
}

#[cfg(windows)]
fn focus_ui_window() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    unsafe {
        if let Ok(hwnd) = FindWindowW(None, w!("FlowBar - 系统与网络监控")) {
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

#[cfg(not(windows))]
fn focus_ui_window() {}

#[cfg(windows)]
fn enable_per_monitor_dpi() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[cfg(not(windows))]
fn enable_per_monitor_dpi() {}

#[cfg(windows)]
fn trim_working_set() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
fn trim_working_set() {}

pub fn run_daemon() {
    enable_per_monitor_dpi();

    let Some(_instance_guard) = single_instance::acquire_or_signal_existing() else {
        return;
    };

    // Heal stale portable autostart registry path if user moved the portable folder
    autostart::sync_path_if_enabled();

    let mut initial_config = AppConfig::load();
    initial_config.general.auto_start = autostart::is_enabled();

    let start_minimized_arg = std::env::args().any(|a| a == "--minimized");
    let should_hide_on_start = start_minimized_arg || initial_config.general.start_minimized;

    let config_arc = Arc::new(RwLock::new(initial_config));
    let metrics_arc = Arc::new(RwLock::new(SystemMetrics::default()));
    let adapters_arc = Arc::new(RwLock::new(Vec::<NetworkAdapterInfo>::new()));
    let gpus_arc = Arc::new(RwLock::new(Vec::<GpuDeviceInfo>::new()));
    let traffic_arc = Arc::new(Mutex::new(TrafficStore::load()));
    let ui_active_until = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(10)));
    let pending_ui_action = Arc::new(Mutex::new(Option::<UiAction>::None));
    let notifier = TaskbarNotifier::new();

    // Start local loopback JSON-RPC server for the ephemeral --ui process
    let session_token = generate_session_token();
    let ipc_port = {
        let cfg_r = config_arc.clone();
        let met_r = metrics_arc.clone();
        let adp_r = adapters_arc.clone();
        let gpu_r = gpus_arc.clone();
        let trf_r = traffic_arc.clone();
        let ntf_r = notifier.clone();
        let ui_ts = ui_active_until.clone();
        let ui_act = pending_ui_action.clone();

        spawn_ipc_server(session_token.clone(), move |cmd| {
            // Mark UI active so background collector enables full metrics while dashboard is open
            *ui_ts.lock() = Instant::now() + Duration::from_secs(4);
            match cmd {
            IpcCommand::GetState => {
                let snap = StateSnapshot {
                    config: cfg_r.read().clone(),
                    metrics: met_r.read().clone(),
                    adapters: adp_r.read().clone(),
                };
                serde_json::to_value(snap).map_err(|e| e.to_string())
            }
            IpcCommand::GetMetrics => {
                serde_json::to_value(met_r.read().clone()).map_err(|e| e.to_string())
            }
            IpcCommand::GetConfig => {
                serde_json::to_value(cfg_r.read().clone()).map_err(|e| e.to_string())
            }
            IpcCommand::UpdateConfig(mut new_cfg) => {
                new_cfg.sanitize();
                let prev_auto = cfg_r.read().general.auto_start;
                if new_cfg.general.auto_start != prev_auto {
                    autostart::set_enabled(new_cfg.general.auto_start)?;
                }
                new_cfg.save()?;
                *cfg_r.write() = new_cfg.clone();
                ntf_r.notify_config_changed();
                serde_json::to_value(new_cfg).map_err(|e| e.to_string())
            }
            IpcCommand::ResetConfig => {
                let mut def = AppConfig::default();
                def.general.auto_start = autostart::is_enabled();
                def.save()?;
                *cfg_r.write() = def.clone();
                ntf_r.notify_config_changed();
                serde_json::to_value(def).map_err(|e| e.to_string())
            }
            IpcCommand::ImportTrafficMonitorIni(ini_text) => {
                let cur = cfg_r.read().clone();
                let imported = apply_traffic_monitor_ini(&cur, &ini_text)?;
                imported.save()?;
                *cfg_r.write() = imported.clone();
                ntf_r.notify_config_changed();
                serde_json::to_value(imported).map_err(|e| e.to_string())
            }
            IpcCommand::ImportConfigToml(toml_text) => {
                let mut imported: AppConfig =
                    toml::from_str(&toml_text).map_err(|e| format!("TOML 配置解析失败: {e}"))?;
                imported.sanitize();
                let prev_auto = cfg_r.read().general.auto_start;
                if imported.general.auto_start != prev_auto {
                    let _ = autostart::set_enabled(imported.general.auto_start);
                }
                imported.general.auto_start = autostart::is_enabled();
                imported.save()?;
                *cfg_r.write() = imported.clone();
                ntf_r.notify_config_changed();
                serde_json::to_value(imported).map_err(|e| e.to_string())
            }
            IpcCommand::ExportConfigToml => {
                let cur = cfg_r.read().clone();
                let content = toml::to_string_pretty(&cur).map_err(|e| e.to_string())?;
                serde_json::to_value(content).map_err(|e| e.to_string())
            }
            IpcCommand::GetAdapters => {
                serde_json::to_value(adp_r.read().clone()).map_err(|e| e.to_string())
            }
            IpcCommand::GetGpus => {
                serde_json::to_value(gpu_r.read().clone()).map_err(|e| e.to_string())
            }
            IpcCommand::GetTrafficSummary(days) => {
                let summary = trf_r.lock().summary(days);
                serde_json::to_value(summary).map_err(|e| e.to_string())
            }
            IpcCommand::ClearTrafficHistory => {
                let mut store = trf_r.lock();
                store.clear()?;
                serde_json::to_value(store.summary(30)).map_err(|e| e.to_string())
            }
            IpcCommand::GetRuntimeInfo => {
                let info = RuntimeInfo {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    config_path: AppConfig::config_path().to_string_lossy().to_string(),
                    is_portable: AppConfig::is_portable_mode(),
                    daemon_pid: std::process::id(),
                };
                serde_json::to_value(info).map_err(|e| e.to_string())
            }
            IpcCommand::TakeUiAction => {
                let action = ui_act.lock().take();
                serde_json::to_value(action).map_err(|e| e.to_string())
            }
            IpcCommand::QuitDaemon => {
                let _ = trf_r.lock().save_now();
                ntf_r.notify_quit();
                // Watchdog ensures daemon always exits even if the Win32 loop is busy
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(1500));
                    std::process::exit(0);
                });
                serde_json::to_value(true).map_err(|e| e.to_string())
            }
        }
        })
        .unwrap_or(0)
    };

    let ui_mgr = Arc::new(UiProcessManager::new(ipc_port, session_token));

    // Spawn lightweight background metrics sampler thread
    {
        let cfg_s = config_arc.clone();
        let met_s = metrics_arc.clone();
        let adp_s = adapters_arc.clone();
        let gpu_s = gpus_arc.clone();
        let trf_s = traffic_arc.clone();
        let ntf_s = notifier.clone();
        let ui_ts = ui_active_until.clone();

        let _ = std::thread::Builder::new()
            .name("flowbar-sampler".to_string())
            .spawn(move || {
                let mut collector = MetricsCollector::new();
                let mut last_flush = Instant::now();
                let mut ticks: u64 = 0;
                let mut was_ui_open = false;

                loop {
                    let ui_open = Instant::now() < *ui_ts.lock();
                    let (interval_ms, selected_if, selected_gpu, lhm_url, hide_fs, needs) = {
                        let c = cfg_s.read();
                        (
                            c.general.refresh_interval_ms,
                            c.general.selected_interface.clone(),
                            c.general.selected_gpu.clone(),
                            c.general.lhm_url.clone(),
                            c.general.hide_in_fullscreen,
                            CollectNeeds {
                                need_disk: ui_open || c.taskbar.show_disk,
                                need_gpu_temp: ui_open || c.taskbar.show_gpu || c.taskbar.show_temp,
                            },
                        )
                    };

                    // When fullscreen game/video is active and dashboard is closed, pause heavy
                    // GPU/Disk polling while keeping lightweight network traffic accounting active.
                    let paused_fs = hide_fs
                        && !ui_open
                        && crate::taskbar::layout::is_fullscreen_app_active();
                    let effective_needs = if paused_fs {
                        CollectNeeds::default()
                    } else {
                        needs
                    };

                    let (mut sample, adapters, gpus, d_up, d_down) = collector.collect(
                        selected_if.as_deref(),
                        selected_gpu.as_deref(),
                        &lhm_url,
                        effective_needs,
                    );

                    {
                        let mut store = trf_s.lock();
                        store.record_delta(d_up, d_down);
                        let (today_up, today_down) = store.today_totals();
                        sample.today_upload_bytes = today_up;
                        sample.today_download_bytes = today_down;

                        if last_flush.elapsed() >= Duration::from_secs(30) {
                            let _ = store.flush_if_dirty();
                            last_flush = Instant::now();
                        }
                    }

                    *met_s.write() = sample;
                    *adp_s.write() = adapters;
                    if !gpus.is_empty() {
                        *gpu_s.write() = gpus;
                    }
                    ntf_s.notify_refresh();

                    ticks = ticks.wrapping_add(1);
                    // Trim one-time startup pages & reclaim memory after dashboard closes
                    if ticks == 3 || (was_ui_open && !ui_open) {
                        trim_working_set();
                    }
                    was_ui_open = ui_open;

                    std::thread::sleep(Duration::from_millis(interval_ms.clamp(500, 5000)));
                }
            });
    }

    // Open dashboard on first manual launch (not when started with --minimized)
    if !should_hide_on_start && ipc_port != 0 {
        ui_mgr.open_or_focus();
    }

    let ui_open = ui_mgr.clone();
    let ui_update = ui_mgr.clone();
    let ui_about = ui_mgr.clone();
    let ui_quit = ui_mgr.clone();
    let act_open = pending_ui_action.clone();
    let act_update = pending_ui_action.clone();
    let act_about = pending_ui_action.clone();
    let cfg_tb = config_arc.clone();
    let cfg_as = config_arc.clone();
    let cfg_nic = config_arc.clone();
    let trf_quit = traffic_arc.clone();

    let callbacks = TaskbarCallbacks {
        on_open_dashboard: Arc::new(move || {
            *act_open.lock() = None;
            ui_open.open_or_focus();
        }),
        on_check_update: Arc::new(move || {
            *act_update.lock() = Some(UiAction {
                tab: "about".to_string(),
                auto_check_update: true,
            });
            ui_update.open_or_focus();
        }),
        on_open_about: Arc::new(move || {
            *act_about.lock() = Some(UiAction {
                tab: "about".to_string(),
                auto_check_update: false,
            });
            ui_about.open_or_focus();
        }),
        on_toggle_taskbar: Arc::new(move || {
            let mut c = cfg_tb.write();
            c.taskbar.enabled = !c.taskbar.enabled;
            let _ = c.save();
        }),
        on_toggle_autostart: Arc::new(move || {
            let next = !cfg_as.read().general.auto_start;
            if autostart::set_enabled(next).is_ok() {
                let mut c = cfg_as.write();
                c.general.auto_start = next;
                let _ = c.save();
            }
        }),
        on_select_nic: Arc::new(move |nic| {
            let mut c = cfg_nic.write();
            c.general.selected_interface = nic;
            let _ = c.save();
        }),
        on_quit: Arc::new(move || {
            let _ = trf_quit.lock().save_now();
            ui_quit.terminate();
        }),
    };

    // Run native Win32 taskbar + tray loop directly on the main thread
    run_taskbar_and_tray_loop(
        notifier.hwnd_slot(),
        metrics_arc,
        config_arc,
        adapters_arc,
        callbacks,
    );
}
