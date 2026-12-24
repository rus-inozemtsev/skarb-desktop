//! @see https://doc.rust-lang.org/std/fs/fn.rename.html
//! @see https://doc.rust-lang.org/std/os/unix/fs/trait.OpenOptionsExt.html

use std::{
    fs::{self, File, OpenOptions, Permissions},
    io::{ErrorKind, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::{crypto::Vault, error::AppError, profile::Profile};

/// Version of the file format.
const FORMAT: u32 = 2;

/// Name of the file with the vault.
const FILE: &str = "vault.json";

/// Name of the file with the name and the email of the signed-in user.
const PROFILE_FILE: &str = "profile.json";

/// Name of the file with the settings. It stays when the vault is deleted.
const SETTINGS_FILE: &str = "settings.json";

/// Name of the empty file that tells the next launch to show the window.
const RESTART_FILE: &str = "restart";

/// Name of the copy that keeps damaged entries when the key of the vault changes.
const BACKUP_FILE: &str = "vault.backup.json";

/// Directory with the encrypted contents of the files of the entries.
const FILES_DIRECTORY: &str = "files";

/// Copy of the directory with the contents that is made together with the copy of the vault.
const FILES_BACKUP_DIRECTORY: &str = "files.backup";

/// Extension of a file that is not completely written.
const TEMPORARY_EXTENSION: &str = "tmp";

/// Permissions of a file that only the user can read and write.
const PRIVATE_MODE: u32 = 0o600;

/// Directory with the files of the app.
static DIRECTORY: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Encrypted entry on this computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalItem {
    pub id: String,
    pub data: String,
    /// Latest known revision in the account, or zero if the entry is not there.
    pub revision: u32,
    /// Whether the entry has changes that are not in the account.
    pub is_changed: bool,
}

/// Deleted entry that may still exist in the account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeletedItem {
    pub id: String,
    pub revision: u32,
}

/// File of an entry on this computer. Its encrypted contents are in a separate file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFile {
    pub id: String,
    pub item_id: String,
    /// Encrypted name and size.
    pub info: String,
    /// Whether the account does not have the file yet.
    pub is_new: bool,
}

/// Contents of the file with the settings.
#[derive(Serialize, Deserialize)]
struct Settings {
    shortcut: String,
}

/// Contents of the file with the vault. All entries are encrypted.
#[derive(Clone, Serialize, Deserialize)]
pub struct Store {
    format: u32,
    /// Identifier of the user whose account has this vault.
    pub owner: Option<String>,
    pub vault: Vault,
    pub items: Vec<LocalItem>,
    pub deleted: Vec<DeletedItem>,
    #[serde(default)]
    pub files: Vec<LocalFile>,
    /// Identifiers of deleted files that may still exist in the account.
    #[serde(default)]
    pub deleted_files: Vec<String>,
}

impl Store {
    /// Creates a store without entries.
    pub fn new(vault: Vault, owner: Option<String>) -> Self {
        Self {
            format: FORMAT,
            owner,
            vault,
            items: Vec::new(),
            deleted: Vec::new(),
            files: Vec::new(),
            deleted_files: Vec::new(),
        }
    }

    /// Separates the store from the account.
    ///
    /// - marks all entries and files as new
    /// - removes files whose contents are not on this computer
    pub fn unlink(&mut self) {
        self.owner = None;
        self.deleted.clear();
        for item in &mut self.items {
            item.revision = 0;
            item.is_changed = true;
        }
        self.deleted_files.clear();
        self.files.retain(|file| has_contents(&file.id));
        for file in &mut self.files {
            file.is_new = true;
        }
    }
}

/// Sets the directory with the files of the app.
pub fn set_directory(path: PathBuf) {
    *DIRECTORY.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
}

/// Returns the path of a file of the app.
fn path(name: &str) -> Result<PathBuf, AppError> {
    DIRECTORY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|directory| directory.join(name))
        .ok_or_else(|| AppError::other("the directory of the app is not set"))
}

/// Checks that this computer has a vault.
pub fn exists() -> Result<bool, AppError> {
    path(FILE)?.try_exists().map_err(AppError::other)
}

/// Reads the vault.
///
/// - returns nothing if this computer has no vault
/// - rejects a file of a newer version of the app
pub fn load() -> Result<Option<Store>, AppError> {
    /// Part of the file that every version has.
    #[derive(Deserialize)]
    struct Header {
        format: u32,
    }

    let bytes = match fs::read(path(FILE)?) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(AppError::other(error)),
    };
    let header: Header = serde_json::from_slice(&bytes).map_err(AppError::other)?;
    if header.format > FORMAT {
        return Err(AppError::UnknownScheme);
    }
    let mut store: Store = serde_json::from_slice(&bytes).map_err(AppError::other)?;
    store.format = FORMAT;
    Ok(Some(store))
}

/// Writes a file completely or not at all.
///
/// - writes a temporary file that only the user can read
/// - waits until the data is on the disk
/// - replaces the previous file
fn write_file(target: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let temporary = target.with_added_extension(TEMPORARY_EXTENSION);
    let write = || {
        if let Some(directory) = target.parent() {
            fs::create_dir_all(directory)?;
        }
        let mut file: File = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(PRIVATE_MODE)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, target)
    };
    write().map_err(AppError::other)
}

