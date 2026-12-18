mod autostart;
mod config;
mod daemon;
mod import_tm;
mod ipc;
mod monitor;
mod single_instance;
mod storage;
mod taskbar;
mod ui_app;
mod updater;
mod win_tray;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--ui") {
        let port = find_arg_value(&args, "--ipc-port")
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(0);
        let token = find_arg_value(&args, "--ipc-token").unwrap_or_default();
        if port != 0 && !token.is_empty() {
            ui_app::run_ui(port, token);
            return;
        }
    }

    daemon::run_daemon();
}

fn find_arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}
