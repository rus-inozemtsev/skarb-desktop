//! @see https://v2.tauri.app/develop/calling-rust/#async-commands

use serde::Serialize;
use tauri::AppHandle;
use zeroize::Zeroizing;

use crate::{
    account,
    config::SKARB_URL,
    crypto::Entry,
    error::AppError,
    open_url,
    session::{self, EntryDetails, EntryVersion, Summary},
    store, sync, updates, window,
};

type Result<T> = std::result::Result<T, AppError>;

/// State of the app at the start.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// This computer has no vault, and the user is not signed in.
    New,
    /// The vault is only in the account.
    Remote,
    /// This computer has a vault.
    Locked,
}

/// Finds out where the vault is, without a connection to the account.
#[tauri::command(async)]
pub fn get_status() -> Result<Status> {
    if store::exists()? {
        Ok(Status::Locked)
    } else if account::is_signed_in()? {
        Ok(Status::Remote)
    } else {
        Ok(Status::New)
    }
}

/// Checks that the user is signed in.
#[tauri::command(async)]
pub fn is_signed_in() -> Result<bool> {
    account::is_signed_in()
}

/// Signs the user in through the browser and returns to the window.
#[tauri::command(async)]
pub fn sign_in(app: AppHandle) -> Result<()> {
    account::sign_in(open_url)?;
    window::show(&app);
    Ok(())
}

/// Signs the user out. The vault stays on this computer.
#[tauri::command(async)]
pub fn sign_out() -> Result<()> {
    account::sign_out()
}

/// Creates a vault on this computer.
#[tauri::command(async)]
pub fn create(password: String) -> Result<Summary> {
    session::create(&Zeroizing::new(password))
}

/// Opens the vault with the master password.
#[tauri::command(async)]
pub fn unlock(password: String) -> Result<Summary> {
    session::unlock(&Zeroizing::new(password), sync::find_account_vault)
}

/// Changes the master password of a vault that is not in an account.
#[tauri::command(async)]
pub fn change_password(current: String, next: String) -> Result<()> {
    session::change_password(&Zeroizing::new(current), &Zeroizing::new(next))
}

/// Deletes the vault from this computer.
#[tauri::command(async)]
pub fn forget() -> Result<()> {
    session::forget()
}

/// Downloads the vault of the account to this computer.
#[tauri::command(async)]
pub fn download() -> Result<()> {
    sync::download()
}

/// Synchronizes the open vault with the account.
#[tauri::command(async)]
pub fn sync_vault() -> Result<Summary> {
    sync::sync()?;
    session::summarize()
}

/// Joins the open vault with the vault of the account.
#[tauri::command(async)]
pub fn join(password: String) -> Result<Summary> {
    sync::join(&Zeroizing::new(password))?;
    session::summarize()
}

/// Returns the open vault.
#[tauri::command]
pub fn get_summary() -> Result<Summary> {
    session::summarize()
}

/// Returns all fields of an entry with its version for the form.
#[tauri::command]
pub fn get_entry(id: &str) -> Result<EntryDetails> {
    session::get_entry(id)
}

/// Saves an entry on this computer and returns its identifier.
#[tauri::command(async)]
pub fn save_entry(edited: Option<EntryVersion>, entry: Entry) -> Result<String> {
    session::save_entry(edited, &entry)
}

/// Deletes an entry from this computer.
#[tauri::command(async)]
pub fn delete_entry(id: &str) -> Result<()> {
    session::delete_entry(id)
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

/// Opens the website.
#[tauri::command(async)]
pub fn open_website() -> Result<()> {
    open_url(SKARB_URL)
}

/// Returns the number of the new version, if one was found.
#[tauri::command]
pub fn get_update() -> Option<String> {
    updates::available()
}

/// Installs the new version and restarts the app.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    updates::install(&app).await
}
