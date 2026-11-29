//! Shared in-memory state. Prayer times live here and nowhere else — only
//! settings ever touch the disk.

use std::collections::HashSet;
use std::sync::Mutex;

use crate::prayer::Timetable;
use crate::settings::Settings;

#[derive(Default)]
struct Inner {
    settings: Settings,
    timetable: Option<Timetable>,
    /// RFC3339 instants already announced, so a prayer never notifies twice.
    announced: HashSet<String>,
    /// Last network error, surfaced in the UI alongside stale times.
    last_error: Option<String>,
    /// Set by "Refresh times"; consumed by the next scheduler tick.
    refresh_requested: bool,
}

pub struct AppState {
    inner: Mutex<Inner>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            inner: Mutex::new(Inner {
                settings,
                ..Inner::default()
            }),
        }
    }

    /// A poisoned lock would mean a panic while holding it; recovering is
    /// strictly better than taking the whole tray app down with it.
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Replaces settings. Any change that affects the times themselves drops
    /// the cached timetable so the next tick refetches immediately.
    pub fn set_settings(&self, next: Settings) {
        let mut inner = self.lock();
        let times_changed = inner.settings.calculation_method != next.calculation_method
            || inner.settings.location != next.location;
        inner.settings = next;
        if times_changed {
            inner.timetable = None;
            inner.announced.clear();
        }
    }

    pub fn timetable(&self) -> Option<Timetable> {
        self.lock().timetable.clone()
    }

    pub fn set_timetable(&self, table: Option<Timetable>) {
        let mut inner = self.lock();
        inner.timetable = table;
        inner.refresh_requested = false;
    }

    /// Marks the held timetable as no longer verified against the API.
    pub fn mark_stale(&self) {
        let mut inner = self.lock();
        if let Some(table) = inner.timetable.as_mut() {
            table.stale = true;
        }
        inner.refresh_requested = false;
    }

    /// Returns true the first time a given instant is seen.
    pub fn mark_announced(&self, instant: &str) -> bool {
        let mut inner = self.lock();
        if inner.announced.len() > 64 {
            inner.announced.clear();
        }
        inner.announced.insert(instant.to_string())
    }

    pub fn request_refresh(&self) {
        self.lock().refresh_requested = true;
    }

    pub fn refresh_requested(&self) -> bool {
        self.lock().refresh_requested
    }

    pub fn set_error(&self, message: &str) {
        self.lock().last_error = Some(message.to_string());
    }

    pub fn clear_error(&self) {
        self.lock().last_error = None;
    }

    pub fn last_error(&self) -> Option<String> {
        self.lock().last_error.clone()
    }
}
