//! Self-update from GitHub Releases.
//!
//! The app asks the `latest.json` of the newest release (see `plugins.updater`
//! in tauri.conf.json) whether a newer version exists. Each update is signed
//! in CI with the private key; the app holds the public key and refuses
//! anything it didn't sign. Nothing installs without the user clicking
//! "Install": the window offers it, and the tray notifies once per version.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Give the network a moment after sign-in before the first check.
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(30);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The update found by the last check, ready to install.
#[derive(Default)]
pub struct Pending {
    update: Mutex<Option<Update>>,
    /// The version already announced in a notification, so it isn't repeated.
    notified: Mutex<Option<String>>,
}

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

impl From<&Update> for UpdateInfo {
    fn from(update: &Update) -> Self {
        Self {
            version: update.version.clone(),
            notes: update.body.clone().filter(|b| !b.trim().is_empty()),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn spawn(app: AppHandle) {
    app.manage(Pending::default());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            match check(&app).await {
                Ok(Some(info)) => announce(&app, &info),
                Ok(None) => {}
                // Offline or GitHub unreachable: try again next round.
                Err(err) => eprintln!("update check failed: {err}"),
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// Asks GitHub for a newer version and remembers it. Tells the window either way.
async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let found = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    let info = found.as_ref().map(UpdateInfo::from);
    *lock(&app.state::<Pending>().update) = found;
    let _ = app.emit_to("main", "update", &info);
    Ok(info)
}

/// One notification per new version, for when the window is closed.
fn announce(app: &AppHandle, info: &UpdateInfo) {
    let pending = app.state::<Pending>();
    let mut notified = lock(&pending.notified);
    if notified.as_deref() == Some(&info.version) {
        return;
    }
    *notified = Some(info.version.clone());
    drop(notified);
    crate::scheduler::notify(
        app,
        "Update available",
        &format!("SalahOnTime {} is ready. Open the app to install it.", info.version),
        "Default",
    );
}

/// The update found so far, for a window that opens after the check ran.
#[tauri::command]
pub fn pending_update(pending: State<Pending>) -> Option<UpdateInfo> {
    lock(&pending.update).as_ref().map(UpdateInfo::from)
}

/// "Check for updates" in System settings.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    check(&app).await
}

/// Downloads, verifies and runs the new installer, then restarts. On Windows
/// the installer closes this process itself, so this may never return.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = lock(&app.state::<Pending>().update)
        .clone()
        .ok_or("There is no update to install.")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}
