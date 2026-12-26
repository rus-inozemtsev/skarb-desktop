//! @see https://doc.rust-lang.org/std/sync/struct.Mutex.html
//! @see https://docs.rs/uuid/latest/uuid/struct.Uuid.html#method.new_v4

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{
    clipboard,
    crypto::{self, Entry, FileInfo, Key, Vault},
    error::AppError,
    store::{self, DeletedItem, LocalFile, LocalItem, Store},
};

/// Time without activity after which the vault is locked.
const IDLE_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Addition to the name of an entry that was changed on this computer and in the account.
const CONFLICT_MARK: &str = "(from this Mac)";

/// Smallest number of characters in a new master password.
const MIN_PASSWORD_LENGTH: usize = 12;

/// Largest size of a file, in bytes.
pub const MAX_FILE_SIZE: u64 = 10_000_000;

/// Open vault. Its secrets are erased from memory when it is dropped.
pub struct OpenVault {
    pub key: Key,
    pub store: Store,
    entries: Vec<(String, Entry)>,
    last_activity: SystemTime,
}

/// Fields of an entry that the list shows. The password and the notes are not among them.
#[derive(Serialize)]
pub struct EntrySummary {
    pub id: String,
    pub name: String,
    pub url: String,
    pub login: String,
    pub has_password: bool,
    /// Number of the files of the entry.
    pub file_count: usize,
}

/// File of an entry for the window.
#[derive(Serialize)]
pub struct FileSummary {
    pub id: String,
    pub name: String,
    pub size: u64,
}

/// Open vault for the window.
#[derive(Serialize)]
pub struct Summary {
    pub entries: Vec<EntrySummary>,
    /// Number of entries that could not be decrypted.
    pub damaged: usize,
}

/// Entry for the form that edits it.
#[derive(Serialize)]
pub struct EntryDetails {
    pub entry: Entry,
    /// Ciphertext of the entry, which differs for every saved version.
    pub version: String,
}

/// Version of an entry that the user edited.
#[derive(Deserialize)]
pub struct EntryVersion {
    pub id: String,
    pub version: String,
}

/// Current open vault, or nothing if the vault is locked.
static VAULT: Mutex<Option<OpenVault>> = Mutex::new(None);

fn lock_state() -> MutexGuard<'static, Option<OpenVault>> {
    VAULT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Decrypts the entries of a store and sorts them by name.
fn decrypt_entries(key: &Key, store: &Store) -> Vec<(String, Entry)> {
    let mut entries: Vec<_> = store
        .items
        .iter()
        .filter_map(|item| {
            let entry = crypto::decrypt_entry(key, &item.id, &item.data)?;
            Some((item.id.clone(), entry))
        })
        .collect();
    entries.sort_by_cached_key(|(_, entry)| entry.name.to_lowercase());
    entries
}

impl OpenVault {
    /// Opens a store with its key.
    fn new(key: Key, store: Store) -> Self {
        Self {
            entries: decrypt_entries(&key, &store),
            key,
            store,
            last_activity: SystemTime::now(),
        }
    }

    /// Writes a new state of the store to the disk and then shows it.
    pub fn commit(&mut self, store: Store) -> Result<(), AppError> {
        self.commit_with_key(self.key.clone(), store)
    }

    /// Writes a state of the store that is encrypted with another key.
    pub fn commit_with_key(&mut self, key: Key, store: Store) -> Result<(), AppError> {
        store::save(&store)?;
        self.entries = decrypt_entries(&key, &store);
        self.key = key;
        self.store = store;
        Ok(())
    }

    /// Describes the vault for the window.
    pub fn summarize(&self) -> Summary {
        Summary {
            entries: self
                .entries
                .iter()
                .map(|(id, entry)| EntrySummary {
                    id: id.clone(),
                    name: entry.name.clone(),
                    url: entry.url.clone(),
                    login: entry.login.clone(),
                    has_password: !entry.password.is_empty(),
                    file_count: self
                        .store
                        .files
                        .iter()
                        .filter(|file| file.item_id == *id)
                        .count(),
                })
                .collect(),
            damaged: self.store.items.len() - self.entries.len(),
        }
    }
}

