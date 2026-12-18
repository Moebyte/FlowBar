//! Ephemeral Tauri v2 dashboard process (`flowbar.exe --ui --ipc-port P --ipc-token T`).
//! Exits completely as soon as the user closes the window so 100% of WebView2 RAM is reclaimed.

use crate::config::{AppConfig, UiTheme};
use crate::ipc::{IpcClient, IpcCommand, RuntimeInfo, UiAction};
use crate::monitor::gpu_temp::GpuDeviceInfo;
use crate::monitor::network::NetworkAdapterInfo;
use crate::monitor::SystemMetrics;
use crate::storage::traffic::TrafficSummary;
use crate::updater::{download_verify_and_stage_update, UpdateInstallRequest, UpdateInstallResult};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, State, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent};

struct UiState {
    client: IpcClient,
    ui_ready: Arc<AtomicBool>,
}

fn to_tauri_theme(ui_theme: UiTheme) -> Option<Theme> {
    match ui_theme {
        UiTheme::System => None,
        UiTheme::Light => Some(Theme::Light),
        UiTheme::Dark => Some(Theme::Dark),
    }
}

#[tauri::command]
fn get_config(state: State<'_, UiState>) -> Result<AppConfig, String> {
    state.client.call(IpcCommand::GetConfig)
}

#[tauri::command]
fn update_config(
    app: tauri::AppHandle,
    state: State<'_, UiState>,
    new_config: AppConfig,
) -> Result<AppConfig, String> {
    let saved: AppConfig = state.client.call(IpcCommand::UpdateConfig(new_config))?;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_theme(to_tauri_theme(saved.general.ui_theme));
    }
    let _ = app.emit("config-updated", &saved);
    Ok(saved)
}

#[tauri::command]
fn reset_config(app: tauri::AppHandle, state: State<'_, UiState>) -> Result<AppConfig, String> {
    let def: AppConfig = state.client.call(IpcCommand::ResetConfig)?;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_theme(to_tauri_theme(def.general.ui_theme));
    }
    let _ = app.emit("config-updated", &def);
    Ok(def)
}

#[tauri::command]
fn import_traffic_monitor_ini(
    app: tauri::AppHandle,
    state: State<'_, UiState>,
    ini_content: String,
) -> Result<AppConfig, String> {
    let imported: AppConfig = state
        .client
        .call(IpcCommand::ImportTrafficMonitorIni(ini_content))?;
    let _ = app.emit("config-updated", &imported);
    Ok(imported)
}

#[tauri::command]
fn import_config_toml(
    app: tauri::AppHandle,
    state: State<'_, UiState>,
    toml_content: String,
) -> Result<AppConfig, String> {
    let imported: AppConfig = state
        .client
        .call(IpcCommand::ImportConfigToml(toml_content))?;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_theme(to_tauri_theme(imported.general.ui_theme));
    }
    let _ = app.emit("config-updated", &imported);
    Ok(imported)
}

#[tauri::command]
fn export_config_toml(state: State<'_, UiState>) -> Result<String, String> {
    state.client.call(IpcCommand::ExportConfigToml)
}

#[tauri::command]
fn get_metrics(state: State<'_, UiState>) -> Result<SystemMetrics, String> {
    state.client.call(IpcCommand::GetMetrics)
}

#[tauri::command]
fn get_adapters(state: State<'_, UiState>) -> Result<Vec<NetworkAdapterInfo>, String> {
    state.client.call(IpcCommand::GetAdapters)
}

#[tauri::command]
fn get_gpus(state: State<'_, UiState>) -> Result<Vec<GpuDeviceInfo>, String> {
    state.client.call(IpcCommand::GetGpus)
}

#[tauri::command]
fn get_traffic_summary(
    state: State<'_, UiState>,
    days: Option<i64>,
) -> Result<TrafficSummary, String> {
    state.client.get_traffic_summary(days.unwrap_or(30))
}

#[tauri::command]
fn clear_traffic_history(state: State<'_, UiState>) -> Result<TrafficSummary, String> {
    state.client.call(IpcCommand::ClearTrafficHistory)
}

#[tauri::command]
fn get_runtime_info(state: State<'_, UiState>) -> Result<RuntimeInfo, String> {
    state.client.call(IpcCommand::GetRuntimeInfo)
}

#[tauri::command]
fn take_ui_action(state: State<'_, UiState>) -> Result<Option<UiAction>, String> {
    state.ui_ready.store(true, Ordering::Release);
    state.client.call(IpcCommand::TakeUiAction)
}

