mod layout;
mod renderer;

use crate::config::AppConfig;
use crate::monitor::network::NetworkAdapterInfo;
use crate::monitor::SystemMetrics;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

pub struct TaskbarCallbacks {
    pub on_open_dashboard: Arc<dyn Fn() + Send + Sync>,
    pub on_toggle_taskbar: Arc<dyn Fn() + Send + Sync>,
    pub on_toggle_autostart: Arc<dyn Fn() + Send + Sync>,
    pub on_select_nic: Arc<dyn Fn(Option<String>) + Send + Sync>,
    pub on_quit: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Clone)]
pub struct TaskbarNotifier {
    hwnd_raw: Arc<AtomicIsize>,
}

impl TaskbarNotifier {
    pub fn new() -> Self {
        Self {
            hwnd_raw: Arc::new(AtomicIsize::new(0)),
        }
    }

    pub fn hwnd_slot(&self) -> Arc<AtomicIsize> {
        self.hwnd_raw.clone()
    }

    pub fn notify_refresh(&self) {
        #[cfg(windows)]
        win_impl::post_msg(self.hwnd_raw.load(Ordering::Relaxed), win_impl::WM_APP_REFRESH);
    }

    pub fn notify_config_changed(&self) {
        #[cfg(windows)]
        win_impl::post_msg(
            self.hwnd_raw.load(Ordering::Relaxed),
            win_impl::WM_APP_CONFIG_CHANGED,
        );
    }
}

/// Runs the native Win32 taskbar widget + system tray message loop on the current (main) thread.
pub fn run_taskbar_and_tray_loop(
    hwnd_slot: Arc<AtomicIsize>,
    metrics: Arc<RwLock<SystemMetrics>>,
    config: Arc<RwLock<AppConfig>>,
    adapters: Arc<RwLock<Vec<NetworkAdapterInfo>>>,
    callbacks: TaskbarCallbacks,
) {
    #[cfg(windows)]
    win_impl::run_loop(hwnd_slot, metrics, config, adapters, callbacks);

    #[cfg(not(windows))]
    let _ = (hwnd_slot, metrics, config, adapters, callbacks);
}

