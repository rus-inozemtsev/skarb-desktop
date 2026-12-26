//! @see https://github.com/rus-inozemtsev/skarb#api

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

use crate::{
    account,
    crypto::{self, Key, Vault},
    error::AppError,
    profile,
    service::{self, EncryptedFile, EncryptedItem},
    session::{self, OpenVault, encrypt_new, encrypt_new_file, mark_conflict},
    store::{self, LocalFile, LocalItem, Store},
};

/// Lock that prevents parallel exchanges with the account.
static EXCHANGE: Mutex<()> = Mutex::new(());

/// Change that the account does not have yet.
#[derive(Debug, PartialEq)]
enum Push {
    Save {
        id: String,
        data: String,
        revision: u32,
    },
    Delete {
        id: String,
        revision: u32,
    },
    SaveFile {
        id: String,
        item_id: String,
        info: String,
    },
    DeleteFile {
        id: String,
    },
}

impl From<&EncryptedItem> for LocalItem {
    /// Describes an entry of the account that has no changes on this computer.
    fn from(item: &EncryptedItem) -> Self {
        Self {
            id: item.id.clone(),
            data: item.data.clone(),
            revision: item.revision,
            is_changed: false,
        }
    }
}

/// Adds the state of the account to the state of this computer.
///
/// - takes entries that changed only in the account
/// - keeps entries that changed only on this computer
/// - if an entry changed in both places, keeps both versions as separate entries
/// - an edit or a new file has priority over a deletion
/// - returns the changes to send to the account
fn reconcile(
    store: &mut Store,
    key: &Key,
    remote: Vec<EncryptedItem>,
) -> Result<Vec<Push>, AppError> {
    let mut local = std::mem::take(&mut store.items);
    let mut deleted = std::mem::take(&mut store.deleted);
    let mut pushes = Vec::new();
    for item in remote {
        let deletion = deleted
            .iter()
            .position(|entry| entry.id == item.id)
            .map(|index| deleted.remove(index));
        if let Some(deletion) = deletion
            && deletion.revision == item.revision
        {
            pushes.push(Push::Delete {
                id: item.id,
                revision: item.revision,
            });
            store.deleted.push(deletion);
            continue;
        }
        let current = local
            .iter()
            .position(|entry| entry.id == item.id)
            .map(|index| local.swap_remove(index));
        match current {
            Some(current) if current.is_changed && current.revision == item.revision => {
                store.items.push(current);
                continue;
            }
            Some(current) if current.is_changed && current.data != item.data => {
                let ours = crypto::decrypt_entry(key, &current.id, &current.data);
                let theirs = crypto::decrypt_entry(key, &item.id, &item.data);
                if let Some(mut ours) = ours
                    && Some(&ours) != theirs.as_ref()
                {
                    mark_conflict(&mut ours);
                    store.items.push(encrypt_new(key, &ours)?);
                }
            }
            _ => {}
        }
        store.items.push(LocalItem::from(&item));
    }
    for mut item in local {
        let mut files: Vec<_> = store
            .files
            .iter_mut()
            .filter(|file| file.item_id == item.id)
            .collect();
        if item.is_changed || files.iter().any(|file| file.is_new) {
            for file in &mut files {
                file.is_new = store::has_contents(&file.id);
            }
            item.revision = 0;
            item.is_changed = true;
            store.items.push(item);
        }
    }
    let changed = store.items.iter().filter(|item| item.is_changed);
    pushes.extend(changed.map(|item| Push::Save {
        id: item.id.clone(),
        data: item.data.clone(),
        revision: item.revision,
    }));
    Ok(pushes)
}

/// Adds the files of the account to the files of this computer after the entries.
///
/// - keeps only files of existing entries
/// - keeps files that the account does not have yet
/// - removes files that were deleted from the account
/// - returns the changes to send to the account
fn reconcile_files(store: &mut Store, remote: Vec<EncryptedFile>) -> Vec<Push> {
    let mut local = std::mem::take(&mut store.files);
    let deleted = std::mem::take(&mut store.deleted_files);
    let mut deletions = Vec::new();
    let has_item = |id: &str| store.items.iter().any(|item| item.id == id);
    for file in remote {
        local.retain(|other| other.id != file.id);
        if deleted.contains(&file.id) {
            store.deleted_files.push(file.id.clone());
            deletions.push(Push::DeleteFile { id: file.id });
        } else if has_item(&file.item_id) {
            store.files.push(LocalFile {
                id: file.id,
                item_id: file.item_id,
                info: file.info,
                is_new: false,
            });
        }
    }
    local.retain(|file| file.is_new && has_item(&file.item_id));
    let mut pushes: Vec<_> = local
        .iter()
        .map(|file| Push::SaveFile {
            id: file.id.clone(),
            item_id: file.item_id.clone(),
            info: file.info.clone(),
        })
        .collect();
    store.files.append(&mut local);
    pushes.append(&mut deletions);
    pushes
}

