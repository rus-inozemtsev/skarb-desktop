//! @see https://www.rfc-editor.org/rfc/rfc8252#section-7.3
//! @see https://doc.rust-lang.org/std/net/struct.TcpListener.html

use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    thread::sleep,
    time::{Duration, Instant},
};

use url::Url;

use crate::error::AppError;

/// Path to which the browser returns after sign-in.
const PATH: &str = "/callback";

/// Time that the user has to sign in.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Interval between checks for a new connection.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Longest wait for the data of a connection.
const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Largest accepted size of the request line, in bytes.
const MAX_REQUEST_LINE: u64 = 16 * 1024;

/// Page that the browser shows after sign-in.
const DONE_PAGE: &str = include_str!("../pages/done.html");

/// Local address to which the browser returns after sign-in.
pub struct Callback {
    listener: TcpListener,
    /// Address for the authorization request.
    pub redirect_uri: String,
}

impl Callback {
    /// Starts to listen on a free port of the loopback interface.
    pub fn listen() -> Result<Self, AppError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(AppError::other)?;
        listener.set_nonblocking(true).map_err(AppError::other)?;
        let port = listener.local_addr().map_err(AppError::other)?.port();
        Ok(Self {
            listener,
            redirect_uri: format!("http://{}:{port}{PATH}", Ipv4Addr::LOCALHOST),
        })
    }

    /// Waits for the browser to return with the authorization code.
    ///
    /// - skips requests to other addresses and answers with another state
    /// - returns the code
    /// - returns an error if the user declined, the time is over or the sign-in was replaced
    pub fn wait(&self, state: &str, is_current: impl Fn() -> bool) -> Result<String, AppError> {
        let start = Instant::now();
        while start.elapsed() < SIGN_IN_TIMEOUT && is_current() {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(result) = handle(stream, state) {
                        return result;
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => sleep(POLL_INTERVAL),
                Err(error) => return Err(AppError::other(error)),
            }
        }
        Err(AppError::SignInCancelled)
    }
}

/// Reads the address from the first line of an HTTP request.
fn read_target(stream: &TcpStream) -> Option<Url> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TIMEOUT)).ok()?;
    let mut line = String::new();
    BufReader::new(stream.take(MAX_REQUEST_LINE))
        .read_line(&mut line)
        .ok()?;
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    Url::parse("http://localhost").ok()?.join(target).ok()
}

/// Extracts the result of the sign-in from the address of a request.
fn parse_result(target: &Url, state: &str) -> Option<Result<String, AppError>> {
    let find = |name: &str| {
        target
            .query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    if target.path() != PATH || find("state").as_deref() != Some(state) {
        return None;
    }
    Some(find("code").ok_or(AppError::SignInCancelled))
}

/// Answers a connection of the browser and returns the result of the sign-in, if it has one.
fn handle(mut stream: TcpStream, state: &str) -> Option<Result<String, AppError>> {
    let result = read_target(&stream).and_then(|target| parse_result(&target, state));
    let (status, page) = match result {
        Some(_) => ("200 OK", DONE_PAGE),
        None => ("404 Not Found", ""),
    };
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    if let Err(error) = stream.write_all(answer.as_bytes()) {
        eprintln!("Failed to answer the browser: {error}");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_expected_state() {
        let parse = |query: &str| {
            parse_result(
                &Url::parse(&format!("http://localhost{query}")).unwrap(),
                "s",
            )
        };
        assert!(parse("/callback?code=c&state=other").is_none());
        assert!(parse("/other?code=c&state=s").is_none());
        assert_eq!(parse("/callback?code=c&state=s").unwrap().unwrap(), "c");
        assert!(
            parse("/callback?error=access_denied&state=s")
                .unwrap()
                .is_err()
        );
    }
}
