//! @see https://www.rfc-editor.org/rfc/rfc7636
//! @see https://www.rfc-editor.org/rfc/rfc8707
//! @see https://better-auth.com/docs/plugins/oauth-provider

use std::{
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use url::Url;

use crate::{
    callback::Callback,
    config::{AUTH_URL, CLIENT_ID, SKARB_URL},
    error::AppError,
    http::{CLIENT, convert_error},
    keychain, store,
};

/// Permissions that the app requests.
const SCOPE: &str = "openid profile email offline_access";

/// Time before the expiration at which an access token is replaced.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// Access token with the time of its replacement.
struct AccessToken {
    value: String,
    replace_at: Instant,
}

/// Current access token. The lock also prevents parallel use of the refresh token.
static ACCESS: Mutex<Option<AccessToken>> = Mutex::new(None);

/// Number of the latest sign-in attempt.
static ATTEMPT: AtomicUsize = AtomicUsize::new(0);

/// Answer of the token address.
#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

/// Locks the current access token.
fn lock_access() -> MutexGuard<'static, Option<AccessToken>> {
    ACCESS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Generates a random text that is safe in addresses.
fn random_text() -> Result<String, AppError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(AppError::other)?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

/// Requests tokens.
///
/// - sends a form to the token address
/// - returns the signed-out error if the auth service rejects the grant
/// - returns the tokens
fn request_tokens(form: &[(&str, &str)]) -> Result<Tokens, AppError> {
    let common = [("client_id", CLIENT_ID), ("resource", SKARB_URL)];
    let mut answer = CLIENT
        .post(format!("{AUTH_URL}/oauth2/token"))
        .send_form(form.iter().copied().chain(common))
        .map_err(convert_error)?;
    match answer.status().as_u16() {
        200 => answer.body_mut().read_json().map_err(convert_error),
        400 | 401 => Err(AppError::SignedOut),
        status => Err(AppError::Failed(format!("token status {status}"))),
    }
}

/// Saves new tokens and returns the access token.
fn accept_tokens(access: &mut Option<AccessToken>, tokens: Tokens) -> Result<String, AppError> {
    keychain::store(&tokens.refresh_token)?;
    let lifetime = Duration::from_secs(tokens.expires_in).saturating_sub(EXPIRY_MARGIN);
    *access = Some(AccessToken {
        value: tokens.access_token.clone(),
        replace_at: Instant::now() + lifetime,
    });
    Ok(tokens.access_token)
}

/// Returns a valid access token.
///
/// - returns the current token until the time of its replacement
/// - otherwise exchanges the refresh token for new tokens
/// - forgets the refresh token and the profile of the user if the auth service rejects the token
pub fn access_token() -> Result<String, AppError> {
    let mut access = lock_access();
    if let Some(token) = access.as_ref()
        && Instant::now() < token.replace_at
    {
        return Ok(token.value.clone());
    }
    let refresh_token = keychain::load()?.ok_or(AppError::SignedOut)?;
    let result = request_tokens(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", &refresh_token),
    ]);
    if matches!(result, Err(AppError::SignedOut)) {
        *access = None;
        keychain::clear()?;
        store::delete_profile()?;
    }
    accept_tokens(&mut access, result?)
}

/// Claims of an access token that the app reads.
#[derive(Deserialize)]
struct Claims {
    sub: String,
}

/// Returns the identifier of the signed-in user from the access token.
pub fn user_id() -> Result<String, AppError> {
    let token = access_token()?;
    let payload = token
        .split('.')
        .nth(1)
        .ok_or_else(|| AppError::other("the access token has no payload"))?;
    let bytes = BASE64_URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(AppError::other)?;
    serde_json::from_slice::<Claims>(&bytes)
        .map(|claims| claims.sub)
        .map_err(AppError::other)
}

/// Checks that the app has a refresh token.
pub fn is_signed_in() -> Result<bool, AppError> {
    keychain::load().map(|token| token.is_some())
}

/// Marks the current access token as expired.
pub fn expire_access_token() {
    *lock_access() = None;
}

/// Signs the user in through the browser.
///
/// - cancels the previous attempt
/// - opens the authorization page with the given function
/// - waits for the browser to return with a code
/// - exchanges the code for tokens and saves them
/// - forgets the profile of the previous user
pub fn sign_in(open: impl Fn(&str) -> Result<(), AppError>) -> Result<(), AppError> {
    let attempt = ATTEMPT.fetch_add(1, Ordering::SeqCst) + 1;
    let callback = Callback::listen()?;
    let state = random_text()?;
    let verifier = random_text()?;
    let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let page = Url::parse_with_params(
        &format!("{AUTH_URL}/oauth2/authorize"),
        [
            ("response_type", "code"),
            ("client_id", CLIENT_ID),
            ("redirect_uri", &callback.redirect_uri),
            ("scope", SCOPE),
            ("resource", SKARB_URL),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ],
    )
    .map_err(AppError::other)?;
    open(page.as_str())?;

    let code = callback.wait(&state, || ATTEMPT.load(Ordering::SeqCst) == attempt)?;
    let mut access = lock_access();
    let tokens = request_tokens(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &callback.redirect_uri),
        ("code_verifier", &verifier),
    ])?;
    accept_tokens(&mut access, tokens)?;
    store::delete_profile()
}

/// Signs the user out.
///
/// - deletes the tokens and the profile of the user from this computer
/// - revokes the refresh token in the auth service
pub fn sign_out() -> Result<(), AppError> {
    let mut access = lock_access();
    let refresh_token = keychain::load()?;
    *access = None;
    keychain::clear()?;
    store::delete_profile()?;
    if let Some(token) = refresh_token {
        CLIENT
            .post(format!("{AUTH_URL}/oauth2/revoke"))
            .send_form([
                ("client_id", CLIENT_ID),
                ("token", token.as_str()),
                ("token_type_hint", "refresh_token"),
            ])
            .map_err(convert_error)?;
    }
    Ok(())
}
