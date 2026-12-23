//! SalahOnTime: a tray-resident prayer-times app.
//!
//! Rust owns everything that must keep working with the window closed:
//! fetching, scheduling, notifying and the tray. The window renders the
//! snapshots it is sent and saves settings; it holds no logic of its own.

mod prayer;
mod scheduler;
mod settings;
mod sounds;
mod state;
mod tray;
mod updater;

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
fn save_settings(app: AppHandle, mut settings: Settings) -> Result<(), String> {
    // The sound list changes only through add_sound and remove_sound.
    settings.custom_sounds = app.state::<AppState>().lock().settings.custom_sounds.clone();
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
fn test_notification(app: AppHandle, sound: String) {
    scheduler::notify(&app, "SalahOnTime", "This is how your notification will sound.", &sound);
}

/// Saves an MP3 sent as the raw request body; its file name comes in the
/// `x-name` header, URI-encoded.
#[tauri::command]
fn add_sound(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the file's bytes".into());
    };
    let name = request
        .headers()
        .get("x-name")
        .and_then(|v| v.to_str().ok())
        .map(decode_uri)
        .unwrap_or_else(|| "Sound".into());
    sounds::add(&app, name, bytes)
}

#[tauri::command]
fn remove_sound(app: AppHandle, id: String) -> Result<(), String> {
    sounds::remove(&app, &id)
}

#[tauri::command]
fn sound_data(app: AppHandle, id: String) -> Result<tauri::ipc::Response, String> {
    sounds::read(&app, &id).map(tauri::ipc::Response::new)
}

/// Undoes `encodeURIComponent`.
fn decode_uri(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Opens a reading resource in the default browser. Only web links, so a
/// saved note can never launch a local program.
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http and https links can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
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
        // Must be registered first: a second launch exits here, before it
        // builds a tray icon or starts a scheduler of its own.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // The autostart entry asks for the tray only; anything else
            // (a Start menu or desktop shortcut) means "show me the app".
            if !args.iter().any(|a| a == MINIMIZED_FLAG) {
                tray::show_window(app);
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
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
            updater::spawn(handle.clone());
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
            open_link,
            add_sound,
            remove_sound,
            sound_data,
            updater::pending_update,
            updater::check_for_update,
            updater::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SalahOnTime");
}
