//! SalahOnTime — a tray-resident prayer-times utility.
//!
//! The Rust side owns everything that must keep working with the window
//! closed: fetching, scheduling, notifying, and the tray. The webview is a
//! thin view layer that asks for a snapshot and renders it.

mod prayer;
mod scheduler;
mod settings;
mod state;
mod tray;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use prayer::{Place, Timetable};
use settings::Settings;
use state::AppState;

/// Passed by the autostart entry so the app boots straight into the tray.
const MINIMIZED_FLAG: &str = "--minimized";

/// One payload with everything the UI renders, so the frontend never has to
/// stitch several calls together.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    settings: Settings,
    timetable: Option<Timetable>,
    error: Option<String>,
    configured: bool,
}

fn snapshot(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    let settings = state.settings();
    Snapshot {
        configured: settings.is_configured(),
        settings,
        timetable: state.timetable(),
        error: state.last_error(),
    }
}

#[tauri::command]
fn get_snapshot(app: AppHandle) -> Snapshot {
    snapshot(&app)
}

#[tauri::command]
fn get_calculation_methods() -> Vec<serde_json::Value> {
    prayer::calculation_methods()
        .into_iter()
        .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
        .collect()
}

#[tauri::command]
async fn search_places(query: String) -> Result<Vec<Place>, String> {
    prayer::search_places(&query).await
}

#[tauri::command]
async fn detect_location() -> Result<Place, String> {
    prayer::detect_location().await
}

/// Persists settings, applies the OS-level ones, then refetches if the change
/// affects the times.
#[tauri::command]
async fn save_settings(app: AppHandle, settings: Settings) -> Result<Snapshot, String> {
    settings::save(&app, &settings)?;
    apply_autostart(&app, settings.start_with_system);
    app.state::<AppState>().set_settings(settings);

    // `set_settings` drops the cached timetable when the location or method
    // changed, so this call re-fetches exactly when it needs to.
    let _ = refresh_times(app.clone(), false).await;
    Ok(snapshot(&app))
}

/// Fetches the timetable. `force` re-fetches even when the cache is still
/// good — that is the tray's "Refresh Times".
#[tauri::command]
async fn refresh_times(app: AppHandle, force: bool) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let settings = state.settings();

    let Some(location) = settings.location.clone() else {
        return Ok(snapshot(&app));
    };
    if !force && state.timetable().is_some() {
        return Ok(snapshot(&app));
    }

    match prayer::fetch_timetable(&location, settings.calculation_method).await {
        Ok(table) => {
            app.state::<AppState>().set_timetable(Some(table.clone()));
            app.state::<AppState>().clear_error();
            let _ = app.emit("timetable-updated", &table);
            tray::refresh(&app);
            Ok(snapshot(&app))
        }
        Err(err) => {
            // Offline is not fatal: keep the last known times and say so.
            app.state::<AppState>().mark_stale();
            app.state::<AppState>().set_error(&err);
            tray::refresh(&app);
            Err(err)
        }
    }
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// Registers or clears the OS launch entry. Windows uses a per-user registry
/// Run key; macOS a LaunchAgent; Linux an XDG autostart .desktop file. The
/// plugin abstracts all three, so nothing here is Windows-specific.
fn apply_autostart(app: &AppHandle, enabled: bool) {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = app.autolaunch();
        // Disabling an entry that was never registered is an error on Windows,
        // so only act when the desired state differs from the current one.
        if manager.is_enabled().unwrap_or(false) == enabled {
            return;
        }
        let result = if enabled {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(err) = result {
            eprintln!("could not update start-with-system setting: {err}");
        }
    }
    #[cfg(not(desktop))]
    let _ = (app, enabled);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_notification::init());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ));
    }

    builder
        .setup(|app| {
            let handle = app.handle().clone();
            let stored = settings::load(&handle);
            let configured = stored.is_configured();
            let start_hidden = stored.minimize_to_tray
                && configured
                && std::env::args().any(|a| a == MINIMIZED_FLAG);

            app.manage(AppState::new(stored));
            tray::build(&handle)?;
            scheduler::spawn(handle.clone());

            // Show the window unless we were launched by the OS at login.
            if let Some(window) = app.get_webview_window("main") {
                if start_hidden {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window parks the app in the tray rather than ending
            // it — that is the whole point of a background utility.
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if app.state::<AppState>().settings().minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_calculation_methods,
            search_places,
            detect_location,
            save_settings,
            refresh_times,
            hide_window,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SalahOnTime");
}
