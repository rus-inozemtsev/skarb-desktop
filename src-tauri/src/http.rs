//! @see https://docs.rs/ureq/latest/ureq/struct.Agent.html

use std::{sync::LazyLock, time::Duration};

use ureq::{Agent, Error};

use crate::error::AppError;

/// Longest duration of a request.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Longest duration of a request that transfers a file.
pub const FILE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// HTTP client. Answers with an error status are returned as usual answers.
pub static CLIENT: LazyLock<Agent> = LazyLock::new(|| {
    Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into()
});

/// Converts an error of the HTTP client.
pub fn convert_error(error: Error) -> AppError {
    match error {
        Error::Io(_) | Error::HostNotFound | Error::ConnectionFailed | Error::Timeout(_) => {
            AppError::Offline
        }
        error => AppError::other(error),
    }
}
