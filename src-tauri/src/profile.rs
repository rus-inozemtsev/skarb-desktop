//! Name and email of the signed-in user and the time of the latest synchronization.
//!
//! @see https://openid.net/specs/openid-connect-core-1_0.html#UserInfo
//! @see https://better-auth.com/docs/plugins/oauth-provider

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{
    account,
    config::{AUTH_URL, SKARB_URL},
    error::AppError,
    http::{CLIENT, convert_error},
    store,
};

/// Signed-in user as the auth service describes them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// Contents of the file that exists while the user is signed in.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub user: User,
    /// Time of the latest successful synchronization, in milliseconds since 1970.
    pub synced_at: Option<u64>,
}

/// State of the synchronization for the settings.
#[derive(Serialize)]
pub struct SyncInfo {
    is_signed_in: bool,
    /// Address of the service without the scheme.
    server: &'static str,
    #[serde(flatten)]
    user: User,
    synced_at: Option<u64>,
}

/// Requests the name and the email of the signed-in user.
fn load_user() -> Result<User, AppError> {
    let token = account::access_token()?;
    let mut answer = CLIENT
        .get(format!("{AUTH_URL}/oauth2/userinfo"))
        .header("authorization", format!("Bearer {token}"))
        .call()
        .map_err(convert_error)?;
    match answer.status().as_u16() {
        200 => answer.body_mut().read_json().map_err(convert_error),
        status => Err(AppError::Failed(format!("userinfo status {status}"))),
    }
}

/// Saves the name and the email of the signed-in user if this computer does not have them.
///
/// - saves an empty profile if the request fails, so that the next synchronization repeats it
pub fn update() -> Result<(), AppError> {
    let mut profile = store::load_profile()?.unwrap_or_default();
    if profile.user.email.is_some() {
        return Ok(());
    }
    match load_user() {
        Ok(user) => profile.user = user,
        Err(error) => eprintln!("Failed to load the name of the user: {error:?}"),
    }
    store::save_profile(&profile)
}

/// Remembers that the synchronization has just succeeded, unless the user has signed out.
pub fn mark_synced() -> Result<(), AppError> {
    let Some(mut profile) = store::load_profile()? else {
        return Ok(());
    };
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(AppError::other)?;
    profile.synced_at = Some(time.as_millis() as u64);
    store::save_profile(&profile)
}

/// Describes the synchronization without a connection.
pub fn describe() -> Result<SyncInfo, AppError> {
    let is_signed_in = account::is_signed_in()?;
    let profile = store::load_profile()?
        .filter(|_| is_signed_in)
        .unwrap_or_default();
    Ok(SyncInfo {
        is_signed_in,
        server: SKARB_URL
            .split_once("://")
            .map_or(SKARB_URL, |(_, host)| host),
        user: profile.user,
        synced_at: profile.synced_at,
    })
}
