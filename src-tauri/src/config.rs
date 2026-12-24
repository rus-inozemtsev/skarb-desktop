//! @see https://doc.rust-lang.org/std/macro.option_env.html

/// Public address of Skarb. It is also the resource for which access tokens are issued.
pub const SKARB_URL: &str = match option_env!("SKARB_URL") {
    Some(url) => url,
    None => "https://skarb.plotno.by",
};

/// Address of the auth API. It is also the issuer of the tokens.
pub const AUTH_URL: &str = match option_env!("SKARB_AUTH_URL") {
    Some(url) => url,
    None => "https://auth.plotno.by/api/auth",
};

/// Identifier of the app in the auth service.
pub const CLIENT_ID: &str = "skarb-desktop";

/// Address of the documentation.
pub const DOCS_URL: &str = "https://plotno.by/docs/skarb";
