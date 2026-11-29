//! Background loop: keeps the timetable fresh and fires one notification per
//! prayer.
//!
//! Deliberately not a timer-per-prayer. A single slow tick survives sleep,
//! hibernation, clock changes and timezone changes, because every decision is
//! re-derived from absolute instants on each pass.

use chrono::{DateTime, Duration, Utc};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::prayer;
use crate::state::AppState;
use crate::tray;

/// How often the loop wakes. Small enough that a prayer never fires late by a
/// noticeable amount, large enough to be free.
const TICK: std::time::Duration = std::time::Duration::from_secs(15);

/// A prayer whose instant passed longer ago than this is not announced — it
/// was missed because the machine was asleep, and a stale popup would only
/// mislead.
const MAX_LATENESS_MINUTES: i64 = 5;

/// Refresh the timetable this long after the last successful fetch, at the
/// latest. The day-change check below normally triggers first.
const MAX_AGE_HOURS: i64 = 12;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(err) = tick(&app).await {
                eprintln!("scheduler: {err}");
            }
            tokio::time::sleep(TICK).await;
        }
    });
}

async fn tick(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = state.settings();

    let Some(location) = settings.location.clone() else {
        return Ok(()); // Still onboarding.
    };

    if needs_refresh(app) {
        // A failed refresh keeps the previous timetable and marks it stale, so
        // the app stays useful offline.
        match prayer::fetch_timetable(&location, settings.calculation_method).await {
            Ok(table) => {
                state.set_timetable(Some(table.clone()));
                state.clear_error();
                let _ = app.emit("timetable-updated", &table);
            }
            Err(err) => {
                state.mark_stale();
                state.set_error(&err);
                let _ = app.emit("timetable-error", &err);
            }
        }
    }

    announce_due_prayers(app, settings.notifications_enabled);
    tray::refresh(app);
    Ok(())
}

/// True when there is no timetable, or the one we hold no longer describes the
/// current day at the location, or it has simply gone stale.
fn needs_refresh(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let Some(table) = state.timetable() else {
        return true;
    };
    if state.refresh_requested() {
        return true;
    }

    let now = Utc::now();

    // Day boundary at the location, derived from the offset the API gave us.
    if let Some(offset) = chrono::FixedOffset::east_opt(table.today.utc_offset) {
        let local_date = now.with_timezone(&offset).date_naive().to_string();
        if local_date != table.today.date {
            return true;
        }
    }

    match DateTime::parse_from_rfc3339(&table.fetched_at) {
        Ok(fetched) => now - fetched.with_timezone(&Utc) > Duration::hours(MAX_AGE_HOURS),
        Err(_) => true,
    }
}

/// Fires a notification for every notifiable prayer whose instant has just
/// passed and that has not been announced yet.
fn announce_due_prayers(app: &AppHandle, notifications_enabled: bool) {
    let state = app.state::<AppState>();
    let Some(table) = state.timetable() else {
        return;
    };
    let now = Utc::now();
    let cutoff = now - Duration::minutes(MAX_LATENESS_MINUTES);

    for p in table.upcoming.iter().filter(|p| p.notify) {
        let Some(instant) = p.instant() else { continue };
        if instant > now || instant < cutoff {
            continue;
        }
        // `mark_announced` is the deduplication point: it returns false if this
        // exact instant was already handled.
        if !state.mark_announced(&p.at) {
            continue;
        }
        if !notifications_enabled {
            continue;
        }

        let body = format!("{} time has started — {}.", p.name, p.clock);
        if let Err(err) = app
            .notification()
            .builder()
            .title("Salah")
            .body(&body)
            .show()
        {
            eprintln!("could not show notification for {}: {err}", p.name);
        }
        let _ = app.emit("prayer-started", p.clone());
    }
}

/// Human countdown such as "2h 14m" or "in a moment".
pub fn humanize_until(target: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let delta = target - now;
    let total_minutes = delta.num_minutes();
    if total_minutes <= 0 {
        return "in a moment".to_string();
    }
    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    match (hours, minutes) {
        (0, m) => format!("in {m}m"),
        (h, 0) => format!("in {h}h"),
        (h, m) => format!("in {h}h {m}m"),
    }
}
