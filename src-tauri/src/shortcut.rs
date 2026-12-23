//! @see https://v2.tauri.app/plugin/global-shortcut/
//! @see https://docs.rs/tauri/latest/tauri/path/struct.PathResolver.html#method.app_config_dir

use std::{fs, path::PathBuf, sync::Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::{error::AppError, messages::TEXTS, save_page, tray};

/// Name of the settings file.
const FILE_NAME: &str = "settings.json";

/// Smallest number of modifier keys in a shortcut.
const MIN_MODIFIERS: usize = 2;

/// Modifier keys with their symbols, in the order of the macOS menus.
const SYMBOLS: [(Modifiers, char); 4] = [
    (Modifiers::CONTROL, '⌃'),
    (Modifiers::ALT, '⌥'),
    (Modifiers::SHIFT, '⇧'),
    (Modifiers::SUPER, '⌘'),
];

/// Settings that are kept between launches.
#[derive(Serialize, Deserialize)]
struct Settings {
    shortcut: String,
}

/// Shortcut that saves the page.
pub struct CurrentShortcut(Mutex<Shortcut>);

/// Returns the shortcut that is used until the user chooses another one.
fn default_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
        Code::KeyL,
    )
}

/// Returns the letter or the digit of a key.
fn key_label(key: Code) -> Option<String> {
    let name = key.to_string();
    name.strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .map(Into::into)
}

/// Reads a shortcut from its text form. Returns nothing if the shortcut is not allowed.
fn parse(text: &str) -> Option<Shortcut> {
    let shortcut: Shortcut = text.parse().ok()?;
    let modifiers = SYMBOLS
        .iter()
        .filter(|(modifier, _)| shortcut.mods.contains(*modifier))
        .count();
    (modifiers >= MIN_MODIFIERS && key_label(shortcut.key).is_some()).then_some(shortcut)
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

/// Returns the path of the settings file.
fn settings_path(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_config_dir()
        .map(|folder| folder.join(FILE_NAME))
        .map_err(AppError::other)
}

/// Reads the saved shortcut.
fn load(app: &AppHandle) -> Option<Shortcut> {
    let file = fs::read(settings_path(app).ok()?).ok()?;
    let settings: Settings = serde_json::from_slice(&file).ok()?;
    parse(&settings.shortcut)
}

/// Writes the shortcut to the settings file.
fn store(app: &AppHandle, shortcut: Shortcut) -> Result<(), AppError> {
    let path = settings_path(app)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(AppError::other)?;
    }
    let settings = Settings {
        shortcut: shortcut.to_string(),
    };
    let text = serde_json::to_vec_pretty(&settings).map_err(AppError::other)?;
    fs::write(path, text).map_err(AppError::other)
}

/// Binds a shortcut to the action that saves the page.
fn register(app: &AppHandle, shortcut: Shortcut) -> Result<(), AppError> {
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                save_page(app);
            }
        })
        .map_err(AppError::other)
}

/// Registers the saved shortcut or the default one.
pub fn start(app: &AppHandle) {
    let shortcut = load(app).unwrap_or_else(default_shortcut);
    if let Err(error) = register(app, shortcut) {
        eprintln!("Global shortcut {shortcut} is not available: {error:?}");
    }
    app.manage(CurrentShortcut(Mutex::new(shortcut)));
}

/// Returns the current shortcut.
pub fn current(app: &AppHandle) -> Shortcut {
    *app.state::<CurrentShortcut>().0.lock().unwrap()
}

/// Returns the symbols of the current shortcut.
pub fn current_label(app: &AppHandle) -> String {
    label(current(app))
}

/// Replaces the shortcut.
///
/// - checks the new shortcut
/// - registers it and releases the previous one
/// - saves it and shows it in the menu
/// - returns the text of the error if the shortcut is not allowed or is taken
pub fn change(app: &AppHandle, text: &str) -> Result<(), String> {
    let next = parse(text).ok_or(TEXTS.invalid_shortcut)?;
    let state = app.state::<CurrentShortcut>();
    let mut current = state.0.lock().unwrap();
    if app.global_shortcut().is_registered(next) {
        return Ok(());
    }
    register(app, next).map_err(|_| TEXTS.busy_shortcut)?;
    if let Err(error) = app.global_shortcut().unregister(*current) {
        eprintln!("Failed to release the shortcut {}: {error}", *current);
    }
    *current = next;
    drop(current);
    tray::refresh(app);
    store(app, next).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_safe_shortcuts() {
        assert_eq!(label(default_shortcut()), "⌃⌥⌘L");
        assert_eq!(label(parse("Shift+Super+Digit5").unwrap()), "⇧⌘5");
        assert!(parse("Super+KeyC").is_none());
        assert!(parse("Control+Alt+Escape").is_none());
        assert_eq!(
            parse(&default_shortcut().to_string()),
            Some(default_shortcut())
        );
    }
}
