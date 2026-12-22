//! System tray icon. The tooltip and the menu's first line show the next
//! prayer; left-click opens the window.

use std::sync::Mutex;

use chrono::{DateTime, FixedOffset, Utc};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::prayer;
use crate::state::{AppState, Inner};

const TRAY_ID: &str = "main";

/// The menu's "Next: …" line, plus its current text so it is only rewritten
/// when it changes.
struct NextItem {
    item: MenuItem<Wry>,
    text: Mutex<String>,
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let next = MenuItem::with_id(app, "next", "Loading…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open SalahOnTime", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&next, &PredefinedMenuItem::separator(app)?, &open, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("bundled window icon"))
        .tooltip("SalahOnTime")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;

    app.manage(NextItem {
        item: next,
        text: Mutex::new(String::new()),
    });
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Rewrites the tooltip and the menu's first line from the current state.
pub fn update(app: &AppHandle) {
    let (label, tooltip) = describe(&app.state::<AppState>().lock(), Utc::now());

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(&tooltip));
    }
    let next = app.state::<NextItem>();
    let mut shown = next.text.lock().unwrap_or_else(|e| e.into_inner());
    if *shown != label && next.item.set_text(&label).is_ok() {
        *shown = label;
    }
}

fn describe(state: &Inner, now: DateTime<Utc>) -> (String, String) {
    let status = |text: &str| (text.to_string(), format!("SalahOnTime\n{text}"));
    if state.settings.location.is_none() {
        return status("Set your location to begin");
    }
    let Some(table) = &state.timetable else {
        return status(if state.error.is_some() {
            "Couldn't load prayer times"
        } else {
            "Loading prayer times…"
        });
    };
    let Some(next) = table.next_after(now) else {
        return status("Prayer times unavailable");
    };

    let time = prayer::format_time(&next.at, state.settings.use_24_hour);
    let offline = if table.stale { " (offline)" } else { "" };
    (
        format!("Next: {} · {time}{offline}", next.name),
        format!(
            "SalahOnTime\n{} at {time}, {}{offline}",
            next.name,
            until(next.at, now)
        ),
    )
}

/// "in 2h 14m", "in 5m", "in under a minute".
fn until(at: DateTime<FixedOffset>, now: DateTime<Utc>) -> String {
    let minutes = (at.timestamp() - now.timestamp()) / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "in under a minute".to_string(),
        (0, m) => format!("in {m}m"),
        (h, 0) => format!("in {h}h"),
        (h, m) => format!("in {h}h {m}m"),
    }
}