/// Runs an action with the open vault.
pub fn with_vault<T>(
    action: impl FnOnce(&mut OpenVault) -> Result<T, AppError>,
) -> Result<T, AppError> {
    action(lock_state().as_mut().ok_or(AppError::Locked)?)
}

/// Replaces the open vault, deletes unused files and returns its description.
fn open(key: Key, store: Store) -> Summary {
    if let Err(error) = store::clean_contents(&store) {
        eprintln!("Failed to delete unused files: {error:?}");
    }
    let vault = OpenVault::new(key, store);
    let summary = vault.summarize();
    *lock_state() = Some(vault);
    summary
}

/// Checks the length of a new master password.
fn check_new_password(password: &str) -> Result<(), AppError> {
    if password.chars().count() < MIN_PASSWORD_LENGTH {
        return Err(AppError::other("the master password is too short"));
    }
    Ok(())
}

/// Creates a vault on this computer and opens it.
pub fn create(password: &str, hint: &str) -> Result<Summary, AppError> {
    check_new_password(password)?;
    let key = crypto::generate_key()?;
    let vault = crypto::wrap_key(&key, password, hint)?;
    if store::exists()? {
        return Err(AppError::VaultExists);
    }
    let store = Store::new(vault, None);
    store::save(&store)?;
    Ok(open(key, store))
}

/// Opens the vault of this computer with the master password.
///
/// - reads the vault from the disk
/// - if the password is wrong, tries it with the vault that the given function returns
/// - saves that vault if it has the same key
pub fn unlock(
    password: &str,
    find_changed: impl FnOnce(&Store) -> Option<Vault>,
) -> Result<Summary, AppError> {
    let mut store = store::load()?.ok_or(AppError::NoVault)?;
    let key = match crypto::open_vault(&store.vault, password) {
        Err(AppError::WrongPassword) => {
            let vault = find_changed(&store).ok_or(AppError::WrongPassword)?;
            let key = crypto::open_vault(&vault, password)?;
            if !store.items.is_empty() && decrypt_entries(&key, &store).is_empty() {
                return Err(AppError::WrongPassword);
            }
            store.vault = vault;
            store::save(&store)?;
            key
        }
        result => result?,
    };
    Ok(open(key, store))
}

/// Changes the master password of the open vault.
///
/// - encrypts the key of the vault with the new password
/// - passes the store and the changed vault to the given function
/// - saves the changed vault if the function succeeds, even if the vault was locked meanwhile
pub fn change_password(
    current: &str,
    next: &str,
    hint: &str,
    publish: impl FnOnce(&Store, &Vault) -> Result<(), AppError>,
) -> Result<(), AppError> {
    check_new_password(next)?;
    let previous = with_vault(|open| Ok(open.store.clone()))?;
    let key = crypto::open_vault(&previous.vault, current)?;
    let changed = crypto::wrap_key(&key, next, hint)?;
    publish(&previous, &changed)?;
    change_store(&previous.vault, |store| store.vault = changed)
}

/// Changes and saves the vault, even if it is locked.
///
/// - does nothing if this computer no longer has the vault with the given encrypted key
pub fn change_store(expected: &Vault, change: impl FnOnce(&mut Store)) -> Result<(), AppError> {
    let mut state = lock_state();
    let stored = match state.as_ref() {
        Some(open) => Some(open.store.clone()),
        None => store::load()?,
    };
    let Some(mut store) = stored.filter(|store| store.vault.has_same_key(expected)) else {
        return Ok(());
    };
    change(&mut store);
    match state.as_mut() {
        Some(open) => open.commit(store),
        None => store::save(&store),
    }
}

/// Deletes the vault from this computer.
pub fn forget() -> Result<(), AppError> {
    let mut state = lock_state();
    store::delete()?;
    *state = None;
    Ok(())
}

/// Forgets the key and the entries.
pub fn lock() {
    *lock_state() = None;
}

