//! @see https://github.com/rus-inozemtsev/skarb#api

use std::sync::{Mutex, PoisonError};

use crate::{
    account,
    crypto::{self, Key, Vault},
    error::AppError,
    service::{self, EncryptedItem},
    session::{self, OpenVault, encrypt_new, mark_conflict},
    store::{self, LocalItem, Store},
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
}

/// Adds the state of the account to the state of this computer.
///
/// - takes entries that changed only in the account
/// - keeps entries that changed only on this computer
/// - if an entry changed in both places, keeps both versions as separate entries
/// - an edit has priority over a deletion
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
        store.items.push(LocalItem {
            id: item.id,
            data: item.data,
            revision: item.revision,
            is_changed: false,
        });
    }
    for mut item in local {
        if item.is_changed {
            item.revision = 0;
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
    }
}

/// Runs an action if the open vault still has the given encrypted key.
fn with_same_vault<T>(
    expected: &Vault,
    action: impl FnOnce(&mut OpenVault) -> Result<T, AppError>,
) -> Result<T, AppError> {
    session::with_vault(|open| {
        if open.store.vault != *expected {
            return Err(AppError::Locked);
        }
        action(open)
    })
}

/// Exchanges the entries of a linked vault with the account.
///
/// - loads the entries and adds them to the vault
/// - sends the changes of this computer
/// - records the accepted changes, even if a later one fails
fn exchange(vault: &Vault) -> Result<(), AppError> {
    let remote = service::load_items()?;
    let pushes = with_same_vault(vault, |open| {
        let mut store = open.store.clone();
        let pushes = reconcile(&mut store, &open.key, remote)?;
        open.commit(store)?;
        Ok(pushes)
    })?;
    let mut accepted = Vec::new();
    let result = pushes.iter().try_for_each(|push| {
        let revision = match push {
            Push::Save { id, data, revision } => service::save_item(id, data, *revision)?,
            Push::Delete { id, revision } => {
                service::delete_item(id, *revision)?.then_some(*revision)
            }
        };
        accepted.extend(revision.map(|revision| (push, revision)));
        Ok(())
    });
    if !accepted.is_empty() {
        with_same_vault(vault, |open| {
            let mut store = open.store.clone();
            for (push, revision) in accepted {
                accept(&mut store, push, revision);
            }
            open.commit(store)
        })?;
    }
    result
}

/// Checks that the vault of this computer can belong to a user.
fn check_owner(store: &Store, user: &str) -> Result<(), AppError> {
    match &store.owner {
        Some(owner) if owner != user => Err(AppError::OtherAccount),
        _ => Ok(()),
    }
}

/// Synchronizes the open vault with the account.
///
/// - creates the vault in an account that has none
/// - keeps the vault on this computer if it was deleted from the account, and signs the user out
/// - asks for the master password of the account if the vaults differ
/// - exchanges the entries
pub fn sync() -> Result<(), AppError> {
    let _exchange = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
    let local = session::with_vault(|open| Ok(open.store.clone()))?;
    let user = account::user_id()?;
    check_owner(&local, &user)?;
    match service::load_vault()? {
        Some(vault) if vault == local.vault => {}
        Some(_) => return Err(AppError::JoinNeeded),
        None if local.owner.is_some() => {
            with_same_vault(&local.vault, |open| {
                let mut store = open.store.clone();
                store.unlink();
                open.commit(store)
            })?;
            if let Err(error) = account::sign_out() {
                eprintln!("Failed to revoke the token: {error:?}");
            }
            return Err(AppError::VaultDeleted);
        }
        None => service::create_vault(&local.vault)?,
    }
    if local.owner.is_none() {
        with_same_vault(&local.vault, |open| {
            let mut store = open.store.clone();
            store.owner = Some(user);
            open.commit(store)
        })?;
    }
    exchange(&local.vault)
}

/// Encrypts the entries of a vault with the key of the vault from the account.
///
/// - keeps a copy of the file if some entries cannot be decrypted
/// - leaves out entries that the account already has
/// - marks the other entries as new
fn rekey(
    open: &OpenVault,
    key: &Key,
    remote: &[EncryptedItem],
) -> Result<Vec<LocalItem>, AppError> {
    let known: Vec<_> = remote
        .iter()
        .filter_map(|item| crypto::decrypt_entry(key, &item.id, &item.data))
        .collect();
    let entries: Vec<_> = open
        .store
        .items
        .iter()
        .filter_map(|item| crypto::decrypt_entry(&open.key, &item.id, &item.data))
        .collect();
    if entries.len() < open.store.items.len() {
        store::back_up()?;
    }
    entries
        .iter()
        .filter(|entry| !known.contains(entry))
        .map(|entry| encrypt_new(key, entry))
        .collect()
}

/// Joins the open vault with the vault of the account.
///
/// - opens the vault of the account with its master password
/// - if the keys differ, encrypts the entries of this computer with the key of the account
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
            store.items = rekey(open, &key, &remote)?;
            store.deleted.clear();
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
    local.items = service::load_items()?
        .into_iter()
        .map(|item| LocalItem {
            id: item.id,
            data: item.data,
            revision: item.revision,
            is_changed: false,
        })
        .collect();
    if store::exists()? {
        return Err(AppError::VaultExists);
    }
    store::save(&local)
}

/// Returns the vault of the account if the user is signed in to the account of the store.
pub fn find_account_vault(local: &Store) -> Option<Vault> {
    if account::user_id().ok()? != *local.owner.as_ref()? {
        return None;
    }
    service::load_vault().ok()?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clipboard, crypto::Entry, session::EntryVersion};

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
        assert!(session::create("short").is_err());
        session::create(PASSWORD).unwrap();
        assert!(matches!(
            session::create(PASSWORD),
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
            session::change_password("wrong", OTHER_PASSWORD),
            Err(AppError::WrongPassword)
        ));
        session::change_password(PASSWORD, OTHER_PASSWORD).unwrap();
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
        assert!(session::summarize().unwrap().is_linked);
        use_computer("b");
        download().unwrap();
        unlock(OTHER_PASSWORD).unwrap();
        assert_eq!(open_names(), ["Bank", "Post"]);

        // Both computers change the same entry and add their own.
        rename("Bank", "Bank B");
        session::save_entry(None, &entry("Only B")).unwrap();
        account::expire_access_token();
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
        session::create(PASSWORD).unwrap();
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

        // The master password changes on the website.
        let vault = service::load_vault().unwrap().unwrap();
        let key = crypto::open_vault(&vault, OTHER_PASSWORD).unwrap();
        let changed = crypto::wrap_key(&key, PASSWORD).unwrap();
        service::replace_vault(&changed, &vault).unwrap();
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
        session::create(PASSWORD).unwrap();
        session::save_entry(None, &entry("Bank")).unwrap();
        assert!(matches!(sync(), Err(AppError::Offline)));
        session::lock();
        session::unlock(PASSWORD, find_account_vault).unwrap();
        rename("Bank", "Post");
        assert_eq!(open_names(), ["Post"]);
        account::sign_out().unwrap();
        session::forget().unwrap();
    }
}
