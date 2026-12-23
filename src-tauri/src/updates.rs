//! @see https://v2.tauri.app/plugin/updater/
//! @see https://docs.rs/tauri/latest/tauri/struct.AppHandle.html#method.restart

use std::{
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use tauri::{AppHandle, Emitter, async_runtime::block_on};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::AppError;

/// Interval between background checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Event that tells the window that a new version was found.
const UPDATE_EVENT: &str = "update";

/// Number of the new version, if one was found.
static AVAILABLE: Mutex<Option<String>> = Mutex::new(None);

/// Returns the number of the new version, if one was found.
pub fn available() -> Option<String> {
    AVAILABLE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Looks for a new version and remembers its number.
async fn find(app: &AppHandle) -> Result<Option<Update>, AppError> {
    let updater = app.updater().map_err(AppError::other)?;
    let update = updater.check().await.map_err(AppError::other)?;
    *AVAILABLE.lock().unwrap_or_else(PoisonError::into_inner) =
        update.as_ref().map(|update| update.version.clone());
    Ok(update)
}

/// Looks for new versions in the background.
///
/// - checks for a new version at launch and then at every interval
/// - notifies the window about a new version
pub fn watch(app: AppHandle) {
    thread::spawn(move || {
        loop {
            match block_on(find(&app)) {
                Ok(Some(_)) => {
                    if let Err(error) = app.emit(UPDATE_EVENT, ()) {
                        eprintln!("Failed to notify the window: {error}");
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("Failed to check for updates: {error:?}"),
            }
            thread::sleep(CHECK_INTERVAL);
        }
    });
}

/// Installs a new version if there is one.
///
/// - returns if the version is the latest
/// - downloads the new version, checks its signature and installs it
/// - restarts the app
pub async fn install(app: &AppHandle) -> Result<(), AppError> {
    let Some(update) = find(app).await? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(AppError::other)?;
    app.restart()
}