/// Remembers the time of an action of the user.
pub fn touch() {
    if let Some(vault) = lock_state().as_mut() {
        vault.last_activity = SystemTime::now();
    }
}

/// Locks the vault if the user has been inactive for too long, and returns true if it was locked.
pub fn lock_if_idle() -> bool {
    let mut state = lock_state();
    let is_idle = state.as_ref().is_some_and(|vault| {
        vault
            .last_activity
            .elapsed()
            .is_ok_and(|elapsed| elapsed >= IDLE_LIMIT)
    });
    if is_idle {
        *state = None;
    }
    is_idle
}

/// Returns what a function finds in the entries of the open vault, in the order of their names.
pub fn collect_entries<T>(find: impl Fn(&str, &Entry) -> Option<T>) -> Result<Vec<T>, AppError> {
    with_vault(|vault| {
        Ok(vault
            .entries
            .iter()
            .filter_map(|(id, entry)| find(id, entry))
            .collect())
    })
}

/// Runs an action with an entry of the open vault.
pub fn with_entry<T>(
    id: &str,
    action: impl FnOnce(&Entry) -> Result<T, AppError>,
) -> Result<T, AppError> {
    with_vault(|vault| {
        let (_, entry) = vault
            .entries
            .iter()
            .find(|(entry_id, _)| entry_id == id)
            .ok_or_else(|| AppError::other("the entry does not exist"))?;
        action(entry)
    })
}

/// Returns all fields of an entry with its version.
pub fn get_entry(id: &str) -> Result<EntryDetails, AppError> {
    let entry = with_entry(id, |entry| Ok(entry.clone()))?;
    with_vault(|vault| {
        let item = vault.store.items.iter().find(|item| item.id == id);
        Ok(EntryDetails {
            entry,
            version: item.map(|item| item.data.clone()).unwrap_or_default(),
        })
    })
}

/// Copies the password of an entry.
pub fn copy_password(id: &str) -> Result<(), AppError> {
    with_entry(id, |entry| clipboard::copy_secret(&entry.password))
}

/// Copies the login of an entry.
pub fn copy_login(id: &str) -> Result<(), AppError> {
    with_entry(id, |entry| clipboard::copy_text(&entry.login))
}

/// Marks an entry whose other version is also in the vault.
pub fn mark_conflict(entry: &mut Entry) {
    entry.name = format!("{} {CONFLICT_MARK}", entry.name);
}

/// Encrypts an entry under a new identifier.
pub fn encrypt_new(key: &Key, entry: &Entry) -> Result<LocalItem, AppError> {
    let id = Uuid::new_v4().to_string();
    Ok(LocalItem {
        data: crypto::encrypt_entry(key, &id, entry)?,
        id,
        revision: 0,
        is_changed: true,
    })
}

/// Saves an entry on this computer and returns its identifier.
///
/// - replaces the edited version of an entry
/// - adds a new entry if there is no edited version or the vault has another one now
/// - marks the entry as changed for the account
pub fn save_entry(edited: Option<EntryVersion>, entry: &Entry) -> Result<String, AppError> {
    with_vault(|vault| {
        let mut store = vault.store.clone();
        let current = edited.as_ref().and_then(|edited| {
            store
                .items
                .iter_mut()
                .find(|item| item.id == edited.id && item.data == edited.version)
        });
        let id = if let Some(item) = current {
            item.data = crypto::encrypt_entry(&vault.key, &item.id, entry)?;
            item.is_changed = true;
            item.id.clone()
        } else {
            let mut entry = entry.clone();
            if edited.is_some() {
                mark_conflict(&mut entry);
            }
            let item = encrypt_new(&vault.key, &entry)?;
            let id = item.id.clone();
            store.items.push(item);
            id
        };
        vault.commit(store)?;
        Ok(id)
    })
}

