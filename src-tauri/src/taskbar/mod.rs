pub mod layout;
mod renderer;
mod tooltip;

use crate::config::AppConfig;
use crate::monitor::network::NetworkAdapterInfo;
use crate::monitor::SystemMetrics;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

pub struct TaskbarCallbacks {
    pub on_open_dashboard: Arc<dyn Fn() + Send + Sync>,
    pub on_check_update: Arc<dyn Fn() + Send + Sync>,
    pub on_open_about: Arc<dyn Fn() + Send + Sync>,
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

    pub fn notify_quit(&self) {
        #[cfg(windows)]
        win_impl::post_msg(self.hwnd_raw.load(Ordering::Relaxed), win_impl::WM_APP_QUIT);
    }
}

/// Runs the native Win32 taskbar widget(s) + system tray + hover tooltip loop on the main thread.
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
        compute_placement, find_shell_tray, find_target_taskbars, is_fullscreen_app_active,
        sample_taskbar_theme, stabilize_width, SampledTaskbarTheme, TaskbarPlacement,
    };
    use super::renderer::{measure_required_width, paint_taskbar, render_taskbar_layered};
    use super::tooltip::imp::NativeTooltip;
    use super::TaskbarCallbacks;
    use crate::autostart::is_system_light_theme;
    use crate::config::AppConfig;
    use crate::monitor::network::NetworkAdapterInfo;
    use crate::monitor::SystemMetrics;
    use crate::single_instance::show_dashboard_message_id;
    use crate::win_tray::win_tray::{
        NativeTray, CMD_CHECK_UPDATE, CMD_NIC_AUTO, CMD_NIC_BASE, CMD_OPEN_ABOUT,
        CMD_OPEN_DASHBOARD, CMD_QUIT, CMD_TOGGLE_AUTOSTART, CMD_TOGGLE_TASKBAR, WM_TRAY_CALLBACK,
    };
    use parking_lot::RwLock;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Arc;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::InvalidateRect;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_HOVER, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, IsWindow, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
        RegisterClassExW, RegisterWindowMessageW, SetLayeredWindowAttributes, SetParent, SetTimer,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, CS_DBLCLKS, CS_HREDRAW,
        CS_VREDRAW, GWLP_USERDATA, HWND_TOP, IDC_ARROW, LWA_ALPHA, LWA_COLORKEY, MSG,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNA, WM_APP, WM_CLOSE, WM_DESTROY,
        WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP,
        WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_POPUP,
    };

    const WM_MOUSEHOVER: u32 = 0x02A1;
    const WM_MOUSELEAVE: u32 = 0x02A3;

    pub const WM_APP_REFRESH: u32 = WM_APP + 1;
    pub const WM_APP_CONFIG_CHANGED: u32 = WM_APP + 2;
    pub const WM_APP_QUIT: u32 = WM_APP + 3;
    const TIMER_SYNC_ID: usize = 1;

    struct WidgetSlot {
        hwnd: HWND,
        is_primary_slot: bool,
        last_placement: Option<TaskbarPlacement>,
        sampled_theme: SampledTaskbarTheme,
        layered_alpha_ok: bool,
        tracking_mouse: bool,
        stable_width: Option<i32>,
    }

    struct WindowState {
        hinstance: HINSTANCE,
        primary_hwnd: HWND,
        slots: Vec<WidgetSlot>,
        metrics: Arc<RwLock<SystemMetrics>>,
        config: Arc<RwLock<AppConfig>>,
        adapters: Arc<RwLock<Vec<NetworkAdapterInfo>>>,
        callbacks: TaskbarCallbacks,
        tray: NativeTray,
        tooltip: Option<NativeTooltip>,
        tooltip_owner: Option<HWND>,
        hidden_by_fullscreen: bool,
        taskbar_created_msg: u32,
        show_dashboard_msg: u32,
    }

    pub fn post_msg(hwnd_raw: isize, msg: u32) {
        if hwnd_raw != 0 {
            unsafe {
                let hwnd = HWND(hwnd_raw as *mut c_void);
                let _ = PostMessageW(hwnd, msg, WPARAM(0), LPARAM(0));
            }
        }
    }

    unsafe fn create_widget_hwnd(hinstance: HINSTANCE, state_ptr: isize) -> Option<HWND> {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("FlowBarTaskbarWidgetClass"),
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
        )
        .ok()?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
        Some(hwnd)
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
                Ok(h) => HINSTANCE(h.0),
                Err(_) => return,
            };

            let class_name = w!("FlowBarTaskbarWidgetClass");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinstance,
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
            let tooltip = NativeTooltip::new();

            let primary_slot = WidgetSlot {
                hwnd,
                is_primary_slot: true,
                last_placement: None,
                sampled_theme: initial_theme,
                layered_alpha_ok: true,
                tracking_mouse: false,
                stable_width: None,
            };

            let state = Box::new(WindowState {
                hinstance,
                primary_hwnd: hwnd,
                slots: vec![primary_slot],
                metrics,
                config,
                adapters,
                callbacks,
                tray,
                tooltip,
                tooltip_owner: None,
                hidden_by_fullscreen: false,
                taskbar_created_msg,
                show_dashboard_msg: show_dashboard_message_id(),
            });
            let state_ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

            hwnd_out.store(hwnd.0 as isize, Ordering::Relaxed);

            if let Some(tb) = tb_hwnd {
                let _ = SetParent(hwnd, tb);
            }

            sync_all_widgets(state_ptr, true);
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

    unsafe fn paint_slot(
        slot: &mut WidgetSlot,
        metrics: &SystemMetrics,
        cfg: &AppConfig,
    ) {
        let Some(placement) = slot.last_placement else {
            return;
        };
        if placement.hidden_by_autohide {
            return;
        }
        if slot.layered_alpha_ok {
            let ok = render_taskbar_layered(
                slot.hwnd,
                placement.width,
                placement.height,
                metrics,
                cfg,
                placement.dpi,
                slot.sampled_theme,
            );
            if ok {
                return;
            }
            // Fallback permanently to SetLayeredWindowAttributes + WM_PAINT if ULW_ALPHA is rejected
            slot.layered_alpha_ok = false;
        }
        apply_fallback_layer_attrs(slot.hwnd, cfg, slot.sampled_theme);
        let _ = InvalidateRect(slot.hwnd, None, false);
    }

    unsafe fn apply_fallback_layer_attrs(
        hwnd: HWND,
        cfg: &AppConfig,
        sampled: SampledTaskbarTheme,
    ) {
        if cfg.taskbar.bg_opacity == 0 {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(sampled.key_color), 255, LWA_COLORKEY);
        } else {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), cfg.taskbar.bg_opacity, LWA_ALPHA);
        }
    }

    unsafe fn sync_all_widgets(state_ptr: *mut WindowState, force: bool) {
        let state = &mut *state_ptr;
        let cfg = state.config.read().clone();
        let metrics = state.metrics.read().clone();
        let light = is_system_light_theme();

        let fullscreen_hide = cfg.general.hide_in_fullscreen && is_fullscreen_app_active();
        state.hidden_by_fullscreen = fullscreen_hide;

        if !cfg.taskbar.enabled || fullscreen_hide {
            if let Some(ref mut tip) = state.tooltip {
                tip.hide();
            }
            state.tooltip_owner = None;
            for slot in &state.slots {
                let _ = ShowWindow(slot.hwnd, SW_HIDE);
            }
            return;
        }

        let targets = find_target_taskbars(cfg.taskbar.monitor_mode);
        let target_count = targets.len();

        // Ensure we have enough widget windows (slot 0 is always primary_hwnd)
        while state.slots.len() < target_count.max(1) {
            if let Some(sec_hwnd) = create_widget_hwnd(state.hinstance, state_ptr as isize) {
                state.slots.push(WidgetSlot {
                    hwnd: sec_hwnd,
                    is_primary_slot: false,
                    last_placement: None,
                    sampled_theme: SampledTaskbarTheme {
                        key_color: if light { 0x00EAEAEA } else { 0x00211F1D },
                        is_light: light,
                    },
                    layered_alpha_ok: true,
                    tracking_mouse: false,
                    stable_width: None,
                });
            } else {
                break;
            }
        }

        // Destroy surplus secondary windows when user switches back to Primary mode
        while state.slots.len() > target_count.max(1) {
            if let Some(extra) = state.slots.pop() {
                if !extra.is_primary_slot {
                    SetWindowLongPtrW(extra.hwnd, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(extra.hwnd);
                }
            }
        }

        if targets.is_empty() {
            for slot in &state.slots {
                let _ = ShowWindow(slot.hwnd, SW_HIDE);
            }
            return;
        }

        for (idx, (tb_hwnd, is_primary_tb)) in targets.into_iter().enumerate() {
            let Some(slot) = state.slots.get_mut(idx) else {
                break;
            };

            let sampled = sample_taskbar_theme(tb_hwnd, light);
            slot.sampled_theme = sampled;

            let prev_parent = slot.last_placement.map(|p| HWND(p.parent as *mut c_void));
            let need_reparent = force
                || prev_parent
                    .map(|p| p != tb_hwnd || !IsWindow(p).as_bool())
                    .unwrap_or(true);
            if need_reparent {
                let _ = SetParent(slot.hwnd, tb_hwnd);
            }

            if force {
                // Reset width hysteresis when config/font/items explicitly changed
                slot.stable_width = None;
            }

            let init_dpi = slot.last_placement.map(|p| p.dpi).unwrap_or(96);
            let raw_w = measure_required_width(slot.hwnd, &metrics, &cfg, init_dpi);
            let req_w = stabilize_width(raw_w, slot.stable_width, init_dpi);
            if let Some(mut placement) =
                compute_placement(tb_hwnd, is_primary_tb, req_w, &cfg.taskbar)
            {
                if placement.dpi != init_dpi {
                    let raw_w2 = measure_required_width(slot.hwnd, &metrics, &cfg, placement.dpi);
                    let req_w2 = stabilize_width(raw_w2, None, placement.dpi);
                    if let Some(p2) =
                        compute_placement(tb_hwnd, is_primary_tb, req_w2, &cfg.taskbar)
                    {
                        placement = p2;
                    }
                }

                slot.stable_width = Some(placement.width);
                slot.last_placement = Some(placement);

                if placement.hidden_by_autohide {
                    let _ = ShowWindow(slot.hwnd, SW_HIDE);
                    continue;
                }

                let _ = SetWindowPos(
                    slot.hwnd,
                    HWND_TOP,
                    placement.x,
                    placement.y,
                    placement.width,
                    placement.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = ShowWindow(slot.hwnd, SW_SHOWNA);
                paint_slot(slot, &metrics, &cfg);
            }
        }
    }

    unsafe fn handle_popup_menu(hwnd: HWND, state: &mut WindowState) {
        if let Some(ref mut tip) = state.tooltip {
            tip.hide();
        }
        state.tooltip_owner = None;
        let cfg = state.config.read().clone();
        let adapters = state.adapters.read().clone();
        if let Some(cmd) = state.tray.show_context_menu(&cfg, &adapters) {
            match cmd {
                CMD_OPEN_DASHBOARD => (state.callbacks.on_open_dashboard)(),
                CMD_CHECK_UPDATE => (state.callbacks.on_check_update)(),
                CMD_OPEN_ABOUT => (state.callbacks.on_open_about)(),
                CMD_TOGGLE_TASKBAR => {
                    (state.callbacks.on_toggle_taskbar)();
                    let _ = PostMessageW(
                        state.primary_hwnd,
                        WM_APP_CONFIG_CHANGED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                CMD_TOGGLE_AUTOSTART => (state.callbacks.on_toggle_autostart)(),
                CMD_QUIT => {
                    (state.callbacks.on_quit)();
                    let _ = PostMessageW(state.primary_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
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
        let _ = hwnd;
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
            let is_primary = hwnd == state.primary_hwnd;

            if is_primary && msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
                state.tray.re_add();
                sync_all_widgets(state_ptr, true);
                return LRESULT(0);
            }
            if is_primary && msg == state.show_dashboard_msg && state.show_dashboard_msg != 0 {
                (state.callbacks.on_open_dashboard)();
                return LRESULT(0);
            }

            match msg {
                WM_ERASEBKGND => return LRESULT(1),
                WM_PAINT => {
                    if !state.hidden_by_fullscreen {
                        if let Some(slot) = state.slots.iter().find(|s| s.hwnd == hwnd) {
                            if !slot.layered_alpha_ok {
                                let cfg = state.config.read().clone();
                                let metrics = state.metrics.read().clone();
                                let dpi = slot.last_placement.map(|p| p.dpi).unwrap_or(96);
                                paint_taskbar(hwnd, &metrics, &cfg, dpi, slot.sampled_theme);
                                return LRESULT(0);
                            }
                        }
                    }
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                }
                WM_APP_REFRESH if is_primary => {
                    if !state.hidden_by_fullscreen {
                        let cfg = state.config.read().clone();
                        let metrics = state.metrics.read().clone();
                        for slot in &mut state.slots {
                            paint_slot(slot, &metrics, &cfg);
                        }
                        if let Some(ref mut tip) = state.tooltip {
                            if tip.is_visible() {
                                let theme = state
                                    .tooltip_owner
                                    .and_then(|oh| state.slots.iter().find(|s| s.hwnd == oh))
                                    .or_else(|| state.slots.first())
                                    .map(|s| s.sampled_theme)
                                    .unwrap_or(SampledTaskbarTheme {
                                        key_color: 0x00211F1D,
                                        is_light: false,
                                    });
                                tip.refresh(&metrics, &cfg, theme);
                            }
                        }
                    }
                    return LRESULT(0);
                }
                WM_APP_CONFIG_CHANGED | WM_SETTINGCHANGE if is_primary => {
                    sync_all_widgets(state_ptr, true);
                    return LRESULT(0);
                }
                WM_APP_QUIT if is_primary => {
                    (state.callbacks.on_quit)();
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    return LRESULT(0);
                }
                WM_TIMER if is_primary && wparam.0 == TIMER_SYNC_ID => {
                    sync_all_widgets(state_ptr, false);
                    return LRESULT(0);
                }
                WM_MOUSEMOVE => {
                    if let Some(slot) = state.slots.iter_mut().find(|s| s.hwnd == hwnd) {
                        if !slot.tracking_mouse {
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_HOVER | TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 450,
                            };
                            if TrackMouseEvent(&mut tme).is_ok() {
                                slot.tracking_mouse = true;
                            }
                        }
                    }
                    return LRESULT(0);
                }
                WM_MOUSEHOVER => {
                    let cfg = state.config.read().clone();
                    if cfg.taskbar.show_tooltip && !state.hidden_by_fullscreen {
                        if let Some(slot) = state.slots.iter().find(|s| s.hwnd == hwnd) {
                            if let (Some(placement), Some(ref mut tip)) =
                                (slot.last_placement, state.tooltip.as_mut())
                            {
                                let metrics = state.metrics.read().clone();
                                state.tooltip_owner = Some(hwnd);
                                tip.show_near(placement, &metrics, &cfg, slot.sampled_theme);
                            }
                        }
                    }
                    return LRESULT(0);
                }
                WM_MOUSELEAVE => {
                    if let Some(slot) = state.slots.iter_mut().find(|s| s.hwnd == hwnd) {
                        slot.tracking_mouse = false;
                    }
                    if state.tooltip_owner == Some(hwnd) {
                        state.tooltip_owner = None;
                        if let Some(ref mut tip) = state.tooltip {
                            tip.hide();
                        }
                    }
                    return LRESULT(0);
                }
                WM_LBUTTONDBLCLK => {
                    state.tooltip_owner = None;
                    if let Some(ref mut tip) = state.tooltip {
                        tip.hide();
                    }
                    (state.callbacks.on_open_dashboard)();
                    return LRESULT(0);
                }
                WM_RBUTTONUP => {
                    handle_popup_menu(hwnd, state);
                    return LRESULT(0);
                }
                WM_TRAY_CALLBACK if is_primary => {
                    let ev = lparam.0 as u32;
                    if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                        (state.callbacks.on_open_dashboard)();
                    } else if ev == WM_RBUTTONUP {
                        handle_popup_menu(hwnd, state);
                    }
                    return LRESULT(0);
                }
                WM_CLOSE if is_primary => {
                    let _ = KillTimer(hwnd, TIMER_SYNC_ID);
                    if let Some(ref mut tip) = state.tooltip {
                        tip.hide();
                    }
                    state.tray.remove();
                    for slot in state.slots.drain(..) {
                        if !slot.is_primary_slot {
                            SetWindowLongPtrW(slot.hwnd, GWLP_USERDATA, 0);
                            let _ = DestroyWindow(slot.hwnd);
                        }
                    }
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                WM_DESTROY if is_primary => {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }
                _ => {}
            }
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
