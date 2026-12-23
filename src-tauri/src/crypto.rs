//! @see https://github.com/rus-inozemtsev/skarb#encryption
//! @see https://docs.rs/argon2/latest/argon2/struct.Argon2.html
//! @see https://docs.rs/aes-gcm/latest/aes_gcm/

use aes_gcm::{
    Aes256Gcm, KeyInit,
    aead::{Aead, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::AppError;

/// Combination of algorithms and parameters that the app supports.
const SCHEME: u32 = 1;

/// Memory of the key derivation, in kibibytes.
const MEMORY: u32 = 65536;

/// Number of iterations of the key derivation.
const ITERATIONS: u32 = 3;

/// Number of lanes of the key derivation.
const LANES: u32 = 4;

/// Size of a key, in bytes.
const KEY_SIZE: usize = 32;

/// Size of a nonce, in bytes.
const NONCE_SIZE: usize = 12;

/// Context of the encrypted vault key.
const KEY_CONTEXT: &str = "skarb/v1/key";

/// Key that is erased from memory after use.
pub type Key = Zeroizing<[u8; KEY_SIZE]>;

/// Vault as the service stores it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vault {
    pub scheme: u32,
    pub salt: String,
    pub wrapped_key: String,
}

/// Decrypted fields of an entry.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub login: String,
    pub password: String,
}

/// Decrypts a stored value.
///
/// - separates the nonce from the ciphertext
/// - checks the authenticity of the ciphertext and the context
/// - returns the plaintext, or nothing if the check fails
fn decrypt(key: &Key, context: &str, data: &str) -> Option<Zeroizing<Vec<u8>>> {
    let bytes = BASE64_STANDARD.decode(data).ok()?;
    let (nonce, ciphertext) = bytes.split_at_checked(NONCE_SIZE)?;
    let payload = Payload {
        msg: ciphertext,
        aad: context.as_bytes(),
    };
    Aes256Gcm::new_from_slice(key.as_slice())
        .ok()?
        .decrypt(nonce.try_into().ok()?, payload)
        .ok()
        .map(Zeroizing::new)
}

/// Returns the key of a vault.
///
/// - normalizes the master password
/// - derives the wrapping key with Argon2id
/// - decrypts the vault key
pub fn open_vault(vault: &Vault, password: &str) -> Result<Key, AppError> {
    if vault.scheme != SCHEME {
        return Err(AppError::UnknownScheme);
    }
    let salt = BASE64_STANDARD
        .decode(&vault.salt)
        .map_err(AppError::other)?;
    let normalized = Zeroizing::new(password.nfkc().collect::<String>());
    let params = Params::new(MEMORY, ITERATIONS, LANES, Some(KEY_SIZE)).map_err(AppError::other)?;
    let mut wrapping_key = Key::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(normalized.as_bytes(), &salt, wrapping_key.as_mut_slice())
        .map_err(AppError::other)?;
    let bytes =
        decrypt(&wrapping_key, KEY_CONTEXT, &vault.wrapped_key).ok_or(AppError::WrongPassword)?;
    let mut key = Key::default();
    if bytes.len() != key.len() {
        return Err(AppError::other("the vault key has a wrong size"));
    }
    key.copy_from_slice(&bytes);
    Ok(key)
}

/// Decrypts an entry, or returns nothing if it is damaged.
pub fn decrypt_entry(key: &Key, id: &str, data: &str) -> Option<Entry> {
    let bytes = decrypt(key, &format!("skarb/v1/item/{id}"), data)?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Data that the website encrypted.
    #[derive(Deserialize)]
    struct Sample {
        password: String,
        vault: Vault,
        id: String,
        data: String,
    }

    fn sample() -> Sample {
        serde_json::from_str(include_str!("../tests/website.json")).unwrap()
    }

    #[test]
    fn opens_a_vault_of_the_website() {
        let sample = sample();
        let key = open_vault(&sample.vault, &sample.password).unwrap();
        let entry = decrypt_entry(&key, &sample.id, &sample.data).unwrap();
        assert_eq!(entry.name, "Пошта");
        assert_eq!(entry.login, "ann");
        assert_eq!(entry.password, "correct horse é");
        assert!(decrypt_entry(&key, "another-id", &sample.data).is_none());
        assert!(decrypt_entry(&key, &sample.id, "AAAA").is_none());
    }

    #[test]
    fn rejects_another_password_and_scheme() {
        let mut sample = sample();
        assert!(matches!(
            open_vault(&sample.vault, "another password"),
            Err(AppError::WrongPassword)
        ));
        sample.vault.scheme = 2;
        assert!(matches!(
            open_vault(&sample.vault, &sample.password),
            Err(AppError::UnknownScheme)
        ));
    }
}
