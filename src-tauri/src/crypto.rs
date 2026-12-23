//! @see https://github.com/rus-inozemtsev/skarb#encryption
//! @see https://docs.rs/argon2/latest/argon2/struct.Argon2.html
//! @see https://docs.rs/aes-gcm/latest/aes_gcm/

use aes_gcm::{
    Aes256Gcm, KeyInit,
    aead::{Aead, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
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

/// Size of a salt, in bytes.
const SALT_SIZE: usize = 16;

/// Size of a nonce, in bytes.
const NONCE_SIZE: usize = 12;

/// Size to a multiple of which the text of an entry is padded, in bytes.
const PADDING_BLOCK: usize = 256;

/// Context of the encrypted vault key.
const KEY_CONTEXT: &str = "skarb/v1/key";

/// Key that is erased from memory after use.
pub type Key = Zeroizing<[u8; KEY_SIZE]>;

/// Vault as the service stores it. Its key is encrypted with the master password.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vault {
    pub scheme: u32,
    pub salt: String,
    pub wrapped_key: String,
}

/// Decrypted fields of an entry.
#[derive(Clone, PartialEq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub login: String,
    pub password: String,
    #[serde(default)]
    pub notes: String,
}

/// Returns the context that binds an encrypted entry to its identifier.
fn item_context(id: &str) -> String {
    format!("skarb/v1/item/{id}")
}

/// Fills an array with random bytes.
fn random_bytes<const N: usize>() -> Result<[u8; N], AppError> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(AppError::other)?;
    Ok(bytes)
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

/// Encrypts bytes.
///
/// - generates a nonce
/// - authenticates the context together with the ciphertext
/// - returns the nonce and the ciphertext in Base64
fn encrypt(key: &Key, context: &str, bytes: &[u8]) -> Result<String, AppError> {
    let nonce = random_bytes::<NONCE_SIZE>()?;
    let payload = Payload {
        msg: bytes,
        aad: context.as_bytes(),
    };
    let ciphertext = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(AppError::other)?
        .encrypt((&nonce).into(), payload)
        .map_err(AppError::other)?;
    Ok(BASE64_STANDARD.encode([nonce.as_slice(), &ciphertext].concat()))
}

/// Derives the wrapping key from the master password.
///
/// - normalizes the master password
/// - runs Argon2id with the salt
fn derive_key(password: &str, salt: &[u8]) -> Result<Key, AppError> {
    let normalized = Zeroizing::new(password.nfkc().collect::<String>());
    let params = Params::new(MEMORY, ITERATIONS, LANES, Some(KEY_SIZE)).map_err(AppError::other)?;
    let mut key = Key::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(normalized.as_bytes(), salt, key.as_mut_slice())
        .map_err(AppError::other)?;
    Ok(key)
}

/// Encrypts the key of a vault with a master password.
pub fn wrap_key(key: &Key, password: &str) -> Result<Vault, AppError> {
    let salt = random_bytes::<SALT_SIZE>()?;
    let wrapping_key = derive_key(password, &salt)?;
    Ok(Vault {
        scheme: SCHEME,
        salt: BASE64_STANDARD.encode(salt),
        wrapped_key: encrypt(&wrapping_key, KEY_CONTEXT, key.as_slice())?,
    })
}

/// Generates the key of a new vault.
pub fn generate_key() -> Result<Key, AppError> {
    random_bytes().map(Key::new)
}

/// Returns the key of a vault.
///
/// - derives the wrapping key from the master password
/// - decrypts the vault key
pub fn open_vault(vault: &Vault, password: &str) -> Result<Key, AppError> {
    if vault.scheme != SCHEME {
        return Err(AppError::UnknownScheme);
    }
    let salt = BASE64_STANDARD
        .decode(&vault.salt)
        .map_err(AppError::other)?;
    let wrapping_key = derive_key(password, &salt)?;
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
    let bytes = decrypt(key, &item_context(id), data)?;
    serde_json::from_slice(&bytes).ok()
}

/// Encrypts an entry.
///
/// - encodes the fields as JSON
/// - pads the text with spaces to hide its exact length
/// - binds the result to the identifier of the entry
pub fn encrypt_entry(key: &Key, id: &str, entry: &Entry) -> Result<String, AppError> {
    let mut text = Zeroizing::new(serde_json::to_vec(entry).map_err(AppError::other)?);
    let size = text.len().next_multiple_of(PADDING_BLOCK);
    text.resize(size, b' ');
    encrypt(key, &item_context(id), &text)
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

    #[test]
    fn opens_what_it_encrypted() {
        let key = generate_key().unwrap();
        let vault = wrap_key(&key, "parole \u{212b}").unwrap();
        assert!(*open_vault(&vault, "parole \u{c5}").unwrap() == *key);
        let sample = sample();
        let entry = decrypt_entry(
            &open_vault(&sample.vault, &sample.password).unwrap(),
            &sample.id,
            &sample.data,
        )
        .unwrap();
        let data = encrypt_entry(&key, "id", &entry).unwrap();
        assert!(decrypt_entry(&key, "id", &data).unwrap() == entry);
        assert!(decrypt_entry(&key, "other", &data).is_none());
        let size = BASE64_STANDARD.decode(&data).unwrap().len();
        assert_eq!((size - NONCE_SIZE - 16) % PADDING_BLOCK, 0);
    }
}
