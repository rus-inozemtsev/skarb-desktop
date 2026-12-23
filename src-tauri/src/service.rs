//! @see https://github.com/rus-inozemtsev/skarb#api
//! @see https://docs.rs/ureq/latest/ureq/struct.RequestBuilder.html

use serde::{Deserialize, de::DeserializeOwned};
use ureq::{Body, http::Response};

use crate::{
    account,
    config::SKARB_URL,
    crypto::Vault,
    error::AppError,
    http::{CLIENT, convert_error},
};

/// Largest accepted size of an answer, in bytes.
const MAX_ANSWER: u64 = 512 * 1024 * 1024;

/// Entry as the service stores it.
#[derive(Deserialize)]
pub struct EncryptedItem {
    pub id: String,
    pub data: String,
}

/// Answer with the vault.
#[derive(Deserialize)]
struct VaultAnswer {
    vault: Option<Vault>,
}

/// Answer with the entries.
#[derive(Deserialize)]
struct ItemsAnswer {
    items: Vec<EncryptedItem>,
}

/// Sends a request with the access token.
fn send(path: &str) -> Result<Response<Body>, AppError> {
    let token = account::access_token()?;
    CLIENT
        .get(format!("{SKARB_URL}{path}"))
        .header("authorization", format!("Bearer {token}"))
        .call()
        .map_err(convert_error)
}

/// Loads data from the service.
///
/// - sends the request
/// - repeats it with a new access token if the service rejects the current one
/// - decodes the answer
fn load<T: DeserializeOwned>(path: &str) -> Result<T, AppError> {
    let mut answer = send(path)?;
    if answer.status().as_u16() == 401 {
        account::expire_access_token();
        answer = send(path)?;
    }
    match answer.status().as_u16() {
        200 => answer
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER)
            .read_json()
            .map_err(convert_error),
        401 => Err(AppError::SignedOut),
        status => Err(AppError::Failed(format!("{path} status {status}"))),
    }
}

/// Loads the vault with its encrypted key.
pub fn load_vault() -> Result<Vault, AppError> {
    load::<VaultAnswer>("/api/vault")?
        .vault
        .ok_or(AppError::NoVault)
}

/// Loads all encrypted entries.
pub fn load_items() -> Result<Vec<EncryptedItem>, AppError> {
    load::<ItemsAnswer>("/api/items").map(|answer| answer.items)
}