#[tauri::command]
async fn install_release_update(
    app: tauri::AppHandle,
    state: State<'_, UiState>,
    request: UpdateInstallRequest,
) -> Result<UpdateInstallResult, String> {
    let client = state.client.clone();
    let daemon_pid = client
        .call::<RuntimeInfo>(IpcCommand::GetRuntimeInfo)
        .map(|i| i.daemon_pid)
        .unwrap_or(0);
    let res = tauri::async_runtime::spawn_blocking(move || {
        download_verify_and_stage_update(&request, daemon_pid)
    })
    .await
    .map_err(|e| format!("更新任务异常中止: {e}"))??;

    // Return Ok(res) to JS first, then gracefully stop daemon & exit UI with hard fallback
    // so WebView2 teardown can never hang on "applying update...".
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        let _ = client.call::<bool>(IpcCommand::QuitDaemon);
        std::thread::sleep(Duration::from_millis(150));
        if let Some(win) = handle.get_webview_window("main") {
            let _ = win.destroy();
        }
        std::thread::sleep(Duration::from_millis(250));
        std::process::exit(0);
    });
    Ok(res)
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("仅允许打开安全的 https:// 链接".to_string());
    }
    #[cfg(windows)]
    unsafe {
        use windows::core::{w, PCWSTR};
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
        let res = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err("调用系统浏览器打开链接失败".to_string());
        }
    }
    Ok(())
}

pub fn run_ui(ipc_port: u16, ipc_token: String) {
    let client = IpcClient {
        port: ipc_port,
        token: ipc_token,
    };

    let initial_theme = client
        .call::<AppConfig>(IpcCommand::GetConfig)
        .map(|c| c.general.ui_theme)
        .unwrap_or_default();

    let poll_client = client.clone();
    let focus_client = client.clone();
    let ui_ready = Arc::new(AtomicBool::new(false));
    let ui_ready_poll = ui_ready.clone();
    let ui_ready_focus = ui_ready.clone();

    tauri::Builder::default()
        .manage(UiState { client, ui_ready })
        .setup(move |app| {
            let mut builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("FlowBar - 系统与网络监控")
                    .inner_size(1000.0, 690.0)
                    .min_inner_size(820.0, 560.0)
                    .center()
                    .resizable(true);
            if let Some(t) = to_tauri_theme(initial_theme) {
                builder = builder.theme(Some(t));
            }
            if let Ok(win) = builder.build() {
                let _ = win.set_focus();
                let focus_handle = app.handle().clone();
                win.on_window_event(move |ev| {
                    if let WindowEvent::Focused(true) = ev {
                        if ui_ready_focus.load(Ordering::Acquire) {
                            let c = focus_client.clone();
                            let h = focus_handle.clone();
                            let _ = std::thread::spawn(move || {
                                if let Ok(Some(action)) =
                                    c.call::<Option<UiAction>>(IpcCommand::TakeUiAction)
                                {
                                    let _ = h.emit("ui-action", &action);
                                }
                            });
                        }
                    }
                });
            }

            // Stream metrics from daemon to the open dashboard window; if daemon exits, close UI too.
            let handle = app.handle().clone();
            let _ = std::thread::Builder::new()
                .name("flowbar-ui-poller".to_string())
                .spawn(move || loop {
                    match poll_client.call::<SystemMetrics>(IpcCommand::GetMetrics) {
                        Ok(m) => {
                            let _ = handle.emit("metrics-update", &m);
                        }
                        Err(_) => {
                            handle.exit(0);
                            break;
                        }
                    }
                    if ui_ready_poll.load(Ordering::Acquire) {
                        if let Ok(Some(action)) =
                            poll_client.call::<Option<UiAction>>(IpcCommand::TakeUiAction)
                        {
                            let _ = handle.emit("ui-action", &action);
                        }
                    }
                    let interval = poll_client
                        .call::<AppConfig>(IpcCommand::GetConfig)
                        .map(|c| c.general.refresh_interval_ms.clamp(500, 5000))
                        .unwrap_or(1000);
                    std::thread::sleep(Duration::from_millis(interval));
                });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            update_config,
            reset_config,
            import_traffic_monitor_ini,
            import_config_toml,
            export_config_toml,
            get_metrics,
            get_adapters,
            get_gpus,
            get_traffic_summary,
            clear_traffic_history,
            get_runtime_info,
            take_ui_action,
            install_release_update,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FlowBar UI");
}
