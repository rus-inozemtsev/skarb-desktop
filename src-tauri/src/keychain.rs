//! @see https://docs.rs/security-framework/latest/security_framework/passwords/index.html

use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

use crate::{config::CLIENT_ID, error::AppError};

/// Name of the keychain item with the refresh token.
const SERVICE: &str = if cfg!(test) {
    "by.plotno.skarb.test"
} else {
    "by.plotno.skarb"
};

/// Status of the keychain about a missing item.
const NOT_FOUND: i32 = -25300;

/// Returns the refresh token, or nothing if the user is not signed in.
pub fn load() -> Result<Option<String>, AppError> {
    match get_generic_password(SERVICE, CLIENT_ID) {
        Ok(token) => String::from_utf8(token).map(Some).map_err(AppError::other),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        Err(error) => Err(AppError::other(error)),
    }
}

/// Saves the refresh token.
pub fn store(token: &str) -> Result<(), AppError> {
    set_generic_password(SERVICE, CLIENT_ID, token.as_bytes()).map_err(AppError::other)
}

/// Deletes the refresh token.
pub fn clear() -> Result<(), AppError> {
    match delete_generic_password(SERVICE, CLIENT_ID) {
        Err(error) if error.code() != NOT_FOUND => Err(AppError::other(error)),
        _ => Ok(()),
    }
}
