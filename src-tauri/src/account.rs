//! @see https://github.com/rus-inozemtsev/plotno-desktop#sign-in

use plotno_desktop::{
    account::{Account, Options},
    error::Error,
};

use crate::{
    config::{AUTH_URL, SKARB_URL},
    error::AppError,
    messages::TEXTS,
    store,
};

/// Account of the user on this computer.
pub static ACCOUNT: Account = Account::new(Options {
    app: "Skarb",
    is_dark: true,
    auth_url: AUTH_URL,
    client_id: "skarb-desktop",
    resource: SKARB_URL,
    keychain_service: if cfg!(test) {
        "by.plotno.skarb.test"
    } else {
        "by.plotno.skarb"
    },
});

/// Converts the result of a request.
///
/// - deletes the profile if the sign-in has ended, and logs a failure of the deletion
fn check<T>(result: Result<T, Error>) -> Result<T, AppError> {
    if matches!(result, Err(Error::SignedOut))
        && let Err(error) = store::delete_profile()
    {
        eprintln!("Failed to delete the profile: {error:?}");
    }
    result.map_err(Into::into)
}

/// Returns a valid access token.
pub fn access_token() -> Result<String, AppError> {
    check(ACCOUNT.access_token())
}

/// Returns the identifier of the user.
pub fn user_id() -> Result<String, AppError> {
    check(ACCOUNT.user_id())
}

/// Checks that this computer has a refresh token.
pub fn is_signed_in() -> Result<bool, AppError> {
    Ok(ACCOUNT.is_signed_in()?)
}

/// Signs the user in through the browser.
///
/// - deletes the profile of the previous user
/// - opens the sign-in page and saves the refresh token
/// - deletes the profile that a synchronization saved during the sign-in
pub fn sign_in(open: impl FnOnce(&str) -> Result<(), AppError>) -> Result<(), AppError> {
    store::delete_profile()?;
    ACCOUNT.sign_in(TEXTS.language, open)?;
    if let Err(error) = store::delete_profile() {
        eprintln!("Failed to delete the profile: {error:?}");
    }
    Ok(())
}

/// Signs the user out.
///
/// - deletes the profile
/// - deletes the refresh token and revokes it
pub fn sign_out() -> Result<(), AppError> {
    store::delete_profile()?;
    Ok(ACCOUNT.sign_out()?)
}
