//! @see https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindow.html

use tauri::{AppHandle, Manager};

/// Label of the only window.
const LABEL: &str = "main";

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
