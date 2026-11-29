//! System tray icon and menu — the app's real home. The window is just a view
//! onto it.

use std::sync::{Mutex, OnceLock};

use chrono::Utc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::prayer;
use crate::scheduler;
use crate::state::AppState;

pub const TRAY_ID: &str = "salah-tray";

/// The last "Next: …" label pushed into the menu. Rebuilding a native menu is
/// comparatively expensive, so it happens only when the text really changes;
/// the live countdown rides on the tooltip instead.
fn last_label() -> &'static Mutex<String> {
    static LAST: OnceLock<Mutex<String>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(String::new()))
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = build_menu(app, "Next: loading…")?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(
            app.default_window_icon()
                .cloned()
                .expect("bundled window icon"),
        )
        .tooltip("SalahOnTime")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app, "timetable"),
            "settings" => show_window(app, "settings"),
            "refresh" => {
                app.state::<AppState>().request_refresh();
                let _ = app.emit("refresh-started", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Left click opens the timetable; right click is the menu.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle(), "timetable");
            }
        })
        .build(app)?;

    Ok(())
}

fn build_menu<R: Runtime>(app: &AppHandle<R>, next_label: &str) -> tauri::Result<Menu<R>> {
    // The header is a disabled item: information, not an action.
    let header = MenuItem::with_id(app, "next", next_label, false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Timetable", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "refresh", "Refresh Times", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &header,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &settings,
            &refresh,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )
}

/// Brings the window up and tells the frontend which view to land on.
pub fn show_window<R: Runtime>(app: &AppHandle<R>, view: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit("navigate", view.to_string());
    }
}

/// Re-renders the tray label and tooltip from current state. Called on every
/// scheduler tick.
pub fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let now = Utc::now();

    let (label, tooltip) = match state.timetable() {
        None => {
            let waiting = if state.settings().is_configured() {
                "Next: unavailable"
            } else {
                "Next: set your location"
            };
            (waiting.to_string(), "SalahOnTime".to_string())
        }
        Some(table) => match prayer::next_notifiable(&table, now) {
            None => (
                "Next: unavailable".to_string(),
                format!("SalahOnTime — {}", table.location_name),
            ),
            Some((p, instant)) => {
                let stale = if table.stale { " (offline)" } else { "" };
                (
                    format!("Next: {} — {}{}", p.name, p.clock, stale),
                    format!(
                        "{} at {} · {}\n{}",
                        p.name,
                        p.clock,
                        scheduler::humanize_until(instant, now),
                        table.location_name
                    ),
                )
            }
        },
    };

    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let _ = tray.set_tooltip(Some(&tooltip));

    let mut last = last_label().lock().unwrap_or_else(|e| e.into_inner());
    if *last == label {
        return;
    }
    if let Ok(menu) = build_menu(app, &label) {
        if tray.set_menu(Some(menu)).is_ok() {
            *last = label;
        }
    }
}
