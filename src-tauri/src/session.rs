//! @see https://doc.rust-lang.org/std/sync/struct.Mutex.html

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime},
};

use serde::Serialize;

use crate::{
    clipboard,
    crypto::{self, Entry, Key},
    error::AppError,
    service,
};

/// Time without activity after which the vault is locked.
const IDLE_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Open vault. Its secrets are erased from memory when it is dropped.
struct OpenVault {
    key: Key,
    entries: Vec<(String, Entry)>,
    damaged: usize,
    last_activity: SystemTime,
}

/// Fields of an entry that the window shows. The password is not among them.
#[derive(Serialize)]
pub struct EntrySummary {
    id: String,
    name: String,
    url: String,
    login: String,
    has_password: bool,
}

/// List of the entries for the window.
#[derive(Serialize)]
pub struct Summary {
    entries: Vec<EntrySummary>,
    /// Number of entries that could not be decrypted.
    damaged: usize,
}

/// Current open vault, or nothing if the vault is locked.
static VAULT: Mutex<Option<OpenVault>> = Mutex::new(None);

fn lock_state() -> MutexGuard<'static, Option<OpenVault>> {
    VAULT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Loads and decrypts the entries, and counts the damaged ones.
fn load_entries(key: &Key) -> Result<(Vec<(String, Entry)>, usize), AppError> {
    let items = service::load_items()?;
    let total = items.len();
    let mut entries: Vec<_> = items
        .into_iter()
        .filter_map(|item| {
            let entry = crypto::decrypt_entry(key, &item.id, &item.data)?;
            Some((item.id, entry))
        })
        .collect();
    entries.sort_by_cached_key(|(_, entry)| entry.name.to_lowercase());
    let damaged = total - entries.len();
    Ok((entries, damaged))
}

/// Describes the open vault for the window.
fn summarize(vault: &OpenVault) -> Summary {
    Summary {
        entries: vault
            .entries
            .iter()
            .map(|(id, entry)| EntrySummary {
                id: id.clone(),
                name: entry.name.clone(),
                url: entry.url.clone(),
                login: entry.login.clone(),
                has_password: !entry.password.is_empty(),
            })
            .collect(),
        damaged: vault.damaged,
    }
}

/// Opens the vault with the master password and returns its entries.
pub fn unlock(password: &str) -> Result<Summary, AppError> {
    let key = crypto::open_vault(&service::load_vault()?, password)?;
    let (entries, damaged) = load_entries(&key)?;
    let vault = OpenVault {
        key,
        entries,
        damaged,
        last_activity: SystemTime::now(),
    };
    let summary = summarize(&vault);
    *lock_state() = Some(vault);
    Ok(summary)
}

/// Loads the entries of the open vault again.
///
/// - copies the key to leave the vault available during the request
/// - replaces the entries if the vault is still open
pub fn refresh() -> Result<Summary, AppError> {
    let key = lock_state()
        .as_ref()
        .map(|vault| vault.key.clone())
        .ok_or(AppError::Locked)?;
    let (entries, damaged) = load_entries(&key)?;
    let mut state = lock_state();
    let vault = state.as_mut().ok_or(AppError::Locked)?;
    vault.entries = entries;
    vault.damaged = damaged;
    Ok(summarize(vault))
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

/// Runs an action with an entry of the open vault.
fn with_entry(
    id: &str,
    action: impl FnOnce(&Entry) -> Result<(), AppError>,
) -> Result<(), AppError> {
    let state = lock_state();
    let vault = state.as_ref().ok_or(AppError::Locked)?;
    let (_, entry) = vault
        .entries
        .iter()
        .find(|(entry_id, _)| entry_id == id)
        .ok_or_else(|| AppError::other("the entry does not exist"))?;
    action(entry)
}

/// Copies the password of an entry.
pub fn copy_password(id: &str) -> Result<(), AppError> {
    with_entry(id, |entry| clipboard::copy_secret(&entry.password))
}

/// Copies the login of an entry.
pub fn copy_login(id: &str) -> Result<(), AppError> {
    with_entry(id, |entry| clipboard::copy_text(&entry.login))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account;

    #[test]
    #[ignore = "needs the service with the sample vault and an auth server that signs in without a user"]
    fn signs_in_and_copies_a_password() {
        account::sign_in(|page| {
            let page = page.to_string();
            std::thread::spawn(move || ureq::get(&page).call().unwrap());
            Ok(())
        })
        .unwrap();
        assert!(matches!(unlock("wrong"), Err(AppError::WrongPassword)));
        assert!(matches!(refresh(), Err(AppError::Locked)));

        let sample: serde_json::Value =
            serde_json::from_str(include_str!("../tests/website.json")).unwrap();
        let summary = unlock(sample["password"].as_str().unwrap()).unwrap();
        assert_eq!(summary.entries[0].name, "Пошта");
        assert!(!serde_json::to_string(&summary).unwrap().contains("horse"));

        account::expire_access_token();
        let id = &refresh().unwrap().entries[0].id;
        copy_password(id).unwrap();
        assert_eq!(clipboard::read_text().unwrap(), "correct horse é");
        clipboard::clear_secret();
        assert!(clipboard::read_text().is_none());

        assert!(!lock_if_idle());
        lock_state().as_mut().unwrap().last_activity -= IDLE_LIMIT;
        assert!(lock_if_idle());
        assert!(matches!(copy_password(id), Err(AppError::Locked)));
        account::sign_out().unwrap();
        assert!(matches!(unlock("any"), Err(AppError::SignedOut)));
    }
}
