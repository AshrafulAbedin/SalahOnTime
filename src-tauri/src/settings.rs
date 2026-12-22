//! User settings: one JSON file in the OS config directory, no database.
//!
//! Windows: %APPDATA%\com.salahontime.app\settings.json
//! Linux:   ~/.config/com.salahontime.app/settings.json
//! macOS:   ~/Library/Application Support/com.salahontime.app/settings.json

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub name: String,
    /// Province and country, shown under the name.
    #[serde(default)]
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// Which prayers raise a notification.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PrayerAlerts {
    pub fajr: bool,
    pub dhuhr: bool,
    pub asr: bool,
    pub maghrib: bool,
    pub isha: bool,
}

impl Default for PrayerAlerts {
    fn default() -> Self {
        Self {
            fajr: true,
            dhuhr: true,
            asr: true,
            maghrib: true,
            isha: true,
        }
    }
}

impl PrayerAlerts {
    pub fn enabled(&self, prayer: &str) -> bool {
        match prayer {
            "Fajr" => self.fajr,
            "Dhuhr" => self.dhuhr,
            "Asr" => self.asr,
            "Maghrib" => self.maghrib,
            "Isha" => self.isha,
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub location: Option<Location>,
    /// AlAdhan `method` id.
    pub calculation_method: u32,
    /// Asr juristic school: 0 = Standard (Shafi/Maliki/Hanbali), 1 = Hanafi.
    pub asr_school: u8,
    /// Minutes before each prayer to send a reminder; 0 turns it off.
    pub pre_alert_minutes: u32,
    pub prayer_alerts: PrayerAlerts,
    pub use_24_hour: bool,
    pub start_with_system: bool,
    /// Closing the window hides it to the tray instead of quitting.
    pub minimize_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            location: None,
            calculation_method: 3, // Muslim World League
            asr_school: 0,
            pre_alert_minutes: 10,
            prayer_alerts: PrayerAlerts::default(),
            use_24_hour: false,
            start_with_system: false,
            minimize_to_tray: true,
        }
    }
}

impl Settings {
    /// True when both settings produce the same timetable.
    pub fn same_times(&self, other: &Settings) -> bool {
        self.location == other.location
            && self.calculation_method == other.calculation_method
            && self.asr_school == other.asr_school
    }
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("no config directory: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir.join("settings.json"))
}

/// Reads settings from disk. A missing or corrupt file yields defaults rather
/// than an error, so the app can always start.
pub fn load(app: &AppHandle) -> Settings {
    let Ok(raw) = config_path(app).and_then(|p| std::fs::read_to_string(p).map_err(|e| e.to_string()))
    else {
        return Settings::default();
    };
    // Windows editors often save JSON with a UTF-8 BOM, which serde_json rejects.
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
        eprintln!("settings.json unreadable ({e}); using defaults");
        Settings::default()
    })
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = config_path(app)?;
    let raw = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, raw).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
