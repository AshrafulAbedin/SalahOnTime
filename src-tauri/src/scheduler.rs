//! Background loop: keeps the timetable fresh and sends prayer notifications.
//!
//! One loop instead of a timer per prayer. Every decision is re-derived from
//! absolute instants on each pass, which survives sleep, hibernation, and
//! clock or timezone changes. It is also the only place that fetches times,
//! so two fetches never race each other.

use std::time::Instant;

use chrono::{DateTime, Duration, FixedOffset, Utc};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::prayer;
use crate::state::AppState;

const TICK: std::time::Duration = std::time::Duration::from_secs(5);

/// An alert this late (the machine was asleep) is skipped, not sent late.
const ON_TIME_GRACE_MINUTES: i64 = 5;
const REMINDER_GRACE_MINUTES: i64 = 2;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tick(&app).await;
            let state = app.state::<AppState>();
            // Sleep until the next tick, or until someone calls `wake`.
            let _ = tokio::time::timeout(TICK, state.wake.notified()).await;
        }
    });
}

async fn tick(app: &AppHandle) {
    let due = app.state::<AppState>().lock().needs_refresh(Utc::now());
    if due {
        refresh(app).await;
    }
    announce_due(app);
    crate::tray::update(app);
}

async fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.lock().settings.clone();
    let Some(location) = settings.location.as_ref() else {
        return;
    };
    let result =
        prayer::fetch_timetable(location, settings.calculation_method, settings.asr_school).await;

    {
        let mut inner = state.lock();
        // Settings changed mid-fetch: this result is for the old ones, and
        // the next tick fetches for the new ones.
        if !inner.settings.same_times(&settings) {
            return;
        }
        match result {
            Ok(table) => {
                inner.timetable = Some(table);
                inner.error = None;
                inner.last_failure = None;
            }
            Err(err) => {
                // Offline is not fatal: keep the last known times and say so.
                if let Some(table) = inner.timetable.as_mut() {
                    table.stale = true;
                }
                inner.error = Some(err);
                inner.last_failure = Some(Instant::now());
            }
        }
    }
    crate::publish(app);
}

/// Sends the reminder and the on-time alert for each enabled prayer.
fn announce_due(app: &AppHandle) {
    let now = Utc::now();
    let mut due = Vec::new();
    {
        let state = app.state::<AppState>();
        let mut guard = state.lock();
        let inner = &mut *guard;
        inner.announced.retain(|(at, _)| *at > now.timestamp() - 3600);

        let Some(table) = &inner.timetable else {
            return;
        };
        let settings = &inner.settings;
        let lead = i64::from(settings.pre_alert_minutes);

        for p in &table.schedule {
            if !settings.prayer_alerts.enabled(p.name) {
                continue;
            }
            let time = prayer::format_time(&p.at, settings.use_24_hour);
            if lead > 0
                && within(p.at - Duration::minutes(lead), now, REMINDER_GRACE_MINUTES)
                && inner.announced.insert((p.at.timestamp(), "reminder"))
            {
                due.push((
                    format!("{} in {lead} min", p.name),
                    format!("{} begins at {time}.", p.name),
                ));
            }
            if within(p.at, now, ON_TIME_GRACE_MINUTES)
                && inner.announced.insert((p.at.timestamp(), "on-time"))
            {
                due.push((
                    format!("{} time", p.name),
                    format!("It is time for {} — {time}.", p.name),
                ));
            }
        }
    }
    for (title, body) in due {
        notify(app, &title, &body);
    }
}

fn within(start: DateTime<FixedOffset>, now: DateTime<Utc>, grace_minutes: i64) -> bool {
    start <= now && now < start + Duration::minutes(grace_minutes)
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    if let Err(err) = app.notification().builder().title(title).body(body).show() {
        eprintln!("could not show notification \"{title}\": {err}");
    }
}