/// Writes the vault.
pub fn save(store: &Store) -> Result<(), AppError> {
    write_json(FILE, store)
}

/// Reads a file with data in JSON, or returns nothing if there is no file.
fn read_json<T: DeserializeOwned>(name: &str) -> Result<Option<T>, AppError> {
    match fs::read(path(name)?) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(AppError::other),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(AppError::other(error)),
    }
}

/// Writes data in JSON to a file.
fn write_json(name: &str, data: &impl Serialize) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(data).map_err(AppError::other)?;
    write_file(&path(name)?, &bytes)
}

/// Reads the profile of the signed-in user, or returns nothing if there is none.
pub fn load_profile() -> Result<Option<Profile>, AppError> {
    read_json(PROFILE_FILE)
}

/// Writes the profile of the signed-in user.
pub fn save_profile(profile: &Profile) -> Result<(), AppError> {
    write_json(PROFILE_FILE, profile)
}

/// Reads the global shortcut that the user has chosen, or returns nothing if there is none.
pub fn load_shortcut() -> Result<Option<String>, AppError> {
    Ok(read_json::<Settings>(SETTINGS_FILE)?.map(|settings| settings.shortcut))
}

/// Writes the global shortcut that the user has chosen.
pub fn save_shortcut(shortcut: &str) -> Result<(), AppError> {
    write_json(
        SETTINGS_FILE,
        &Settings {
            shortcut: shortcut.to_owned(),
        },
    )
}

/// Records that the app restarts itself.
pub fn mark_restart() -> Result<(), AppError> {
    fs::write(path(RESTART_FILE)?, []).map_err(AppError::other)
}

/// Checks that the app has restarted itself, and deletes the record.
pub fn take_restart() -> bool {
    path(RESTART_FILE).is_ok_and(|path| fs::remove_file(path).is_ok())
}

/// Deletes the profile of the user.
pub fn delete_profile() -> Result<(), AppError> {
    ignore_missing(fs::remove_file(path(PROFILE_FILE)?))
}

/// Returns the path of the encrypted contents of a file.
fn contents_path(id: &str) -> Result<PathBuf, AppError> {
    let id = Uuid::parse_str(id).map_err(AppError::other)?;
    Ok(path(FILES_DIRECTORY)?.join(id.to_string()))
}

/// Checks that the encrypted contents of a file are on this computer.
pub fn has_contents(id: &str) -> bool {
    contents_path(id).is_ok_and(|path| path.exists())
}

/// Reads the encrypted contents of a file.
pub fn read_contents(id: &str) -> Result<Vec<u8>, AppError> {
    fs::read(contents_path(id)?).map_err(AppError::other)
}

/// Writes the encrypted contents of a file.
pub fn write_contents(id: &str, bytes: &[u8]) -> Result<(), AppError> {
    write_file(&contents_path(id)?, bytes)
}

/// Writes a decrypted file outside the vault so that only the user can read it.
pub fn export(target: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let write = || {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(PRIVATE_MODE)
            .open(target)?;
        file.set_permissions(Permissions::from_mode(PRIVATE_MODE))?;
        file.write_all(bytes)
    };
    write().map_err(AppError::other)
}

/// Treats a missing file or directory as deleted.
fn ignore_missing(result: std::io::Result<()>) -> Result<(), AppError> {
    match result {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(AppError::other(error)),
        _ => Ok(()),
    }
}

/// Deletes the contents of files that are not in the store.
pub fn clean_contents(store: &Store) -> Result<(), AppError> {
    let entries = match fs::read_dir(path(FILES_DIRECTORY)?) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        result => result.map_err(AppError::other)?,
    };
    for entry in entries {
        let entry = entry.map_err(AppError::other)?;
        let name = entry.file_name();
        if !store.files.iter().any(|file| name == file.id.as_str()) {
            ignore_missing(fs::remove_file(entry.path()))?;
        }
    }
    Ok(())
}

/// Copies the vault and the contents of its files next to them.
pub fn back_up(store: &Store) -> Result<(), AppError> {
    let directory = path(FILES_BACKUP_DIRECTORY)?;
    let copy = || {
        fs::copy(path(FILE)?, path(BACKUP_FILE)?).map_err(AppError::other)?;
        fs::create_dir_all(&directory).map_err(AppError::other)?;
        for file in store.files.iter().filter(|file| has_contents(&file.id)) {
            fs::copy(contents_path(&file.id)?, directory.join(&file.id))
                .map_err(AppError::other)?;
        }
        Ok(())
    };
    copy()
}

/// Deletes the vault, its files, their copies and the profile of the user from this computer.
pub fn delete() -> Result<(), AppError> {
    delete_profile()?;
    ignore_missing(fs::remove_file(path(FILE)?))?;
    ignore_missing(fs::remove_dir_all(path(FILES_DIRECTORY)?))?;
    ignore_missing(fs::remove_file(path(BACKUP_FILE)?))?;
    ignore_missing(fs::remove_dir_all(path(FILES_BACKUP_DIRECTORY)?))
}
