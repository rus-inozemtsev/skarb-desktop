//! Global shortcut of the window and the launch at login.
//!
//! @see https://github.com/rus-inozemtsev/plotno-desktop#global-shortcuts
//! @see https://v2.tauri.app/plugin/autostart/

use std::{env, path::Path};

use plotno_desktop::shortcuts::{self, Action, Error, Options, Storage};
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::{error::AppError, window};

/// Id of the action with the shortcut.
const SHORTCUT: &str = "shortcut";

/// Settings of the global shortcut.
static SHORTCUTS: Options = Options {
    actions: &[Action {
        id: SHORTCUT,
        key: "KeyP",
        run: window::toggle,
    }],
    storage: Storage::File("settings.json"),
    is_space_allowed: false,
    is_control_or_option_required: true,
};

/// State of the settings for the window.
#[derive(Serialize)]
pub struct Settings {
    /// Symbols of the shortcut.
    shortcut: String,
    /// Whether the system has given the shortcut to the app.
    has_shortcut: bool,
    is_launched_at_login: bool,
}

/// Checks that the app runs from a disk image or from the temporary folder of macOS.
fn is_temporary(path: &Path) -> bool {
    path.starts_with("/Volumes")
        || path
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation")
}

/// Updates the path of the app in the item of the launch at login, if it is on and the path is permanent.
fn refresh_launch_at_login(app: &AppHandle) {
    let launcher = app.autolaunch();
    if env::current_exe().is_ok_and(|path| !is_temporary(&path))
        && launcher.is_enabled().unwrap_or(false)
        && let Err(error) = launcher.enable()
    {
        eprintln!("Failed to update the launch at login: {error}");
    }
}

/// Applies the settings at the start of the app.
///
/// - registers the saved shortcut or the default one
/// - updates the item of the launch at login in a release build
pub fn start(app: &AppHandle) -> Result<(), Error> {
    shortcuts::start(app, &SHORTCUTS)?;
    if !cfg!(debug_assertions) {
        refresh_launch_at_login(app);
    }
    Ok(())
}

/// Returns the state of the settings.
#[tauri::command(async)]
pub fn get_settings(app: AppHandle) -> Settings {
    Settings {
        shortcut: shortcuts::label(&app, SHORTCUT).unwrap_or_default(),
        has_shortcut: shortcuts::is_registered(&app, SHORTCUT),
        is_launched_at_login: app.autolaunch().is_enabled().unwrap_or(false),
    }
}

/// Replaces the global shortcut.
///
/// - rejects a shortcut that is not allowed or is taken
/// - registers and saves the new shortcut
/// - releases the previous one
#[tauri::command(async)]
pub fn set_shortcut(app: AppHandle, shortcut: &str) -> Result<(), AppError> {
    Ok(shortcuts::change(&app, SHORTCUT, shortcut)?)
}

/// Turns the launch at login on or off.
#[tauri::command(async)]
pub fn set_launch_at_login(app: AppHandle, is_enabled: bool) -> Result<(), AppError> {
    let launcher = app.autolaunch();
    if is_enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(AppError::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_temporary_paths() {
        let is_temporary = |path: &str| is_temporary(Path::new(path));
        assert!(is_temporary("/Volumes/Skarb/Skarb.app"));
        assert!(is_temporary(
            "/private/var/folders/a/AppTranslocation/b/Skarb.app"
        ));
        assert!(!is_temporary("/Applications/Skarb.app"));
    }
}
