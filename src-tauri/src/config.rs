//! @see https://doc.rust-lang.org/std/macro.option_env.html

/// Public address of Skarb. It is also the resource for which access tokens are issued.
pub const SKARB_URL: &str = match option_env!("SKARB_URL") {
    Some(url) => url,
    None => "https://skarb.plotno.by",
};

/// Address of the auth API. It is also the issuer of the tokens.
pub const AUTH_URL: &str = match option_env!("SKARB_AUTH_URL") {
    Some(url) => url,
    None => "https://account.plotno.by/api/auth",
};

/// Address of the website with the documentation.
pub const DOCS_ORIGIN: &str = "https://plotno.by";

/// Path of the documentation in each language.
pub const DOCS_PATH: &str = "/docs/skarb";
