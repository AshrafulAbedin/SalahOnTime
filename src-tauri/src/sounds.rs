//! The user's own MP3 alert sounds: up to three files in the app data folder.
//! Adding a fourth drops the oldest. The window plays them; Windows
//! notifications can only play the built-in sounds.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

use crate::settings::{self, CustomSound, Settings, MAX_CUSTOM_SOUNDS};
use crate::state::AppState;

/// Prefix of a sound setting that names one of the user's MP3s.
pub const CUSTOM: &str = "custom:";
/// Largest MP3 accepted.
const MAX_BYTES: usize = 20 * 1024 * 1024;

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("no data directory: {e}"))?
        .join("sounds");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Ids are generated here and are digits only, so they are safe in a path.
fn file(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("unknown sound".into());
    }
    Ok(dir(app)?.join(format!("{id}.mp3")))
}

pub fn read(app: &AppHandle, id: &str) -> Result<Vec<u8>, String> {
    std::fs::read(file(app, id)?).map_err(|e| format!("cannot read sound: {e}"))
}

/// Saves a new MP3, dropping the oldest when there are already three.
pub fn add(app: &AppHandle, name: String, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("The file is empty.".into());
    }
    if bytes.len() > MAX_BYTES {
        return Err("The file is too large; use an MP3 under 20 MB.".into());
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        .to_string();
    std::fs::write(file(app, &id)?, bytes).map_err(|e| format!("cannot save sound: {e}"))?;

    update(app, |s| {
        s.custom_sounds.push(CustomSound { id, name });
        let mut dropped = Vec::new();
        while s.custom_sounds.len() > MAX_CUSTOM_SOUNDS {
            dropped.push(s.custom_sounds.remove(0));
        }
        dropped
    })
}

pub fn remove(app: &AppHandle, id: &str) -> Result<(), String> {
    update(app, |s| {
        let (gone, kept) = s.custom_sounds.drain(..).partition(|c| c.id == id);
        s.custom_sounds = kept;
        gone
    })
}

/// Applies `change`, deletes the files of the sounds it returns, points any
/// setting that used them back at the defaults, then saves and publishes.
fn update(app: &AppHandle, change: impl FnOnce(&mut Settings) -> Vec<CustomSound>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = {
        let mut inner = state.lock();
        let mut settings = inner.settings.clone();
        let removed = change(&mut settings);
        let defaults = Settings::default();
        for sound in &removed {
            let key = format!("{CUSTOM}{}", sound.id);
            if settings.prayer_sound == key {
                settings.prayer_sound = defaults.prayer_sound.clone();
            }
            if settings.reminder_sound == key {
                settings.reminder_sound = defaults.reminder_sound.clone();
            }
            if let Ok(path) = file(app, &sound.id) {
                let _ = std::fs::remove_file(path);
            }
        }
        inner.set_settings(settings.clone());
        settings
    };
    settings::save(app, &settings)?;
    crate::publish(app);
    Ok(())
}
