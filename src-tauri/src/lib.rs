//! SalahOnTime: a tray-resident prayer-times app.
//!
//! Rust owns everything that must keep working with the window closed:
//! fetching, scheduling, notifying and the tray. The window renders the
//! snapshots it is sent and saves settings; it holds no logic of its own.

mod prayer;
mod scheduler;
mod settings;
mod state;
mod tray;

use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use settings::{Location, Settings};
use state::{AppState, Snapshot};

/// Passed by the autostart entry so the app boots straight into the tray.
const MINIMIZED_FLAG: &str = "--minimized";

/// Sends the current state to the window and the tray.
pub(crate) fn publish(app: &AppHandle) {
    let snapshot = app.state::<AppState>().lock().snapshot();
    let _ = app.emit("snapshot", snapshot);
    tray::update(app);
}

#[tauri::command]
fn get_snapshot(state: State<AppState>) -> Snapshot {
    state.lock().snapshot()
}

#[tauri::command]
fn calculation_methods() -> &'static [prayer::Method] {
    prayer::METHODS
}

#[tauri::command]
async fn search_places(query: String) -> Result<Vec<Location>, String> {
    prayer::search_places(&query).await
}

#[tauri::command]
async fn detect_location() -> Result<Location, String> {
    prayer::detect_location().await
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    settings::save(&app, &settings)?;
    apply_autostart(&app, settings.start_with_system);

    let state = app.state::<AppState>();
    state.lock().set_settings(settings);
    // Fetch right away if the change needs new times.
    state.wake.notify_one();
    publish(&app);
    Ok(())
}

#[tauri::command]
fn retry(state: State<AppState>) {
    state.lock().last_failure = None;
    state.wake.notify_one();
}

#[tauri::command]
fn open_window(app: AppHandle) {
    tray::show_window(&app);
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn test_notification(app: AppHandle) {
    scheduler::notify(&app, "SalahOnTime", "Notifications are working.");
}

/// Registers or clears the OS launch entry.
fn apply_autostart(app: &AppHandle, enabled: bool) {
    let autostart = app.autolaunch();
    if autostart.is_enabled().unwrap_or(false) == enabled {
        return;
    }
    let result = if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    };
    if let Err(err) = result {
        eprintln!("could not update start with system: {err}");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            let settings = settings::load(&handle);
            let start_hidden =
                settings.location.is_some() && std::env::args().any(|a| a == MINIMIZED_FLAG);

            app.manage(AppState::new(settings));
            tray::build(&handle)?;
            scheduler::spawn(handle.clone());
            if !start_hidden {
                tray::show_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match (window.label(), event) {
                (tray::POPOVER, WindowEvent::Focused(false)) => tray::hide_popover(app),
                (tray::POPOVER, WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    tray::hide_popover(app);
                }
                ("main", WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    if app.state::<AppState>().lock().settings.minimize_to_tray {
                        let _ = window.hide();
                    } else {
                        // The hidden popover window would keep the app alive.
                        app.exit(0);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            calculation_methods,
            search_places,
            detect_location,
            save_settings,
            retry,
            open_window,
            quit,
            test_notification,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SalahOnTime");
}
