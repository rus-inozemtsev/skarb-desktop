//! @see https://github.com/rus-inozemtsev/skarb#api
//! @see https://docs.rs/ureq/latest/ureq/struct.Agent.html#method.run

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::{
    Body,
    http::{Method, Request, Response},
};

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
#[derive(Clone, Deserialize)]
pub struct EncryptedItem {
    pub id: String,
    pub data: String,
    pub revision: u32,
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

/// Answer with an error.
#[derive(Deserialize)]
struct ErrorAnswer {
    error: String,
}

/// Sends a request with the access token.
fn send(method: &Method, path: &str, body: Option<&Value>) -> Result<Response<Body>, AppError> {
    let token = account::access_token()?;
    let request = Request::builder()
        .method(method)
        .uri(format!("{SKARB_URL}{path}"))
        .header("authorization", format!("Bearer {token}"));
    match body {
        Some(body) => {
            let request = request
                .header("content-type", "application/json")
                .body(body.to_string())
                .map_err(AppError::other)?;
            CLIENT.run(request)
        }
        None => CLIENT.run(request.body(()).map_err(AppError::other)?),
    }
    .map_err(convert_error)
}

/// Sends a request to the service.
///
/// - repeats it with a new access token if the service rejects the current one
/// - returns the answer with its status
fn call(
    method: Method,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Response<Body>), AppError> {
    let mut answer = send(&method, path, body)?;
    if answer.status().as_u16() == 401 {
        account::expire_access_token();
        answer = send(&method, path, body)?;
    }
    match answer.status().as_u16() {
        401 => Err(AppError::SignedOut),
        status => Ok((status, answer)),
    }
}

/// Decodes an answer.
fn read<T: DeserializeOwned>(answer: &mut Response<Body>) -> Result<T, AppError> {
    answer
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_json()
        .map_err(convert_error)
}

/// Describes an unexpected status of an answer.
fn unexpected(path: &str, status: u16) -> AppError {
    AppError::Failed(format!("{path} status {status}"))
}

/// Loads data from the service.
fn load<T: DeserializeOwned>(path: &str) -> Result<T, AppError> {
    match call(Method::GET, path, None)? {
        (200, mut answer) => read(&mut answer),
        (status, _) => Err(unexpected(path, status)),
    }
}

/// Loads the vault with its encrypted key, if the account has one.
pub fn load_vault() -> Result<Option<Vault>, AppError> {
    load::<VaultAnswer>("/api/vault").map(|answer| answer.vault)
}

/// Loads all encrypted entries.
pub fn load_items() -> Result<Vec<EncryptedItem>, AppError> {
    load::<ItemsAnswer>("/api/items").map(|answer| answer.items)
}

/// Saves a vault in an account that has none.
pub fn create_vault(vault: &Vault) -> Result<(), AppError> {
    let path = "/api/vault";
    match call(Method::POST, path, Some(&json!(vault)))? {
        (201, _) => Ok(()),
        (status, _) => Err(unexpected(path, status)),
    }
}

/// Saves an entry.
///
/// - replaces the given revision, or creates the entry if the revision is zero
/// - returns the new revision, or nothing if the account has another revision
pub fn save_item(id: &str, data: &str, revision: u32) -> Result<Option<u32>, AppError> {
    let path = format!("/api/items/{id}");
    let body = json!({ "data": data, "revision": revision });
    match call(Method::PUT, &path, Some(&body))? {
        (200 | 201, mut answer) => {
            read::<EncryptedItem>(&mut answer).map(|item| Some(item.revision))
        }
        (409, mut answer) => match read::<ErrorAnswer>(&mut answer)?.error.as_str() {
            "too_many_items" => Err(AppError::TooManyItems),
            _ => Ok(None),
        },
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Deletes the given revision of an entry, and returns false if the account has another revision.
pub fn delete_item(id: &str, revision: u32) -> Result<bool, AppError> {
    let path = format!("/api/items/{id}?revision={revision}");
    match call(Method::DELETE, &path, None)? {
        (204 | 404, _) => Ok(true),
        (409, _) => Ok(false),
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Replaces the encrypted key of the vault as the website does.
#[cfg(test)]
pub fn replace_vault(vault: &Vault, previous: &Vault) -> Result<(), AppError> {
    let path = "/api/vault";
    let mut body = json!(vault);
    body["previousKey"] = json!(previous.wrapped_key);
    match call(Method::PUT, path, Some(&body))? {
        (200, _) => Ok(()),
        (status, _) => Err(unexpected(path, status)),
    }
}

/// Deletes the vault as the website does.
#[cfg(test)]
pub fn delete_vault() -> Result<(), AppError> {
    let path = "/api/vault";
    match call(Method::DELETE, path, None)? {
        (204, _) => Ok(()),
        (status, _) => Err(unexpected(path, status)),
    }
}
