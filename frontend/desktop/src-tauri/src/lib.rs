//! Application bootstrap.
//!
//! [`run`] wires the Tauri builder together and cannot execute without a real
//! webview and event loop, so this file is excluded from coverage: see the
//! coverage policy in `README.md`.

mod autostart;
mod commands;
mod disguise;
mod keepawake;
mod paths;
mod persist;
mod platform;
mod settings_file;
mod state;
mod tray;

use state::AppState;
use tauri::WindowEvent;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            tray::show_main_window(app);
        }))
        .manage(AppState::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Hide both main and disguise windows instead of destroying them
                if window.label() == "main" || window.label() == "disguise" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::toggle_enabled,
            commands::update_settings,
            commands::open_disguise_window,
            commands::get_disguise_state,
            commands::list_running_apps,
            commands::apply_disguise,
            commands::reset_disguise,
        ])
        .setup(|app| {
            tray::setup_tray(app)?;
            let handle = app.handle().clone();
            disguise::initialize(&handle);
            platform::init_display_state_monitor();
            // Must precede `start_engine`, so the first tick already nudges with
            // the method the user last chose.
            keepawake::restore_settings(&handle);
            // Must precede `start_engine`, so the first broadcast already
            // carries the reconciled launch-at-startup state.
            autostart::restore(&handle);
            keepawake::start_engine(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
