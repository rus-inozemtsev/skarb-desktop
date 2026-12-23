//! @see https://doc.rust-lang.org/std/fs/fn.rename.html
//! @see https://doc.rust-lang.org/std/os/unix/fs/trait.OpenOptionsExt.html

use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::{crypto::Vault, error::AppError};

/// Version of the file format.
const FORMAT: u32 = 1;

/// Name of the file with the vault.
const FILE: &str = "vault.json";

/// Name of the temporary file that replaces the vault after a complete write.
const TEMPORARY_FILE: &str = "vault.json.tmp";

/// Name of the copy that keeps damaged entries when the key of the vault changes.
const BACKUP_FILE: &str = "vault.backup.json";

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

/// Contents of the file. All entries are encrypted.
#[derive(Clone, Serialize, Deserialize)]
pub struct Store {
    format: u32,
    /// Identifier of the user whose account has this vault.
    pub owner: Option<String>,
    pub vault: Vault,
    pub items: Vec<LocalItem>,
    pub deleted: Vec<DeletedItem>,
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
        }
    }

    /// Separates the store from the account, so that all entries count as new.
    pub fn unlink(&mut self) {
        self.owner = None;
        self.deleted.clear();
        for item in &mut self.items {
            item.revision = 0;
            item.is_changed = true;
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
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(AppError::other)
}

/// Writes the vault.
///
/// - writes a temporary file that only the user can read
/// - waits until the data is on the disk
/// - replaces the previous file
pub fn save(store: &Store) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(store).map_err(AppError::other)?;
    let target = path(FILE)?;
    let temporary = path(TEMPORARY_FILE)?;
    let write = || {
        if let Some(directory) = target.parent() {
            fs::create_dir_all(directory)?;
        }
        let mut file: File = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, &target)
    };
    write().map_err(AppError::other)
}

/// Copies the file with the vault next to it.
pub fn back_up() -> Result<(), AppError> {
    fs::copy(path(FILE)?, path(BACKUP_FILE)?)
        .map(|_| ())
        .map_err(AppError::other)
}

/// Deletes the vault from this computer.
pub fn delete() -> Result<(), AppError> {
    match fs::remove_file(path(FILE)?) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(AppError::other(error)),
        _ => Ok(()),
    }
}
