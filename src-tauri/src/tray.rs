//! System tray: an icon whose tooltip shows the next prayer, and a themed
//! popover (`tray.html`) that opens above it on click.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset, Utc};
use tauri::tray::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition};

use crate::prayer;
use crate::state::{AppState, Inner};

const TRAY_ID: &str = "main";
pub const POPOVER: &str = "tray";
/// Gap between the popover and the screen edge or taskbar.
const MARGIN: i32 = 12;

/// When the popover was last hidden by losing focus.
#[derive(Default)]
struct PopoverState {
    hidden_at: Mutex<Option<Instant>>,
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    app.manage(PopoverState::default());
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("bundled window icon"))
        .tooltip("SalahOnTime")
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                toggle_popover(tray.app_handle(), position.x, position.y);
            }
        })
        .build(app)?;
    Ok(())
}

fn toggle_popover(app: &AppHandle, x: f64, y: f64) {
    let Some(popover) = app.get_webview_window(POPOVER) else {
        return;
    };
    if popover.is_visible().unwrap_or(false) {
        hide_popover(app);
        return;
    }
    // Clicking the icon while the popover is open takes focus from it first,
    // which already hid it. Don't reopen it straight away.
    let just_hidden = app
        .state::<PopoverState>()
        .hidden_at
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if just_hidden {
        return;
    }

    place_and_show(app, x, y);
}

/// Opens the popover above the tray icon, as if it had been clicked, for
/// when a prayer begins.
pub fn pop_up(app: &AppHandle) {
    let Some(rect) = app.tray_by_id(TRAY_ID).and_then(|t| t.rect().ok().flatten()) else {
        return;
    };
    let pos = rect.position.to_physical::<f64>(1.0);
    let size = rect.size.to_physical::<f64>(1.0);
    place_and_show(app, pos.x + size.width / 2.0, pos.y);
}

fn place_and_show(app: &AppHandle, x: f64, y: f64) {
    let Some(popover) = app.get_webview_window(POPOVER) else {
        return;
    };
    if let (Ok(size), Ok(Some(monitor))) = (popover.outer_size(), app.monitor_from_point(x, y)) {
        let area = monitor.work_area();
        let (w, h) = (size.width as i32, size.height as i32);
        let (left, top) = (area.position.x, area.position.y);
        let right = left + area.size.width as i32;
        let bottom = top + area.size.height as i32;
        // Centre above the icon, kept inside the work area so it sits clear
        // of the taskbar wherever that is.
        let px = (x as i32 - w / 2).clamp(left + MARGIN, (right - w - MARGIN).max(left + MARGIN));
        let py = (y as i32 - h - MARGIN).clamp(top + MARGIN, (bottom - h - MARGIN).max(top + MARGIN));
        let _ = popover.set_position(PhysicalPosition::new(px, py));
    }
    let _ = popover.show();
    let _ = popover.set_focus();
}

pub fn hide_popover(app: &AppHandle) {
    if let Some(popover) = app.get_webview_window(POPOVER) {
        if popover.is_visible().unwrap_or(false) {
            let _ = popover.hide();
            *app.state::<PopoverState>()
                .hidden_at
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
    }
}

pub fn show_window(app: &AppHandle) {
    hide_popover(app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Rewrites the tooltip from the current state.
pub fn update(app: &AppHandle) {
    let tooltip = describe(&app.state::<AppState>().lock(), Utc::now());
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(&tooltip));
    }
}

fn describe(state: &Inner, now: DateTime<Utc>) -> String {
    let line = if state.settings.location.is_none() {
        "Set your location to begin".to_string()
    } else if let Some(table) = &state.timetable {
        match table.next_after(now) {
            Some(next) => format!(
                "Next: {} at {}, {}{}",
                next.name,
                prayer::format_time(&next.at, state.settings.use_24_hour),
                until(next.at, now),
                if table.stale { " (offline)" } else { "" }
            ),
            None => "Prayer times unavailable".to_string(),
        }
    } else if state.error.is_some() {
        "Couldn't load prayer times".to_string()
    } else {
        "Loading prayer times…".to_string()
    };
    format!("SalahOnTime\n{line}")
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