/// Records in the store that the account accepted a change.
fn accept(store: &mut Store, push: &Push, revision: u32) {
    match push {
        Push::Save { id, data, .. } => {
            if let Some(item) = store.items.iter_mut().find(|item| item.id == *id) {
                item.revision = revision;
                item.is_changed = item.data != *data;
            } else if let Some(entry) = store.deleted.iter_mut().find(|entry| entry.id == *id) {
                entry.revision = revision;
            }
        }
        Push::Delete { id, .. } => store.deleted.retain(|entry| entry.id != *id),
        Push::SaveFile { id, .. } => {
            if let Some(file) = store.files.iter_mut().find(|file| file.id == *id) {
                file.is_new = false;
            }
        }
        Push::DeleteFile { id } => store.deleted_files.retain(|deleted| deleted != id),
    }
}

/// Runs an action if the open vault still has the given encrypted key.
fn with_same_vault<T>(
    expected: &Vault,
    action: impl FnOnce(&mut OpenVault) -> Result<T, AppError>,
) -> Result<T, AppError> {
    session::with_vault(|open| {
        if !open.store.vault.has_same_key(expected) {
            return Err(AppError::Locked);
        }
        action(open)
    })
}

/// Sends a change to the account and returns the new revision, or nothing if it was not accepted.
fn send(push: &Push) -> Result<Option<u32>, AppError> {
    match push {
        Push::Save { id, data, revision } => service::save_item(id, data, *revision),
        Push::Delete { id, revision } => {
            Ok(service::delete_item(id, *revision)?.then_some(*revision))
        }
        Push::SaveFile { id, item_id, info } => {
            if !store::has_contents(id) {
                return Ok(None);
            }
            let file = EncryptedFile {
                id: id.clone(),
                item_id: item_id.clone(),
                info: info.clone(),
            };
            Ok(service::save_file(&file, &store::read_contents(id)?)?.then_some(0))
        }
        Push::DeleteFile { id } => service::delete_file(id).map(|()| Some(0)),
    }
}