/// Deletes an entry with its files from this computer and remembers it if the vault is in an account.
pub fn delete_entry(id: &str) -> Result<(), AppError> {
    with_vault(|vault| {
        let mut store = vault.store.clone();
        let index = store
            .items
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(|| AppError::other("the entry does not exist"))?;
        let item = store.items.remove(index);
        store.files.retain(|file| file.item_id != item.id);
        if store.owner.is_some() {
            store.deleted.push(DeletedItem {
                id: item.id,
                revision: item.revision,
            });
        }
        vault.commit(store)?;
        store::clean_contents(&vault.store)
    })
}

/// Returns the files of an entry in the order of their names.
pub fn list_files(item_id: &str) -> Result<Vec<FileSummary>, AppError> {
    with_vault(|vault| {
        let mut files: Vec<_> = vault
            .store
            .files
            .iter()
            .filter(|file| file.item_id == item_id)
            .filter_map(|file| {
                let info = crypto::decrypt_file_info(&vault.key, item_id, &file.id, &file.info)?;
                Some(FileSummary {
                    id: file.id.clone(),
                    name: info.name,
                    size: info.size,
                })
            })
            .collect();
        files.sort_by_cached_key(|file| file.name.to_lowercase());
        Ok(files)
    })
}

/// Encrypts a file under a new identifier and writes its contents to the disk.
pub fn encrypt_new_file(
    key: &Key,
    item_id: &str,
    name: String,
    bytes: &[u8],
) -> Result<LocalFile, AppError> {
    let id = Uuid::new_v4().to_string();
    let info = FileInfo {
        name,
        size: bytes.len() as u64,
    };
    store::write_contents(&id, &crypto::encrypt_file(key, item_id, &id, bytes)?)?;
    Ok(LocalFile {
        info: crypto::encrypt_file_info(key, item_id, &id, &info)?,
        id,
        item_id: item_id.into(),
        is_new: true,
    })
}

/// Adds a file to an entry.
pub fn add_file(item_id: &str, name: String, bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(AppError::FileTooLarge);
    }
    with_vault(|vault| {
        let mut store = vault.store.clone();
        if !store.items.iter().any(|item| item.id == item_id) {
            return Err(AppError::other("the entry does not exist"));
        }
        store
            .files
            .push(encrypt_new_file(&vault.key, item_id, name, bytes)?);
        vault.commit(store)
    })
}

/// Finds a file of the open vault.
fn find_file(vault: &OpenVault, id: &str) -> Result<LocalFile, AppError> {
    let file = vault.store.files.iter().find(|file| file.id == id);
    file.cloned()
        .ok_or_else(|| AppError::other("the file does not exist"))
}

/// Returns the name of a file whose contents are on this computer.
pub fn get_file_name(id: &str) -> Result<String, AppError> {
    with_vault(|vault| {
        let file = find_file(vault, id)?;
        if !store::has_contents(id) {
            return Err(AppError::FileMissing);
        }
        crypto::decrypt_file_info(&vault.key, &file.item_id, id, &file.info)
            .map(|info| info.name)
            .ok_or_else(|| AppError::other("the file is damaged"))
    })
}

/// Decrypts the contents of a file.
pub fn read_file(id: &str) -> Result<Zeroizing<Vec<u8>>, AppError> {
    with_vault(|vault| {
        let file = find_file(vault, id)?;
        crypto::decrypt_file(&vault.key, &file.item_id, id, &store::read_contents(id)?)
            .ok_or_else(|| AppError::other("the file is damaged"))
    })
}

/// Deletes a file from this computer and remembers it if the vault is in an account.
pub fn delete_file(id: &str) -> Result<(), AppError> {
    with_vault(|vault| {
        let mut store = vault.store.clone();
        store.files.retain(|file| file.id != id);
        if store.owner.is_some() {
            store.deleted_files.push(id.into());
        }
        vault.commit(store)?;
        store::clean_contents(&vault.store)
    })
}

/// Returns the description of the open vault.
pub fn summarize() -> Result<Summary, AppError> {
    with_vault(|vault| Ok(vault.summarize()))
}

/// Moves the time of the last activity to the past, so that the vault can be locked.
#[cfg(test)]
pub fn expire() {
    with_vault(|vault| {
        vault.last_activity -= IDLE_LIMIT;
        Ok(())
    })
    .unwrap();
}
