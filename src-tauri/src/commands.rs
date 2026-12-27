//! @see https://v2.tauri.app/develop/calling-rust/#async-commands
//! @see https://docs.rs/tauri-plugin-dialog/latest/tauri_plugin_dialog/struct.FileDialogBuilder.html

use std::{fs, path::PathBuf};

use serde::Serialize;
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};
use zeroize::Zeroizing;

use crate::{
    account,
    config::{DOCS_ORIGIN, DOCS_PATH, SKARB_URL},
    crypto::Entry,
    error::AppError,
    messages::TEXTS,
    open_url,
    profile::{self, SyncInfo},
    session::{self, EntryDetails, EntryVersion, FileSummary, MAX_FILE_SIZE, Summary},
    store,
    sync::{self, HintSource},
    window,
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

/// Returns the state of the synchronization for the settings.
#[tauri::command(async)]
pub fn get_sync_info() -> Result<SyncInfo> {
    profile::describe()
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
pub fn create(password: String, hint: &str) -> Result<Summary> {
    session::create(&Zeroizing::new(password), hint)
}

/// Returns the hint of a master password.
#[tauri::command(async)]
pub fn get_hint(source: HintSource) -> Result<Option<String>> {
    sync::find_hint(source)
}

/// Opens the vault with the master password.
#[tauri::command(async)]
pub fn unlock(password: String) -> Result<Summary> {
    session::unlock(&Zeroizing::new(password), sync::find_account_vault)
}

/// Changes the master password on this computer and in the account that has the vault.
#[tauri::command(async)]
pub fn change_password(current: String, next: String, hint: &str) -> Result<()> {
    sync::change_password(&Zeroizing::new(current), &Zeroizing::new(next), hint)
}

/// Deletes the vault from this computer.
#[tauri::command(async)]
pub fn forget() -> Result<()> {
    session::forget()
}

/// Deletes the vault from the account and keeps it on this computer.
#[tauri::command(async)]
pub fn delete_account_vault() -> Result<()> {
    sync::delete_account_vault()
}

/// Deletes the vault from the account and from this computer.
#[tauri::command(async)]
pub fn delete_everywhere() -> Result<()> {
    sync::delete_everywhere()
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

/// Returns the files of an entry.
#[tauri::command]
pub fn get_files(entry_id: &str) -> Result<Vec<FileSummary>> {
    session::list_files(entry_id)
}

/// Adds files from the disk to an entry and returns their number.
///
/// - rejects folders and files that are too large before reading anything
/// - encrypts each file and adds it to the entry
fn attach_paths(entry_id: &str, paths: &[PathBuf]) -> Result<usize> {
    for path in paths {
        let metadata = fs::metadata(path).map_err(AppError::other)?;
        if !metadata.is_file() {
            return Err(AppError::NotAFile);
        }
        if metadata.len() > MAX_FILE_SIZE {
            return Err(AppError::FileTooLarge);
        }
    }
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let bytes = Zeroizing::new(fs::read(path).map_err(AppError::other)?);
        session::add_file(entry_id, name.into_owned(), &bytes)?;
    }
    Ok(paths.len())
}

/// Adds files that the user chooses in the system window to an entry, and returns their number.
#[tauri::command(async)]
pub fn attach_files(window: WebviewWindow, entry_id: &str) -> Result<usize> {
    let dialog = window.dialog().file().set_parent(&window);
    let paths = dialog
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(FilePath::into_path)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(AppError::other)?;
    attach_paths(entry_id, &paths)
}

/// Adds the files that the user has just dropped on the window to an entry, and returns their number.
#[tauri::command(async)]
pub fn attach_dropped(entry_id: &str) -> Result<usize> {
    attach_paths(entry_id, &window::take_dropped())
}

/// Saves a decrypted file where the user chooses, and returns false if the user cancels.
#[tauri::command(async)]
pub fn save_file(window: WebviewWindow, id: &str) -> Result<bool> {
    let name = session::get_file_name(id)?;
    let dialog = window.dialog().file().set_parent(&window);
    let chosen = dialog.set_file_name(name).blocking_save_file();
    let Some(path) = chosen.map(FilePath::into_path) else {
        return Ok(false);
    };
    store::export(&path.map_err(AppError::other)?, &session::read_file(id)?)?;
    Ok(true)
}

/// Deletes a file from this computer.
#[tauri::command(async)]
pub fn delete_file(id: &str) -> Result<()> {
    session::delete_file(id)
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

/// Opens the website in the language of the app.
#[tauri::command(async)]
pub fn open_website() -> Result<()> {
    open_url(&format!("{SKARB_URL}{}", TEXTS.path))
}

/// Opens the documentation in the language of the app.
#[tauri::command(async)]
pub fn open_docs() -> Result<()> {
    open_url(&format!("{DOCS_ORIGIN}{}{DOCS_PATH}", TEXTS.path))
}