/// Downloads the contents of files that are not on this computer.
fn download_contents(vault: &Vault) -> Result<(), AppError> {
    let files = with_same_vault(vault, |open| Ok(open.store.files.clone()))?;
    for file in files.iter().filter(|file| !store::has_contents(&file.id)) {
        let Some(bytes) = service::load_file(&file.id)? else {
            continue;
        };
        with_same_vault(vault, |open| {
            if open.store.files.iter().any(|other| other.id == file.id) {
                store::write_contents(&file.id, &bytes)?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Sends changes to the account one after another.
///
/// - sends the deletions first, because they free the space of the account
/// - continues after a change that the account rejected
/// - stops if there is no connection or the session has ended
/// - returns the accepted changes with their revisions, and the error that stopped it or the first one
fn send_all(
    mut pushes: Vec<Push>,
    send: impl Fn(&Push) -> Result<Option<u32>, AppError>,
) -> (Vec<(Push, u32)>, Result<(), AppError>) {
    pushes.sort_by_key(|push| !matches!(push, Push::Delete { .. } | Push::DeleteFile { .. }));
    let mut accepted = Vec::new();
    let mut result = Ok(());
    for push in pushes {
        match send(&push) {
            Ok(revision) => accepted.extend(revision.map(|revision| (push, revision))),
            Err(error) => {
                if matches!(error, AppError::Offline | AppError::SignedOut) {
                    result = Err(error);
                    break;
                }
                result = result.and(Err(error));
            }
        }
    }
    (accepted, result)
}

/// Exchanges the entries and the files of a linked vault with the account.
///
/// - loads the entries and the files, checks that the account still has the vault, and adds them to it
/// - sends the changes of this computer
/// - records the accepted changes, even if a later one fails
/// - downloads the contents of the files
/// - remembers the time
fn exchange(vault: &Vault) -> Result<(), AppError> {
    let remote = service::load_items()?;
    let remote_files = service::load_files()?;
    check_account_vault(vault)?;
    let pushes = with_same_vault(vault, |open| {
        let mut store = open.store.clone();
        let mut pushes = reconcile(&mut store, &open.key, remote)?;
        pushes.extend(reconcile_files(&mut store, remote_files));
        open.commit(store)?;
        store::clean_contents(&open.store)?;
        Ok(pushes)
    })?;
    let (accepted, result) = send_all(pushes, send);
    if !accepted.is_empty() {
        with_same_vault(vault, |open| {
            let mut store = open.store.clone();
            for (push, revision) in accepted {
                accept(&mut store, &push, revision);
            }
            open.commit(store)
        })?;
    }
    if matches!(result, Err(AppError::Offline | AppError::SignedOut)) {
        return result;
    }
    download_contents(vault).and(result)?;
    profile::mark_synced()
}

/// Checks that the vault of this computer can belong to a user.
fn check_owner(store: &Store, user: &str) -> Result<(), AppError> {
    match &store.owner {
        Some(owner) if owner != user => Err(AppError::OtherAccount),
        _ => Ok(()),
    }
}

/// Checks that the account has the vault of this computer.
///
/// - signs the user out if the account has no vault, and keeps the vault on this computer
/// - asks for the master password of the account if the vaults differ
fn check_account_vault(local: &Vault) -> Result<(), AppError> {
    match service::load_vault()? {
        Some(vault) if vault.has_same_key(local) => Ok(()),
        Some(_) => Err(AppError::JoinNeeded),
        None => {
            detach(local)?;
            Err(AppError::VaultDeleted)
        }
    }
}

/// Signs the user out and separates the vault from the account.
fn detach(vault: &Vault) -> Result<(), AppError> {
    account::sign_out()?;
    session::change_store(vault, Store::unlink)
}

/// Synchronizes the open vault with the account.
///
/// - updates the name and the email of the user
/// - creates the vault in an account that has none
/// - checks that the account has the same vault
/// - exchanges the entries
pub fn sync() -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let local = session::with_vault(|open| Ok(open.store.clone()))?;
    let user = account::user_id()?;
    profile::update()?;
    check_owner(&local, &user)?;
    if local.owner.is_none() && service::load_vault()?.is_none() {
        service::create_vault(&local.vault)?;
    }
    check_account_vault(&local.vault)?;
    if local.owner.is_none() {
        with_same_vault(&local.vault, |open| {
            let mut store = open.store.clone();
            store.owner = Some(user);
            open.commit(store)
        })?;
    }
    exchange(&local.vault)
}

/// Deletes the vault from the account and keeps it on this computer.
///
/// - checks that the vault on this computer belongs to the signed-in user
/// - takes the latest entries and files from the account, even if it has no space for the local ones
/// - deletes the vault from the account
/// - signs the user out and separates the vault from the account
pub fn delete_account_vault() -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let local = session::with_vault(|open| Ok(open.store.clone()))?;
    if local.owner.as_ref() != Some(&account::user_id()?) {
        return Err(AppError::OtherAccount);
    }
    match exchange(&local.vault) {
        Err(AppError::VaultDeleted) => return Ok(()),
        Err(AppError::TooManyItems | AppError::StorageFull) => {}
        result => result?,
    }
    service::delete_vault()?;
    detach(&local.vault)
}

/// Deletes the vault whose master password is forgotten from the account and from this computer.
///
/// - checks that the vault on this computer belongs to the signed-in user
/// - deletes nothing if the account has another vault or master password
/// - deletes the vault from the account
/// - deletes the vault from this computer
pub fn delete_everywhere() -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let local = store::load()?.ok_or(AppError::NoVault)?;
    if local.owner.as_ref() != Some(&account::user_id()?) {
        return Err(AppError::OtherAccount);
    }
    if let Some(vault) = service::load_vault()? {
        if !vault.has_same_key(&local.vault) {
            return Err(AppError::JoinNeeded);
        }
        service::delete_vault()?;
    }
    session::forget()
}

/// Encrypts the entries and the files of a vault with the key of the vault from the account.
///
/// - finds entries that the account already has, and marks the other entries as new
/// - encrypts the files again and binds them to the entries of the account
/// - keeps a copy of the vault if something cannot be decrypted
fn rekey(
    open: &OpenVault,
    key: &Key,
    remote: &[EncryptedItem],
) -> Result<(Vec<LocalItem>, Vec<LocalFile>), AppError> {
    let known: Vec<_> = remote
        .iter()
        .filter_map(|item| Some((item, crypto::decrypt_entry(key, &item.id, &item.data)?)))
        .collect();
    let mut items = Vec::new();
    let mut files = Vec::new();
    let mut is_damaged = false;
    for item in &open.store.items {
        let Some(entry) = crypto::decrypt_entry(&open.key, &item.id, &item.data) else {
            is_damaged = true;
            continue;
        };
        let id = if let Some((same, _)) = known.iter().find(|(_, other)| *other == entry) {
            same.id.clone()
        } else {
            let item = encrypt_new(key, &entry)?;
            let id = item.id.clone();
            items.push(item);
            id
        };
        let attached = open
            .store
            .files
            .iter()
            .filter(|file| file.item_id == item.id && store::has_contents(&file.id));
        for file in attached {
            let info = crypto::decrypt_file_info(&open.key, &item.id, &file.id, &file.info);
            let contents = store::read_contents(&file.id)?;
            let bytes = crypto::decrypt_file(&open.key, &item.id, &file.id, &contents);
            match info.zip(bytes) {
                Some((info, bytes)) => files.push(encrypt_new_file(key, &id, info.name, &bytes)?),
                None => is_damaged = true,
            }
        }
    }
    if is_damaged {
        store::back_up(&open.store)?;
    }
    Ok((items, files))
}

/// Joins the open vault with the vault of the account.
///
/// - opens the vault of the account with its master password
/// - if the keys differ, encrypts the entries and the files of this computer with the key of the account
/// - replaces the encrypted key and exchanges the entries
pub fn join(password: &str) -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let user = account::user_id()?;
    let vault = service::load_vault()?.ok_or(AppError::NoVault)?;
    let remote = service::load_items()?;
    let key = crypto::open_vault(&vault, password)?;
    session::with_vault(|open| {
        check_owner(&open.store, &user)?;
        let mut store = open.store.clone();
        store.owner = Some(user);
        store.vault = vault.clone();
        if *open.key != *key {
            (store.items, store.files) = rekey(open, &key, &remote)?;
            store.items.extend(remote.iter().map(LocalItem::from));
            store.deleted.clear();
            store.deleted_files.clear();
        }
        open.commit_with_key(key, store)
    })?;
    exchange(&vault)
}

/// Downloads the vault of the account to a computer that has none.
pub fn download() -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let user = account::user_id()?;
    let vault = service::load_vault()?.ok_or(AppError::NoVault)?;
    let mut local = Store::new(vault, Some(user));
    local.items = service::load_items()?.iter().map(LocalItem::from).collect();
    if store::exists()? {
        return Err(AppError::VaultExists);
    }
    store::save(&local)
}