#[cfg(windows)]
mod win_impl {
    use super::layout::{
        compute_placement, find_shell_tray, sample_taskbar_theme, SampledTaskbarTheme,
        TaskbarPlacement,
    };
    use super::renderer::{measure_required_width, paint_taskbar};
    use super::TaskbarCallbacks;
    use crate::autostart::is_system_light_theme;
    use crate::config::AppConfig;
    use crate::monitor::network::NetworkAdapterInfo;
    use crate::monitor::SystemMetrics;
    use crate::single_instance::show_dashboard_message_id;
    use crate::win_tray::win_tray::{
        NativeTray, CMD_NIC_AUTO, CMD_NIC_BASE, CMD_OPEN_DASHBOARD, CMD_QUIT,
        CMD_TOGGLE_AUTOSTART, CMD_TOGGLE_TASKBAR, WM_TRAY_CALLBACK,
    };
    use parking_lot::RwLock;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Arc;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::InvalidateRect;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, IsWindow, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
        RegisterClassExW, RegisterWindowMessageW, SetLayeredWindowAttributes, SetParent, SetTimer,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, CS_DBLCLKS, CS_HREDRAW,
        CS_VREDRAW, GWLP_USERDATA, HWND_TOP, IDC_ARROW, LWA_ALPHA, LWA_COLORKEY, MSG,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNA, WM_APP, WM_CLOSE, WM_DESTROY,
        WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_PAINT, WM_RBUTTONUP, WM_SETTINGCHANGE,
        WM_TIMER, WNDCLASSEXW, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_POPUP,
    };

    pub const WM_APP_REFRESH: u32 = WM_APP + 1;
    pub const WM_APP_CONFIG_CHANGED: u32 = WM_APP + 2;
    const TIMER_SYNC_ID: usize = 1;

    struct WindowState {
        metrics: Arc<RwLock<SystemMetrics>>,
        config: Arc<RwLock<AppConfig>>,
        adapters: Arc<RwLock<Vec<NetworkAdapterInfo>>>,
        callbacks: TaskbarCallbacks,
        tray: NativeTray,
        taskbar_created_msg: u32,
        show_dashboard_msg: u32,
        last_placement: Option<TaskbarPlacement>,
        sampled_theme: SampledTaskbarTheme,
    }

    pub fn post_msg(hwnd_raw: isize, msg: u32) {
        if hwnd_raw != 0 {
            unsafe {
                let hwnd = HWND(hwnd_raw as *mut c_void);
                let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn run_loop(
        hwnd_out: Arc<AtomicIsize>,
        metrics: Arc<RwLock<SystemMetrics>>,
        config: Arc<RwLock<AppConfig>>,
        adapters: Arc<RwLock<Vec<NetworkAdapterInfo>>>,
        callbacks: TaskbarCallbacks,
    ) {
        unsafe {
            let hinstance = match GetModuleHandleW(None) {
                Ok(h) => h,
                Err(_) => return,
            };

            let class_name = w!("FlowBarTaskbarWidgetClass");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let tb_hwnd = find_shell_tray();
            let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));

            let hwnd = match CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
                w!("FlowBarTaskbar"),
                WS_POPUP | WS_CLIPSIBLINGS,
                0,
                0,
                180,
                36,
                None,
                None,
                hinstance,
                None,
            ) {
                Ok(h) => h,
                Err(_) => return,
            };

            let fallback_light = is_system_light_theme();
            let initial_theme = tb_hwnd
                .map(|tb| sample_taskbar_theme(tb, fallback_light))
                .unwrap_or(SampledTaskbarTheme {
                    key_color: if fallback_light { 0x00EAEAEA } else { 0x00211F1D },
                    is_light: fallback_light,
                });

            let tray = NativeTray::new(hwnd);

            let state = Box::new(WindowState {
                metrics,
                config,
                adapters,
                callbacks,
                tray,
                taskbar_created_msg,
                show_dashboard_msg: show_dashboard_message_id(),
                last_placement: None,
                sampled_theme: initial_theme,
            });
            let state_ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

            hwnd_out.store(hwnd.0 as isize, Ordering::Relaxed);

            if let Some(tb) = tb_hwnd {
                let _ = SetParent(hwnd, tb);
            }

            apply_layer_and_layout(hwnd, &mut *state_ptr, true);
            let _ = SetTimer(hwnd, TIMER_SYNC_ID, 2000, None);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            hwnd_out.store(0, Ordering::Relaxed);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
        }
    }

    unsafe fn apply_layer_and_layout(hwnd: HWND, state: &mut WindowState, force: bool) {
        let cfg = state.config.read().clone();
        let metrics = state.metrics.read().clone();
        let light = is_system_light_theme();

        if !cfg.taskbar.enabled {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }

        let Some(tb_hwnd) = find_shell_tray() else {
            return;
        };

        let sampled = sample_taskbar_theme(tb_hwnd, light);
        state.sampled_theme = sampled;

        if cfg.taskbar.bg_opacity == 0 {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(sampled.key_color), 255, LWA_COLORKEY);
        } else {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), cfg.taskbar.bg_opacity, LWA_ALPHA);
        }

        let prev_parent = state
            .last_placement
            .map(|p| HWND(p.parent as *mut c_void));
        let need_reparent = force
            || prev_parent
                .map(|p| p != tb_hwnd || !IsWindow(p).as_bool())
                .unwrap_or(true);
        if need_reparent {
            let _ = SetParent(hwnd, tb_hwnd);
        }

        let init_dpi = state.last_placement.map(|p| p.dpi).unwrap_or(96);
        let req_w = measure_required_width(hwnd, &metrics, &cfg, init_dpi);
        if let Some(mut placement) = compute_placement(tb_hwnd, req_w, &cfg.taskbar) {
            if placement.dpi != init_dpi {
                let req_w2 = measure_required_width(hwnd, &metrics, &cfg, placement.dpi);
                if let Some(p2) = compute_placement(tb_hwnd, req_w2, &cfg.taskbar) {
                    placement = p2;
                }
            }

            state.last_placement = Some(placement);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                placement.x,
                placement.y,
                placement.width,
                placement.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNA);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    unsafe fn handle_popup_menu(hwnd: HWND, state: &mut WindowState) {
        let cfg = state.config.read().clone();
        let adapters = state.adapters.read().clone();
        if let Some(cmd) = state.tray.show_context_menu(&cfg, &adapters) {
            match cmd {
                CMD_OPEN_DASHBOARD => (state.callbacks.on_open_dashboard)(),
                CMD_TOGGLE_TASKBAR => {
                    (state.callbacks.on_toggle_taskbar)();
                    apply_layer_and_layout(hwnd, state, true);
                }
                CMD_TOGGLE_AUTOSTART => (state.callbacks.on_toggle_autostart)(),
                CMD_QUIT => {
                    (state.callbacks.on_quit)();
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                CMD_NIC_AUTO => (state.callbacks.on_select_nic)(None),
                c if c >= CMD_NIC_BASE => {
                    let idx = (c - CMD_NIC_BASE) as usize;
                    if let Some(adapter) = adapters.get(idx) {
                        (state.callbacks.on_select_nic)(Some(adapter.id.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;

        if !state_ptr.is_null() {
            let state = &mut *state_ptr;

            if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
                state.tray.re_add();
                apply_layer_and_layout(hwnd, state, true);
                return LRESULT(0);
            }
            if msg == state.show_dashboard_msg && state.show_dashboard_msg != 0 {
                (state.callbacks.on_open_dashboard)();
                return LRESULT(0);
            }

            match msg {
                WM_ERASEBKGND => return LRESULT(1),
                WM_PAINT => {
                    let cfg = state.config.read().clone();
                    let metrics = state.metrics.read().clone();
                    let dpi = state.last_placement.map(|p| p.dpi).unwrap_or(96);
                    paint_taskbar(hwnd, &metrics, &cfg, dpi, state.sampled_theme);
                    return LRESULT(0);
                }
                WM_APP_REFRESH => {
                    let _ = InvalidateRect(hwnd, None, false);
                    return LRESULT(0);
                }
                WM_APP_CONFIG_CHANGED | WM_SETTINGCHANGE => {
                    apply_layer_and_layout(hwnd, state, true);
                    return LRESULT(0);
                }
                WM_TIMER if wparam.0 == TIMER_SYNC_ID => {
                    apply_layer_and_layout(hwnd, state, false);
                    return LRESULT(0);
                }
                WM_LBUTTONDBLCLK => {
                    (state.callbacks.on_open_dashboard)();
                    return LRESULT(0);
                }
                WM_RBUTTONUP => {
                    handle_popup_menu(hwnd, state);
                    return LRESULT(0);
                }
                WM_TRAY_CALLBACK => {
                    let ev = lparam.0 as u32;
                    if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                        (state.callbacks.on_open_dashboard)();
                    } else if ev == WM_RBUTTONUP {
                        handle_popup_menu(hwnd, state);
                    }
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    let _ = KillTimer(hwnd, TIMER_SYNC_ID);
                    state.tray.remove();
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }
                _ => {}
            }
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
