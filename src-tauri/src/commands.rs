//! @see https://v2.tauri.app/develop/calling-rust/#async-commands

use tauri::AppHandle;
use zeroize::Zeroizing;

use crate::{
    account,
    config::SKARB_URL,
    error::AppError,
    open_url, service,
    session::{self, Summary},
    window,
};

type Result<T> = std::result::Result<T, AppError>;

/// Checks that the user is signed in and has a vault.
#[tauri::command(async)]
pub fn check() -> Result<()> {
    service::load_vault().map(|_| ())
}

/// Signs the user in through the browser and returns to the window.
#[tauri::command(async)]
pub fn sign_in(app: AppHandle) -> Result<()> {
    account::sign_in(open_url)?;
    window::show(&app);
    Ok(())
}

/// Locks the vault and signs the user out.
#[tauri::command(async)]
pub fn sign_out() -> Result<()> {
    session::lock();
    account::sign_out()
}

/// Opens the vault with the master password.
#[tauri::command(async)]
pub fn unlock(password: String) -> Result<Summary> {
    session::unlock(&Zeroizing::new(password))
}

/// Loads the entries of the open vault again.
#[tauri::command(async)]
pub fn refresh() -> Result<Summary> {
    session::refresh()
}

/// Locks the vault.
#[tauri::command]
pub fn lock() {
    session::lock();
}

/// Postpones the automatic lock.
#[tauri::command]
pub fn touch() {
    session::touch();
}

/// Copies the password of an entry.
#[tauri::command]
pub fn copy_password(id: &str) -> Result<()> {
    session::copy_password(id)
}

/// Copies the login of an entry.
#[tauri::command]
pub fn copy_login(id: &str) -> Result<()> {
    session::copy_login(id)
}

/// Hides the window and returns the focus to the previous app.
#[tauri::command]
pub fn hide(app: AppHandle) {
    window::hide(&app);
}

/// Opens the website, where entries are created and changed.
#[tauri::command(async)]
pub fn open_website() -> Result<()> {
    open_url(SKARB_URL)
}