/// Finds out whether the account accepted a changed vault.
///
/// - returns an error if the account has another vault
/// - after a failed request, compares the changed vault with the one that the given function loads
fn confirm(
    result: Result<bool, AppError>,
    changed: &Vault,
    load: impl FnOnce() -> Result<Option<Vault>, AppError>,
) -> Result<(), AppError> {
    let error = match result {
        Ok(true) => return Ok(()),
        Ok(false) => return Err(AppError::JoinNeeded),
        Err(error) => error,
    };
    match load() {
        Ok(Some(vault)) if vault.has_same_key(changed) => Ok(()),
        Ok(_) => Err(error),
        Err(_) => Err(AppError::PasswordUnclear),
    }
}

/// Replaces the vault in the account of a store.
///
/// - does nothing if the store has no account
/// - checks that the account is available and has the same vault
/// - sends the changed vault
fn publish(local: &Store, changed: &Vault) -> Result<(), AppError> {
    if local.owner.is_none() {
        return Ok(());
    }
    check_owner(local, &account::user_id()?)?;
    if !service::load_vault()?.is_some_and(|vault| vault.has_same_key(&local.vault)) {
        return Err(AppError::JoinNeeded);
    }
    let result = service::replace_vault(changed, &local.vault);
    confirm(result, changed, service::load_vault)
}

/// Changes the master password of the open vault.
///
/// - waits for the end of the current exchange with the account
/// - replaces the vault in the account, if it is there
/// - replaces the vault on this computer
pub fn change_password(current: &str, next: &str, hint: &str) -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    session::change_password(current, next, hint, publish)
}

/// Returns the vault of the account if the user is signed in to the account of the store.
pub fn find_account_vault(local: &Store) -> Option<Vault> {
    if account::user_id().ok()? != *local.owner.as_ref()? {
        return None;
    }
    service::load_vault().ok()?
}

/// Vault whose hint is needed.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintSource {
    /// Vault on this computer.
    Computer,
    /// Vault of the account to which the vault on this computer belongs.
    Linked,
    /// Vault of the account of the signed-in user.
    Account,
}

