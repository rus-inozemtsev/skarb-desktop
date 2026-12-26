//! @see https://github.com/rus-inozemtsev/plotno-desktop
//! @see https://github.com/rus-inozemtsev/skarb#api
//! @see https://docs.rs/ureq/latest/ureq/struct.Agent.html#method.run

use std::time::Duration;

use plotno_desktop::http::CLIENT;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::{
    Body,
    http::{Method, Request, Response},
};

use crate::{
    account::{self, ACCOUNT},
    config::SKARB_URL,
    crypto::Vault,
    error::AppError,
};

/// Largest accepted size of an answer, in bytes.
const MAX_ANSWER: u64 = 512 * 1024 * 1024;

/// Longest duration of a request that transfers a file.
const FILE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Longest time until the start of an answer to a request without a body.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);

/// Entry as the service stores it.
#[derive(Clone, Deserialize)]
pub struct EncryptedItem {
    pub id: String,
    pub data: String,
    pub revision: u32,
}

/// File as the service describes it.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedFile {
    pub id: String,
    pub item_id: String,
    pub info: String,
}

/// Answer with the files.
#[derive(Deserialize)]
struct FilesAnswer {
    files: Vec<EncryptedFile>,
}

/// Body of a request.
enum Content<'a> {
    Empty,
    Json(&'a Value),
    File { info: &'a str, bytes: &'a [u8] },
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

/// Sends a request with an access token.
fn send(
    token: &str,
    method: &Method,
    path: &str,
    content: &Content,
) -> Result<Response<Body>, AppError> {
    let request = Request::builder()
        .method(method)
        .uri(format!("{SKARB_URL}{path}"))
        .header("authorization", format!("Bearer {token}"));
    let answer = match content {
        Content::Json(body) => {
            let request = request
                .header("content-type", "application/json")
                .body(body.to_string())
                .map_err(AppError::other)?;
            CLIENT.run(request)
        }
        Content::File { info, bytes } => {
            let request = request
                .header("content-type", "application/octet-stream")
                .header("x-file-info", *info)
                .body(*bytes)
                .map_err(AppError::other)?;
            let request = CLIENT
                .configure_request(request)
                .timeout_global(Some(FILE_TIMEOUT))
                .build();
            CLIENT.run(request)
        }
        Content::Empty => {
            let request = request.body(()).map_err(AppError::other)?;
            let request = CLIENT
                .configure_request(request)
                .timeout_global(Some(FILE_TIMEOUT))
                .timeout_recv_response(Some(ANSWER_TIMEOUT))
                .build();
            CLIENT.run(request)
        }
    };
    Ok(answer?)
}

/// Sends a request to the service.
///
/// - repeats it with a new access token if the service rejects the current one
/// - returns the answer with its status
fn call(method: Method, path: &str, content: &Content) -> Result<(u16, Response<Body>), AppError> {
    let token = account::access_token()?;
    let mut answer = send(&token, &method, path, content)?;
    if answer.status().as_u16() == 401 {
        ACCOUNT.expire_access_token(&token);
        answer = send(&account::access_token()?, &method, path, content)?;
    }
    match answer.status().as_u16() {
        401 => Err(AppError::SignedOut),
        status => Ok((status, answer)),
    }
}

/// Decodes an answer.
fn read<T: DeserializeOwned>(answer: &mut Response<Body>) -> Result<T, AppError> {
    Ok(answer
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_json()?)
}

/// Describes an unexpected status of an answer.
fn unexpected(path: &str, status: u16) -> AppError {
    AppError::Failed(format!("{path} status {status}"))
}

/// Loads data from the service.
fn load<T: DeserializeOwned>(path: &str) -> Result<T, AppError> {
    match call(Method::GET, path, &Content::Empty)? {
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
    match call(Method::POST, path, &Content::Json(&json!(vault)))? {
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
    match call(Method::PUT, &path, &Content::Json(&body))? {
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
    match call(Method::DELETE, &path, &Content::Empty)? {
        (204 | 404, _) => Ok(true),
        (409, _) => Ok(false),
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Loads the encrypted names of all files.
pub fn load_files() -> Result<Vec<EncryptedFile>, AppError> {
    load::<FilesAnswer>("/api/files").map(|answer| answer.files)
}

/// Uploads a file, and returns false if the account does not have its entry.
pub fn save_file(file: &EncryptedFile, bytes: &[u8]) -> Result<bool, AppError> {
    let path = format!("/api/files/{}?item={}", file.id, file.item_id);
    let content = Content::File {
        info: &file.info,
        bytes,
    };
    match call(Method::PUT, &path, &content)? {
        (200 | 201, _) => Ok(true),
        (404, _) => Ok(false),
        (409, mut answer) => match read::<ErrorAnswer>(&mut answer)?.error.as_str() {
            "storage_full" => Err(AppError::StorageFull),
            error => Err(AppError::other(error)),
        },
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Downloads the encrypted contents of a file, or returns nothing if the account does not have it.
pub fn load_file(id: &str) -> Result<Option<Vec<u8>>, AppError> {
    let path = format!("/api/files/{id}");
    match call(Method::GET, &path, &Content::Empty)? {
        (200, mut answer) => answer
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER)
            .read_to_vec()
            .map(Some)
            .map_err(Into::into),
        (404, _) => Ok(None),
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Deletes a file.
pub fn delete_file(id: &str) -> Result<(), AppError> {
    let path = format!("/api/files/{id}");
    match call(Method::DELETE, &path, &Content::Empty)? {
        (204 | 404, _) => Ok(()),
        (status, _) => Err(unexpected(&path, status)),
    }
}

/// Replaces the encrypted key of the vault, and returns false if the account has another one.
pub fn replace_vault(vault: &Vault, previous: &Vault) -> Result<bool, AppError> {
    let path = "/api/vault";
    let mut body = json!(vault);
    body["previousKey"] = json!(previous.wrapped_key);
    match call(Method::PUT, path, &Content::Json(&body))? {
        (200, _) => Ok(true),
        (409, _) => Ok(false),
        (status, _) => Err(unexpected(path, status)),
    }
}

/// Deletes the vault with all entries and files.
#[cfg(test)]
pub fn delete_vault() -> Result<(), AppError> {
    let path = "/api/vault";
    match call(Method::DELETE, path, &Content::Empty)? {
        (204, _) => Ok(()),
        (status, _) => Err(unexpected(path, status)),
    }
}
