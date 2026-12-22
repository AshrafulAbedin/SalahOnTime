//! Shared in-memory state. Prayer times live only here; settings are also
//! persisted to disk.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::Notify;

use crate::prayer::{self, Timetable};
use crate::settings::Settings;

/// After a failed fetch, wait this long before trying again.
const RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Inner {
    pub settings: Settings,
    pub timetable: Option<Timetable>,
    /// Last fetch error, shown in the UI next to stale times.
    pub error: Option<String>,
    pub last_failure: Option<Instant>,
    /// Alerts already sent, as (prayer timestamp, kind), so none fires twice.
    pub announced: HashSet<(i64, &'static str)>,
}

pub struct AppState {
    inner: Mutex<Inner>,
    /// Wakes the scheduler early, e.g. right after the location changes.
    pub wake: Notify,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            inner: Mutex::new(Inner {
                settings,
                ..Inner::default()
            }),
            wake: Notify::new(),
        }
    }

    /// A poisoned lock means a panic while it was held; carrying on beats
    /// taking the whole tray app down.
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Inner {
    /// Replaces settings, dropping the timetable if it no longer applies.
    pub fn set_settings(&mut self, next: Settings) {
        if !self.settings.same_times(&next) {
            self.timetable = None;
            self.error = None;
            self.last_failure = None;
        }
        self.settings = next;
    }

    pub fn needs_refresh(&self, now: DateTime<Utc>) -> bool {
        if self.settings.location.is_none()
            || self.last_failure.is_some_and(|t| t.elapsed() < RETRY_AFTER)
        {
            return false;
        }
        self.timetable
            .as_ref()
            .map_or(true, |t| t.stale || !t.is_current(now))
    }

    /// Everything the window renders, with times already formatted.
    pub fn snapshot(&self) -> Snapshot {
        let use_24_hour = self.settings.use_24_hour;
        let day = self.timetable.as_ref().map(|t| DayView {
            date: t.date_label.clone(),
            hijri: t.hijri.clone(),
            sunrise: prayer::format_time(&t.sunrise, use_24_hour),
            sunrise_at: t.sunrise.to_rfc3339(),
            stale: t.stale,
            prayers: t
                .schedule
                .iter()
                .map(|p| PrayerView {
                    name: p.name,
                    at: p.at.to_rfc3339(),
                    time: prayer::format_time(&p.at, use_24_hour),
                    today: p.at.date_naive() == t.date,
                })
                .collect(),
        });
        Snapshot {
            settings: self.settings.clone(),
            day,
            error: self.error.clone(),
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    settings: Settings,
    day: Option<DayView>,
    error: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DayView {
    date: String,
    hijri: String,
    sunrise: String,
    /// Fajr's time ends at sunrise.
    sunrise_at: String,
    stale: bool,
    /// Yesterday to tomorrow, so the window can find the previous and next
    /// prayer across midnight.
    prayers: Vec<PrayerView>,
}

#[derive(Serialize, Clone)]
struct PrayerView {
    name: &'static str,
    at: String,
    time: String,
    today: bool,
}
