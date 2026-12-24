//! Global shortcut of the window and the launch at login.
//!
//! @see https://v2.tauri.app/plugin/global-shortcut/
//! @see https://v2.tauri.app/plugin/autostart/

use std::{
    env,
    path::Path,
    sync::{Mutex, PoisonError},
};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{
    Code, Error, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{error::AppError, store, window};

/// Smallest number of modifier keys in a shortcut.
const MIN_MODIFIERS: usize = 2;

/// Modifier keys with their symbols, in the order of the macOS menus.
const SYMBOLS: [(Modifiers, char); 4] = [
    (Modifiers::CONTROL, '⌃'),
    (Modifiers::ALT, '⌥'),
    (Modifiers::SHIFT, '⇧'),
    (Modifiers::SUPER, '⌘'),
];

/// Shortcut that shows and hides the window. It is empty until the start of the app.
static CURRENT: Mutex<Option<Shortcut>> = Mutex::new(None);

/// State of the settings for the window.
#[derive(Serialize)]
pub struct Settings {
    /// Symbols of the shortcut.
    shortcut: String,
    /// Whether the system has given the shortcut to the app.
    has_shortcut: bool,
    is_launched_at_login: bool,
}

/// Returns the shortcut that is used until the user chooses another one.
fn default_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
        Code::KeyP,
    )
}

/// Returns the letter or the digit of a key.
fn key_label(key: Code) -> Option<String> {
    let name = key.to_string();
    name.strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .map(Into::into)
}

/// Reads a shortcut from its text form, or returns nothing if the shortcut is not allowed.
fn parse(text: &str) -> Option<Shortcut> {
    let shortcut: Shortcut = text.parse().ok()?;
    let modifiers = SYMBOLS
        .iter()
        .filter(|(modifier, _)| shortcut.mods.contains(*modifier))
        .count();
    let is_allowed = modifiers >= MIN_MODIFIERS
        && shortcut
            .mods
            .intersects(Modifiers::CONTROL | Modifiers::ALT)
        && key_label(shortcut.key).is_some();
    is_allowed.then_some(shortcut)
}

/// Returns the symbols of a shortcut.
fn label(shortcut: Shortcut) -> String {
    SYMBOLS
        .iter()
        .filter(|(modifier, _)| shortcut.mods.contains(*modifier))
        .map(|(_, symbol)| symbol.to_string())
        .chain(key_label(shortcut.key))
        .collect()
}

/// Binds a shortcut to the action that shows and hides the window.
fn register(app: &AppHandle, shortcut: Shortcut) -> Result<(), Error> {
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                window::toggle(app);
            }
        })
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
pub fn start(app: &AppHandle) {
    let saved = store::load_shortcut().unwrap_or_else(|error| {
        eprintln!("Failed to read the settings: {error:?}");
        None
    });
    let shortcut = saved
        .and_then(|text| parse(&text))
        .unwrap_or_else(default_shortcut);
    if let Err(error) = register(app, shortcut) {
        eprintln!("Global shortcut {shortcut} is not available: {error}");
    }
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some(shortcut);
    if !cfg!(debug_assertions) {
        refresh_launch_at_login(app);
    }
}

/// Returns the state of the settings.
#[tauri::command(async)]
pub fn get_settings(app: AppHandle) -> Settings {
    let shortcut = CURRENT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or_else(default_shortcut);
    Settings {
        shortcut: label(shortcut),
        has_shortcut: app.global_shortcut().is_registered(shortcut),
        is_launched_at_login: app.autolaunch().is_enabled().unwrap_or(false),
    }
}

/// Replaces the global shortcut.
///
/// - rejects a shortcut that is not allowed or is taken
/// - saves the new shortcut and releases it if this fails
/// - releases the previous shortcut
#[tauri::command(async)]
pub fn set_shortcut(app: AppHandle, shortcut: &str) -> Result<(), AppError> {
    let next = parse(shortcut).ok_or(AppError::ShortcutNotAllowed)?;
    let shortcuts = app.global_shortcut();
    let mut current = CURRENT.lock().unwrap_or_else(PoisonError::into_inner);
    if shortcuts.is_registered(next) {
        return Ok(());
    }
    register(&app, next).map_err(|_| AppError::ShortcutTaken)?;
    if let Err(error) = store::save_shortcut(&next.to_string()) {
        shortcuts.unregister(next).map_err(AppError::other)?;
        return Err(error);
    }
    if let Some(previous) = current.replace(next)
        && shortcuts.is_registered(previous)
        && previous != next
    {
        shortcuts.unregister(previous).map_err(AppError::other)?;
    }
    Ok(())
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
    fn allows_only_shortcuts_with_two_modifiers_and_a_letter_or_a_digit() {
        assert_eq!(label(default_shortcut()), "⌃⌥⌘P");
        assert_eq!(label(parse("Alt+Super+Digit5").unwrap()), "⌥⌘5");
        assert!(parse("Shift+Super+KeyL").is_none());
        assert!(parse("Super+KeyC").is_none());
        assert!(parse("Control+Alt+Escape").is_none());
        assert!(parse("Control+Alt").is_none());
    }

    #[test]
    fn recognizes_temporary_paths() {
        let is_temporary = |path: &str| is_temporary(Path::new(path));
        assert!(is_temporary("/Volumes/Skarb/Skarb.app"));
        assert!(is_temporary(
            "/private/var/folders/a/AppTranslocation/b/Skarb.app"
        ));
        assert!(!is_temporary("/Applications/Skarb.app"));
    }

    #[test]
    fn reads_the_text_that_it_saves() {
        let shortcut = default_shortcut();
        assert_eq!(parse(&shortcut.to_string()), Some(shortcut));
    }
}