/// Finds the hint of a master password.
pub fn find_hint(source: HintSource) -> Result<Option<String>, AppError> {
    let vault = match source {
        HintSource::Computer => store::load()?.map(|store| store.vault),
        HintSource::Linked => store::load()?.as_ref().and_then(find_account_vault),
        HintSource::Account => service::load_vault()?,
    };
    Ok(vault.and_then(|vault| vault.hint))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{account::ACCOUNT, clipboard, crypto::Entry, session::EntryVersion};

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.into(),
            url: String::new(),
            login: "ann".into(),
            password: "secret".into(),
            notes: String::new(),
        }
    }

    /// Names of the entries of a store in the order of the alphabet.
    fn names(key: &Key, items: &[LocalItem]) -> Vec<String> {
        let mut names: Vec<_> = items
            .iter()
            .map(|item| {
                crypto::decrypt_entry(key, &item.id, &item.data)
                    .unwrap()
                    .name
                    .clone()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn checks_the_account_after_a_failed_change() {
        let vault = |key: &str| Vault {
            scheme: 1,
            salt: String::new(),
            wrapped_key: key.into(),
            hint: None,
        };
        let changed = vault("new");
        let check = |result, loaded| confirm(result, &changed, || loaded);
        let failed = || Err(AppError::Offline);
        assert!(check(Ok(true), failed_load()).is_ok());
        assert!(matches!(
            check(Ok(false), failed_load()),
            Err(AppError::JoinNeeded)
        ));
        assert!(check(failed(), Ok(Some(vault("new")))).is_ok());
        assert!(matches!(
            check(failed(), Ok(Some(vault("old")))),
            Err(AppError::Offline)
        ));
        assert!(matches!(
            check(failed(), failed_load()),
            Err(AppError::PasswordUnclear)
        ));
    }

    /// Answer of an account that is not available.
    fn failed_load() -> Result<Option<Vault>, AppError> {
        Err(AppError::Offline)
    }

    #[test]
    fn keeps_every_change() {
        let key = crypto::generate_key().unwrap();
        let encrypt = |id: &str, name: &str| crypto::encrypt_entry(&key, id, &entry(name)).unwrap();
        let local = |id: &str, name: &str, revision, is_changed| LocalItem {
            id: id.into(),
            data: encrypt(id, name),
            revision,
            is_changed,
        };
        let remote = |id: &str, name: &str, revision| EncryptedItem {
            id: id.into(),
            data: encrypt(id, name),
            revision,
        };
        let mut store = Store::new(
            Vault {
                scheme: 1,
                salt: String::new(),
                wrapped_key: String::new(),
                hint: None,
            },
            Some("ann".into()),
        );
        let resent = local("resent", "resent", 1, true);
        store.items = vec![
            local("old", "old", 1, false),
            local("edited", "edited", 1, true),
            local("both", "ours", 1, true),
            local("same", "same", 1, true),
            local("gone", "gone", 1, false),
            local("gone-edited", "gone but edited", 1, true),
            local("new", "new", 0, true),
            resent.clone(),
        ];
        store.deleted = ["deleted", "deleted-edited", "deleted-twice"]
            .map(|id| store::DeletedItem {
                id: id.into(),
                revision: 1,
            })
            .into();
        let mut answer = vec![
            remote("old", "updated", 2),
            remote("edited", "previous", 1),
            remote("both", "theirs", 2),
            remote("same", "same", 2),
            remote("deleted", "deleted", 1),
            remote("deleted-edited", "deleted but edited", 2),
            remote("added", "added", 1),
        ];
        answer.push(EncryptedItem {
            id: resent.id.clone(),
            data: resent.data.clone(),
            revision: 2,
        });
        let pushes = reconcile(&mut store, &key, answer).unwrap();
        assert_eq!(
            names(&key, &store.items),
            [
                "added",
                "deleted but edited",
                "edited",
                "gone but edited",
                "new",
                "ours (from this Mac)",
                "resent",
                "same",
                "theirs",
                "updated",
            ]
        );
        assert_eq!(pushes.len(), 5);
        assert!(pushes.contains(&Push::Delete {
            id: "deleted".into(),
            revision: 1
        }));
        for push in &pushes {
            accept(&mut store, push, 7);
        }
        assert!(store.deleted.is_empty());
        assert!(store.items.iter().all(|item| !item.is_changed));
    }

    #[test]
    fn keeps_new_files_and_follows_the_account() {
        let item = |id: &str| LocalItem {
            id: id.into(),
            data: String::new(),
            revision: 1,
            is_changed: false,
        };
        let local = |id: &str, item_id: &str, is_new| LocalFile {
            id: id.into(),
            item_id: item_id.into(),
            info: String::new(),
            is_new,
        };
        let remote = |id: &str, item_id: &str| EncryptedFile {
            id: id.into(),
            item_id: item_id.into(),
            info: String::new(),
        };
        let vault = Vault {
            scheme: 1,
            salt: String::new(),
            wrapped_key: String::new(),
            hint: None,
        };
        let mut store = Store::new(vault, Some("ann".into()));
        store.items = vec![item("a")];
        store.files = vec![
            local("known", "a", false),
            local("gone", "a", false),
            local("new", "a", true),
            local("resent", "a", true),
            local("orphan", "b", true),
        ];
        store.deleted_files = vec!["deleted".into(), "deleted-twice".into()];
        let answer = vec![
            remote("known", "a"),
            remote("resent", "a"),
            remote("deleted", "a"),
            remote("added", "a"),
            remote("other", "b"),
        ];
        let pushes = reconcile_files(&mut store, answer);
        let ids: Vec<_> = store.files.iter().map(|file| file.id.as_str()).collect();
        assert_eq!(ids, ["known", "resent", "added", "new"]);
        assert_eq!(pushes.len(), 2);
        for push in &pushes {
            accept(&mut store, push, 0);
        }
        assert!(store.files.iter().all(|file| !file.is_new));
        assert!(store.deleted_files.is_empty());
    }

    /// Creates the changes for the tests of the order in which they are sent.
    fn sample_pushes() -> Vec<Push> {
        vec![
            Push::Save {
                id: "item".into(),
                data: String::new(),
                revision: 1,
            },
            Push::SaveFile {
                id: "large".into(),
                item_id: "item".into(),
                info: String::new(),
            },
            Push::SaveFile {
                id: "small".into(),
                item_id: "item".into(),
                info: String::new(),
            },
            Push::Delete {
                id: "old-item".into(),
                revision: 1,
            },
            Push::DeleteFile {
                id: "old-file".into(),
            },
        ]
    }

    /// Identifiers of the accepted changes in the order in which they were sent.
    fn accepted_ids(accepted: &[(Push, u32)]) -> Vec<&str> {
        accepted
            .iter()
            .map(|(push, _)| match push {
                Push::Save { id, .. }
                | Push::Delete { id, .. }
                | Push::SaveFile { id, .. }
                | Push::DeleteFile { id } => id.as_str(),
            })
            .collect()
    }

    #[test]
    fn frees_space_before_the_upload_and_continues_after_a_rejection() {
        let (accepted, result) = send_all(sample_pushes(), |push| match push {
            Push::SaveFile { id, .. } if id == "large" => Err(AppError::StorageFull),
            _ => Ok(Some(1)),
        });
        assert_eq!(
            accepted_ids(&accepted),
            ["old-item", "old-file", "item", "small"]
        );
        assert!(matches!(result, Err(AppError::StorageFull)));
    }

    #[test]
    fn asks_to_sign_in_even_after_a_rejection() {
        let (_, result) = send_all(sample_pushes(), |push| match push {
            Push::SaveFile { id, .. } if id == "large" => Err(AppError::StorageFull),
            Push::SaveFile { .. } => Err(AppError::SignedOut),
            _ => Ok(Some(1)),
        });
        assert!(matches!(result, Err(AppError::SignedOut)));
    }

    #[test]
    fn stops_without_a_connection() {
        let (accepted, result) = send_all(sample_pushes(), |push| match push {
            Push::Save { .. } => Err(AppError::Offline),
            _ => Ok(Some(1)),
        });
        assert_eq!(accepted_ids(&accepted), ["old-item", "old-file"]);
        assert!(matches!(result, Err(AppError::Offline)));
    }

    /// Names and contents of the files of an entry.
    fn open_files(name: &str) -> Vec<(String, String)> {
        session::list_files(&find_id(name))
            .unwrap()
            .into_iter()
            .map(|file| {
                let bytes = session::read_file(&file.id).unwrap();
                (file.name, String::from_utf8(bytes.to_vec()).unwrap())
            })
            .collect()
    }

    fn attach(name: &str, file: &str, contents: &str) {
        session::add_file(&find_id(name), file.into(), contents.as_bytes()).unwrap();
    }

    fn pair(name: &str, contents: &str) -> (String, String) {
        (name.into(), contents.into())
    }

    #[test]
    #[ignore = "needs an empty service and an auth server that signs in without a user"]
    fn keeps_files_without_an_account_and_syncs_them() {
        let unlock = |password| session::unlock(password, find_account_vault).unwrap();
        let count = || service::load_files().unwrap().len();

        // Without an account.
        use_computer("files-a");
        account::sign_out().unwrap();
        session::create(PASSWORD, "").unwrap();
        session::save_entry(None, &entry("Server")).unwrap();
        session::save_entry(None, &entry("Old")).unwrap();
        attach("Server", "id_ed25519", "KEY-MARKER-A");
        attach("Server", "cert.pem", "CERT");
        attach("Old", "old.key", "OLD");
        let too_large = vec![0; 10_000_001];
        assert!(matches!(
            session::add_file(&find_id("Old"), "large".into(), &too_large),
            Err(AppError::FileTooLarge)
        ));
        change_password(PASSWORD, OTHER_PASSWORD, "").unwrap();
        session::lock();
        assert!(session::list_files("any").is_err());
        unlock(OTHER_PASSWORD);
        let both = [pair("cert.pem", "CERT"), pair("id_ed25519", "KEY-MARKER-A")];
        assert_eq!(open_files("Server"), both);
        let local = store::load().unwrap().unwrap();
        assert!(!serde_json::to_string(&local).unwrap().contains("ed25519"));
        let old = local
            .files
            .iter()
            .find(|file| file.item_id == find_id("Old"));
        let old = old.unwrap().id.clone();
        for file in &local.files {
            let bytes = store::read_contents(&file.id).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("MARKER"));
        }
        session::delete_entry(&find_id("Old")).unwrap();
        assert!(!store::has_contents(&old));

        // The files move to the account, and another computer downloads them.
        sign_in();
        sync().unwrap();
        assert_eq!(count(), 2);
        use_computer("files-b");
        download().unwrap();
        unlock(OTHER_PASSWORD);
        sync().unwrap();
        assert_eq!(open_files("Server"), both);

        // One computer deletes a file, and the other one adds a file to a deleted entry.
        session::delete_file(&session::list_files(&find_id("Server")).unwrap()[0].id).unwrap();
        sync().unwrap();
        assert_eq!(count(), 1);
        use_computer("files-a");
        unlock(OTHER_PASSWORD);
        sync().unwrap();
        assert_eq!(open_files("Server"), both[1..]);
        session::delete_entry(&find_id("Server")).unwrap();
        sync().unwrap();
        assert_eq!(count(), 0);
        use_computer("files-b");
        unlock(OTHER_PASSWORD);
        attach("Server", "new.key", "NEW");
        sync().unwrap();
        let revived = [pair("id_ed25519", "KEY-MARKER-A"), pair("new.key", "NEW")];
        assert_eq!(open_files("Server"), revived);
        assert_eq!(count(), 2);

        // An entry that changed in both places keeps its files.
        use_computer("files-a");
        unlock(OTHER_PASSWORD);
        sync().unwrap();
        rename("Server", "Server A");
        sync().unwrap();
        use_computer("files-b");
        unlock(OTHER_PASSWORD);
        rename("Server", "Server B");
        attach("Server B", "third.key", "THIRD");
        sync().unwrap();
        assert_eq!(open_files("Server A").len(), 3);

        // A computer with its own vault joins the account with its files.
        use_computer("files-c");
        session::create(PASSWORD, "").unwrap();
        session::save_entry(None, &entry("Server A")).unwrap();
        session::save_entry(None, &entry("Laptop")).unwrap();
        attach("Server A", "c.key", "FROM C");
        attach("Laptop", "laptop.key", "LAPTOP");
        assert!(matches!(sync(), Err(AppError::JoinNeeded)));
        join(OTHER_PASSWORD).unwrap();
        assert_eq!(open_files("Laptop"), [pair("laptop.key", "LAPTOP")]);
        assert_eq!(open_files("Server A").len(), 4);
        assert_eq!(count(), 5);

        // The master password changes on this computer and in the account.
        change_password(OTHER_PASSWORD, PASSWORD, "").unwrap();
        session::lock();
        unlock(PASSWORD);
        sync().unwrap();
        use_computer("files-a");
        unlock(PASSWORD);
        sync().unwrap();
        assert_eq!(open_files("Laptop"), [pair("laptop.key", "LAPTOP")]);
        assert_eq!(open_files("Server A").len(), 4);

        // The vault is deleted from the account, stays on the computer and returns to the account.
        service::delete_vault().unwrap();
        assert!(matches!(sync(), Err(AppError::VaultDeleted)));
        assert_eq!(open_files("Server A").len(), 4);
        sign_in();
        sync().unwrap();
        assert_eq!(count(), 5);

        // The vault is deleted from the account on this computer with the latest entries kept here.
        use_computer("files-d");
        download().unwrap();
        unlock(PASSWORD);
        sync().unwrap();
        rename("Laptop", "Notebook");
        sync().unwrap();
        use_computer("files-a");
        unlock(PASSWORD);
        delete_account_vault().unwrap();
        assert!(!account::is_signed_in().unwrap());
        assert_eq!(open_files("Notebook"), [pair("laptop.key", "LAPTOP")]);
        assert_eq!(open_files("Server A").len(), 4);
        sign_in();
        assert!(service::load_vault().unwrap().is_none());
        sync().unwrap();
        assert_eq!(count(), 5);

        // A computer with a former vault does not delete the new vault of the account.
        service::delete_vault().unwrap();
        use_computer("files-e");
        session::create("another master password", "").unwrap();
        sync().unwrap();
        use_computer("files-d");
        assert!(matches!(delete_everywhere(), Err(AppError::JoinNeeded)));
        unlock(PASSWORD);
        assert!(matches!(delete_account_vault(), Err(AppError::JoinNeeded)));
        assert_eq!(open_files("Notebook").len(), 1);
        assert!(service::load_vault().unwrap().is_some());

        // The vault with a forgotten master password is deleted from both places.
        use_computer("files-e");
        delete_everywhere().unwrap();
        assert!(!store::exists().unwrap());
        assert!(service::load_vault().unwrap().is_none());
        assert!(account::is_signed_in().unwrap());
        assert!(matches!(download(), Err(AppError::NoVault)));
        account::sign_out().unwrap();
    }

    /// Creates an empty directory for the files of one simulated computer.
    fn use_computer(name: &str) {
        session::lock();
        store::set_directory(
            std::env::temp_dir().join(format!("skarb-test-{}/{name}", std::process::id())),
        );
    }

    fn sign_in() {
        account::sign_in(|page| {
            let page = page.to_string();
            std::thread::spawn(move || ureq::get(&page).call().unwrap());
            Ok(())
        })
        .unwrap();
    }

    fn open_names() -> Vec<String> {
        let summary = session::summarize().unwrap();
        assert_eq!(summary.damaged, 0);
        summary
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    fn find_id(name: &str) -> String {
        let summary = session::summarize().unwrap();
        summary
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .id
            .clone()
    }

    fn rename(name: &str, next: &str) {
        let id = find_id(name);
        let version = session::get_entry(&id).unwrap().version;
        session::save_entry(Some(EntryVersion { id, version }), &entry(next)).unwrap();
    }

    const PASSWORD: &str = "master password";
    const OTHER_PASSWORD: &str = "another password";

    #[test]
    #[ignore = "needs an empty service and an auth server that signs in without a user"]
    fn works_without_an_account_and_then_with_one() {
        // Without an account.
        use_computer("a");
        account::sign_out().unwrap();
        assert_eq!(store::load_profile().unwrap(), None);
        assert!(session::create("short", "").is_err());
        session::create(PASSWORD, "").unwrap();
        assert!(matches!(
            session::create(PASSWORD, ""),
            Err(AppError::VaultExists)
        ));
        for name in ["Bank", "Mail", "Old"] {
            session::save_entry(None, &entry(name)).unwrap();
        }
        rename("Mail", "Post");
        session::delete_entry(&find_id("Old")).unwrap();
        session::copy_password(&find_id("Bank")).unwrap();
        assert_eq!(clipboard::read_text().unwrap(), "secret");
        clipboard::clear_secret();
        assert!(clipboard::read_text().is_none());
        assert!(matches!(sync(), Err(AppError::SignedOut)));
        assert!(matches!(
            change_password("wrong", OTHER_PASSWORD, ""),
            Err(AppError::WrongPassword)
        ));
        change_password(PASSWORD, OTHER_PASSWORD, " The comic ").unwrap();
        assert_eq!(
            find_hint(HintSource::Computer).unwrap().as_deref(),
            Some("The comic")
        );
        assert_eq!(find_hint(HintSource::Linked).unwrap(), None);
        assert!(!session::lock_if_idle());
        session::expire();
        assert!(session::lock_if_idle());
        assert!(matches!(session::summarize(), Err(AppError::Locked)));
        let unlock = |password| session::unlock(password, find_account_vault);
        assert!(matches!(unlock(PASSWORD), Err(AppError::WrongPassword)));
        unlock(OTHER_PASSWORD).unwrap();
        assert_eq!(open_names(), ["Bank", "Post"]);
        let file = serde_json::to_string(&store::load().unwrap().unwrap()).unwrap();
        assert!(!file.contains("Bank") && !file.contains("secret"));

        // The vault moves to the account, and another computer downloads it.
        sign_in();
        sync().unwrap();
        assert!(store::load().unwrap().unwrap().owner.is_some());
        let profile = store::load_profile().unwrap().unwrap();
        assert!(profile.user.name.is_some() && profile.user.email.is_some());
        assert!(profile.synced_at.is_some());
        use_computer("b");
        download().unwrap();
        unlock(OTHER_PASSWORD).unwrap();
        assert_eq!(open_names(), ["Bank", "Post"]);

        // Both computers change the same entry and add their own.
        rename("Bank", "Bank B");
        session::save_entry(None, &entry("Only B")).unwrap();
        ACCOUNT.expire_access_token(&account::access_token().unwrap());
        sync().unwrap();
        use_computer("a");
        unlock(OTHER_PASSWORD).unwrap();
        rename("Bank", "Bank A");
        session::delete_entry(&find_id("Post")).unwrap();
        session::save_entry(None, &entry("Only A")).unwrap();
        sync().unwrap();
        let all = ["Bank A (from this Mac)", "Bank B", "Only A", "Only B"];
        assert_eq!(open_names(), all);
        use_computer("b");
        unlock(OTHER_PASSWORD).unwrap();
        let id = find_id("Post");
        let version = session::get_entry(&id).unwrap().version;
        sync().unwrap();
        assert_eq!(open_names(), all);

        // An entry that disappeared while its form was open is saved as a new one.
        session::save_entry(Some(EntryVersion { id, version }), &entry("Post")).unwrap();
        session::delete_entry(&find_id("Post (from this Mac)")).unwrap();
        sync().unwrap();
        assert_eq!(open_names(), all);

        // A computer with its own vault joins the account.
        use_computer("c");
        session::create(PASSWORD, "").unwrap();
        session::save_entry(None, &entry("Only C")).unwrap();
        session::save_entry(None, &entry("Only A")).unwrap();
        assert!(matches!(sync(), Err(AppError::JoinNeeded)));
        assert!(matches!(join(PASSWORD), Err(AppError::WrongPassword)));
        assert_eq!(open_names(), ["Only A", "Only C"]);
        join(OTHER_PASSWORD).unwrap();
        assert_eq!(open_names().len(), 5);
        session::lock();
        unlock(OTHER_PASSWORD).unwrap();
        assert_eq!(open_names().len(), 5);

        // The master password changes on another computer.
        let vault = service::load_vault().unwrap().unwrap();
        let key = crypto::open_vault(&vault, OTHER_PASSWORD).unwrap();
        let changed = crypto::wrap_key(&key, PASSWORD, "New hint").unwrap();
        assert!(service::replace_vault(&changed, &vault).unwrap());
        assert!(matches!(
            change_password(OTHER_PASSWORD, "one more password", ""),
            Err(AppError::JoinNeeded)
        ));
        let hint = |source| find_hint(source).unwrap();
        assert_eq!(hint(HintSource::Computer).as_deref(), Some("The comic"));
        assert_eq!(hint(HintSource::Linked).as_deref(), Some("New hint"));
        assert_eq!(hint(HintSource::Account).as_deref(), Some("New hint"));
        assert!(matches!(sync(), Err(AppError::JoinNeeded)));
        join(PASSWORD).unwrap();
        use_computer("b");
        unlock(PASSWORD).unwrap();
        sync().unwrap();
        assert_eq!(open_names().len(), 5);

        // The vault is deleted from the account and stays on the computer.
        service::delete_vault().unwrap();
        assert!(matches!(sync(), Err(AppError::VaultDeleted)));
        assert!(!account::is_signed_in().unwrap());
        assert_eq!(open_names().len(), 5);
        sign_in();
        sync().unwrap();
        assert_eq!(service::load_items().unwrap().len(), 5);

        service::delete_vault().unwrap();
        account::sign_out().unwrap();
        session::forget().unwrap();
        assert!(matches!(unlock(PASSWORD), Err(AppError::NoVault)));
    }

    #[test]
    #[ignore = "needs the auth server, and the service must not be running"]
    fn opens_and_changes_the_vault_without_a_connection() {
        use_computer("offline");
        sign_in();
        session::create(PASSWORD, "").unwrap();
        session::save_entry(None, &entry("Bank")).unwrap();
        assert!(matches!(sync(), Err(AppError::Offline)));
        session::lock();
        session::unlock(PASSWORD, find_account_vault).unwrap();
        rename("Bank", "Post");
        assert_eq!(open_names(), ["Post"]);
        attach("Post", "id_rsa", "KEY");
        assert!(matches!(sync(), Err(AppError::Offline)));
        assert_eq!(open_files("Post"), [pair("id_rsa", "KEY")]);

        // The vault is locked while the account receives the new master password.
        session::change_password(PASSWORD, OTHER_PASSWORD, "", |_, _| {
            session::lock();
            Ok(())
        })
        .unwrap();
        assert!(session::unlock(PASSWORD, |_| None).is_err());
        session::unlock(OTHER_PASSWORD, |_| None).unwrap();
        assert_eq!(open_names(), ["Post"]);
        account::sign_out().unwrap();
        session::forget().unwrap();
    }
}
