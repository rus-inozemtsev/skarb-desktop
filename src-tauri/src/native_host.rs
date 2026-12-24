//! Passes the messages of the Chrome extension to the running app.
//!
//! @see https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging

use std::{
    env, fs,
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    process::Command,
};

use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::{
    bridge::{self, MAX_REQUEST_SIZE, TIMEOUT},
    error::AppError,
    peer,
};

/// Name of the app for the extension. It is also the identifier of the app.
const NAME: &str = "by.plotno.skarb";

/// Address of the extension. Its identifier follows from the key in the manifest of the extension.
const EXTENSION_ORIGIN: &str = "chrome-extension://idnacpbbklndfpkbkkhkgelbgpfebini/";

/// Directory of Google Chrome in the home directory.
const CHROME_DIRECTORY: &str = "Library/Application Support/Google/Chrome";

/// Directory where Google Chrome looks for the apps that extensions can call.
const HOSTS_DIRECTORY: &str = "NativeMessagingHosts";

/// Part of the path of an app that macOS runs from a temporary place.
const TRANSLOCATION: &str = "/AppTranslocation/";

/// Tells Google Chrome where this app is.
///
/// - skips a build outside of an app bundle, and an app in a temporary place
/// - writes the description of the app if it has changed
pub fn register() -> Result<(), AppError> {
    let executable = env::current_exe().map_err(AppError::other)?;
    let path = executable.to_string_lossy();
    if !path.contains(".app/") || path.contains(TRANSLOCATION) {
        return Ok(());
    }
    let home = env::home_dir().ok_or_else(|| AppError::other("there is no home directory"))?;
    let chrome = home.join(CHROME_DIRECTORY);
    if !chrome.exists() {
        return Ok(());
    }
    let manifest = json!({
        "name": NAME,
        "description": "Skarb password manager",
        "path": path,
        "type": "stdio",
        "allowed_origins": [EXTENSION_ORIGIN],
    });
    let text = serde_json::to_string_pretty(&manifest).map_err(AppError::other)?;
    let directory = chrome.join(HOSTS_DIRECTORY);
    let file = directory.join(format!("{NAME}.json"));
    if fs::read_to_string(&file).is_ok_and(|current| current == text) {
        return Ok(());
    }
    fs::create_dir_all(&directory)
        .and_then(|()| fs::write(&file, text))
        .map_err(AppError::other)
}

/// Checks that Chrome started this process for the extension.
pub fn is_requested() -> bool {
    env::args().nth(1).as_deref() == Some(EXTENSION_ORIGIN)
}

/// Reads a message of Chrome, which starts with its size.
fn read_message() -> io::Result<Zeroizing<Vec<u8>>> {
    let mut input = io::stdin().lock();
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let size = u32::from_ne_bytes(size);
    if u64::from(size) > MAX_REQUEST_SIZE {
        return Err(io::Error::other("the message is too large"));
    }
    let mut message = Zeroizing::new(vec![0; size as usize]);
    input.read_exact(&mut message)?;
    Ok(message)
}

/// Sends a message to Chrome.
fn write_message(message: &[u8]) -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(&(message.len() as u32).to_ne_bytes())?;
    output.write_all(message)?;
    output.flush()
}

/// Sends a request to the socket of the app and returns the answer.
fn ask(socket: &Path, request: &[u8]) -> Result<Zeroizing<Vec<u8>>, AppError> {
    let mut stream = UnixStream::connect(socket).map_err(|_| AppError::NotRunning)?;
    peer::check_own(&stream)?;
    let mut answer = Zeroizing::new(Vec::new());
    stream
        .set_read_timeout(Some(TIMEOUT))
        .and_then(|()| stream.write_all(request))
        .and_then(|()| stream.shutdown(Shutdown::Write))
        .and_then(|()| stream.read_to_end(&mut answer))
        .map_err(AppError::other)?;
    if answer.is_empty() {
        return Err(AppError::other("the app did not answer"));
    }
    Ok(answer)
}

/// Opens the app if it is not running.
fn launch() -> Result<Zeroizing<Vec<u8>>, AppError> {
    let status = Command::new("/usr/bin/open").args(["-b", NAME]).status();
    if status.is_ok_and(|status| status.success()) {
        Ok(Zeroizing::new(br#"{"Ok":"done"}"#.to_vec()))
    } else {
        Err(AppError::other("the app did not open"))
    }
}

/// Finds the answer to a message of the extension.
fn answer(message: &[u8]) -> Result<Zeroizing<Vec<u8>>, AppError> {
    peer::check_browser()?;
    match ask(&bridge::socket_path()?, message) {
        Err(AppError::NotRunning) => {
            let request: Value = serde_json::from_slice(message).map_err(AppError::other)?;
            if request["type"] == "show" {
                launch()
            } else {
                Err(AppError::NotRunning)
            }
        }
        result => result,
    }
}

/// Answers one message of the extension.
pub fn run() -> Result<(), AppError> {
    let message = read_message().map_err(AppError::other)?;
    let answer = match answer(&message) {
        Ok(answer) => answer,
        Err(error) => {
            Zeroizing::new(serde_json::to_vec(&Err::<(), _>(error)).map_err(AppError::other)?)
        }
    };
    write_message(&answer).map_err(AppError::other)
}
