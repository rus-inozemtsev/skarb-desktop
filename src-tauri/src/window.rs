//! @see https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html
//! @see https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html#method.from_config
//! @see https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html#method.initialization_script
//! @see https://docs.rs/tauri/latest/tauri/enum.DragDropEvent.html

use std::{
    mem,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindowBuilder, Window};

use crate::messages::TEXTS;

/// Label of the only window.
pub const LABEL: &str = "main";

/// Event that tells the window that files were dropped on it.
const DROP_EVENT: &str = "files-dropped";

/// Paths of the files that were dropped last. The window never receives or sends paths.
static DROPPED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Position of the pointer on the page, in logical pixels.
#[derive(Clone, Serialize)]
struct Position {
    x: f64,
    y: f64,
}

/// Remembers the dropped files and tells the window where they were dropped.
///
/// - takes the position as it is, because macOS reports it in logical pixels
pub fn drop_files(window: &Window, paths: &[PathBuf], position: PhysicalPosition<f64>) {
    *DROPPED.lock().unwrap_or_else(PoisonError::into_inner) = paths.to_vec();
    let PhysicalPosition { x, y } = position;
    if let Err(error) = window.emit(DROP_EVENT, Position { x, y }) {
        eprintln!("Failed to notify the window: {error}");
    }
}

/// Returns the paths of the dropped files and forgets them.
pub fn take_dropped() -> Vec<PathBuf> {
    mem::take(&mut *DROPPED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Creates the hidden window from the settings of the app and tells the page the language.
///
/// Call it when the data that the commands of the window read is ready.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app, config)?
            .initialization_script(format!("window.SKARB_LANGUAGE = {:?};", TEXTS.language))
            .build()?;
    }
    Ok(())
}

/// Shows the window and moves the focus to it.
pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let result = app
        .show()
        .and_then(|_| window.unminimize())
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus());
    if let Err(error) = result {
        eprintln!("Failed to show the window: {error}");
    }
}

/// Hides the app and returns the focus to the previous one.
pub fn hide(app: &AppHandle) {
    if let Err(error) = app.hide() {
        eprintln!("Failed to hide the window: {error}");
    }
}

/// Shows the window, or hides it if it has the focus.
pub fn toggle(app: &AppHandle) {
    let is_focused = app
        .get_webview_window(LABEL)
        .is_some_and(|window| window.is_focused().unwrap_or(false));
    if is_focused {
        hide(app);
    } else {
        show(app);
    }
}
