//! @see https://v2.tauri.app/plugin/global-shortcut/
//! @see https://v2.tauri.app/plugin/window-state/
//! @see https://docs.rs/tauri/latest/tauri/enum.RunEvent.html
//! @see https://docs.rs/tauri/latest/tauri/path/struct.PathResolver.html#method.app_data_dir
//! @see https://ss64.com/mac/open.html

mod account;
mod bridge;
mod callback;
mod clipboard;
mod commands;
mod config;
mod crypto;
mod error;
mod http;
mod installer;
mod keychain;
mod menu;
mod native_host;
mod peer;
mod profile;
mod service;
mod session;
mod sites;
mod store;
mod sync;
mod window;

use std::{
    process::{Command, exit},
    thread,
    time::Duration,
};

use tauri::{AppHandle, DragDropEvent, Emitter, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{
    Builder, Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};
use tauri_plugin_window_state::StateFlags;

use crate::error::AppError;

/// Interval between checks of the activity of the user.
const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(5);

/// Properties of the window that the app restores at the start.
const WINDOW_STATE: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

/// Language of the messages about the installation and the updates.
const LANGUAGE: &str = "en";

/// Event that tells the window that the vault was locked.
const LOCKED_EVENT: &str = "locked";

/// Settings of the updates.
const UPDATES: plotno_updater::Options = plotno_updater::Options {
    windows: &[window::LABEL],
    language: || LANGUAGE,
    show_window: window::show,
    website: None,
};

/// Returns the global shortcut that shows and hides the window.
fn get_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER),
        Code::KeyP,
    )
}

/// Opens an address in the default browser.
fn open_url(url: &str) -> Result<(), AppError> {
    let status = Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(AppError::other)?;
    if status.success() {
        Ok(())
    } else {
        Err(AppError::other("the browser did not open"))
    }
}

/// Starts a thread that locks the vault when the user is inactive.
fn watch_activity(app: AppHandle) {
    thread::spawn(move || {
        loop {
            thread::sleep(IDLE_CHECK_INTERVAL);
            if session::lock_if_idle()
                && let Err(error) = app.emit(LOCKED_EVENT, ())
            {
                eprintln!("Failed to notify the window: {error}");
            }
        }
    });
}

fn main() {
    if native_host::is_requested() {
        if let Err(error) = native_host::run() {
            eprintln!("Failed to answer the browser: {error:?}");
            exit(1);
        }
        return;
    }
    plotno_updater::attach(tauri::Builder::default(), UPDATES)
        .menu(menu::create)
        .on_menu_event(menu::handle)
        .plugin(Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(WINDOW_STATE)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::get_sync_info,
            commands::is_signed_in,
            commands::sign_in,
            commands::sign_out,
            commands::create,
            commands::get_hint,
            commands::unlock,
            commands::change_password,
            commands::forget,
            commands::download,
            commands::sync_vault,
            commands::join,
            commands::get_summary,
            commands::get_entry,
            commands::save_entry,
            commands::delete_entry,
            commands::get_files,
            commands::attach_files,
            commands::attach_dropped,
            commands::save_file,
            commands::delete_file,
            commands::lock,
            commands::touch,
            commands::copy_password,
            commands::copy_login,
            commands::hide,
            commands::open_website,
            commands::open_docs,
        ])
        .setup(|app| {
            if installer::move_to_applications(app.handle(), LANGUAGE) {
                exit(0);
            }
            store::set_directory(tauri::Manager::path(app).app_data_dir()?);
            watch_activity(app.handle().clone());
            bridge::start(app.handle().clone());
            if let Err(error) = native_host::register() {
                eprintln!("Failed to register the app in Chrome: {error:?}");
            }
            let shortcut = get_shortcut();
            let registration =
                app.global_shortcut()
                    .on_shortcut(shortcut, |app, _shortcut, event| {
                        if event.state() == ShortcutState::Pressed {
                            window::toggle(app);
                        }
                    });
            if let Err(error) = registration {
                eprintln!("Global shortcut {shortcut} is not available: {error}");
            }
            installer::offer_removal(app.handle(), LANGUAGE);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::hide(tauri::Manager::app_handle(window));
            }
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, position }) => {
                window::drop_files(window, paths, *position);
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            RunEvent::Reopen { .. } => window::show(app),
            RunEvent::Exit => {
                session::lock();
                clipboard::clear_secret();
            }
            _ => {}
        });
}
