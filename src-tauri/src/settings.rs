//! Local configuration. A single JSON file in the OS config dir — no database.
//!
//! Windows: %APPDATA%\com.salahontime.app\settings.json
//! Linux:   ~/.config/com.salahontime.app/settings.json
//! macOS:   ~/Library/Application Support/com.salahontime.app/settings.json

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const DEFAULT_METHOD: u32 = 3; // Muslim World League

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
    pub name: String,
    #[serde(default)]
    pub timezone: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub location: Option<Location>,
    pub calculation_method: u32,
    pub notifications_enabled: bool,
    pub start_with_system: bool,
    pub minimize_to_tray: bool,
    /// 12-hour clock when false.
    pub use_24_hour: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            location: None,
            calculation_method: DEFAULT_METHOD,
            notifications_enabled: true,
            start_with_system: false,
            minimize_to_tray: true,
            use_24_hour: false,
        }
    }
}

impl Settings {
    /// True once the user has picked a location — the app is past onboarding.
    pub fn is_configured(&self) -> bool {
        self.location.is_some()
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
/// than an error — the app must always be able to start.
pub fn load(app: &AppHandle) -> Settings {
    let Ok(path) = config_path(app) else {
        return Settings::default();
    };
    match std::fs::read_to_string(&path) {
        // Editors on Windows happily save JSON with a UTF-8 BOM, which
        // serde_json refuses to parse. Strip it before reading.
        Ok(raw) => serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
            eprintln!("settings.json unreadable ({e}); falling back to defaults");
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = config_path(app)?;
    let raw = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, raw).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
