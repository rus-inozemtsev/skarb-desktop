//! @see https://v2.tauri.app/plugin/updater/
//! @see https://docs.rs/tauri/latest/tauri/struct.AppHandle.html#method.restart

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::{sleep, spawn},
    time::Duration,
};

use tauri::{AppHandle, async_runtime::block_on};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{error::AppError, messages::TEXTS, tray, window};

/// Interval between background checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Whether a new version was found.
static AVAILABLE: AtomicBool = AtomicBool::new(false);

/// Returns true if a new version was found.
pub fn is_available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

/// Looks for a new version.
fn find(app: &AppHandle) -> Result<Option<Update>, AppError> {
    let updater = app.updater().map_err(AppError::other)?;
    let update = block_on(updater.check()).map_err(AppError::other)?;
    AVAILABLE.store(update.is_some(), Ordering::Relaxed);
    Ok(update)
}

/// Looks for new versions in the background.
///
/// - checks for a new version at launch and then at every interval
/// - updates the menu and the window
/// - opens the window when a new version appears
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    spawn(move || {
        loop {
            let was_available = is_available();
            match find(&app) {
                Ok(update) => {
                    tray::refresh(&app);
                    window::refresh(&app);
                    if update.is_some() && !was_available {
                        window::show(&app);
                    }
                }
                Err(error) => eprintln!("Failed to check for updates: {error:?}"),
            }
            sleep(CHECK_INTERVAL);
        }
    });
}

/// Installs a new version if there is one.
///
/// - returns a message if the version is the latest
/// - downloads and installs the new version
/// - restarts the app
pub fn install(app: &AppHandle) -> Result<Option<&'static str>, AppError> {
    let Some(update) = find(app)? else {
        return Ok(Some(TEXTS.up_to_date));
    };
    block_on(update.download_and_install(|_, _| {}, || {})).map_err(AppError::other)?;
    app.restart()
}
