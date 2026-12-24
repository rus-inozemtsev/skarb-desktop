//! Answers the requests of the browser extensions.
//!
//! @see https://doc.rust-lang.org/std/os/unix/net/struct.UnixListener.html
//! @see https://developer.apple.com/documentation/xcode/configuring-app-groups
//! @see https://v2.tauri.app/develop/calling-frontend/#event-system

use std::{
    fs::{self, Permissions},
    io::{ErrorKind, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    thread,
    time::Duration,
};

use objc2_foundation::{NSFileManager, ns_string};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use zeroize::Zeroizing;

use crate::{clipboard, crypto::Entry, error::AppError, peer, session, sites::Site, store, window};

/// Name of the socket in the container of the app group.
const SOCKET: &str = "s.sock";

/// Permissions of the socket, which only the user can open.
const SOCKET_MODE: u32 = 0o600;

/// Largest size of a request, in bytes.
pub const MAX_REQUEST_SIZE: u64 = 64 * 1024;

/// Time in which the other side has to send or receive a message.
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// Event that tells the window that an extension changed the vault.
const CHANGED_EVENT: &str = "vault-changed";

/// Request of an extension.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request {
    /// Finds the entries of the site of a page.
    List { url: String },
    /// Returns the login and the password of an entry of the site.
    Fill { id: String, url: String },
    /// Copies the password of an entry of the site.
    CopyPassword { id: String, url: String },
    /// Copies a generated password.
    CopyText { text: Zeroizing<String> },
    /// Saves a new entry for the site.
    Save {
        url: String,
        name: String,
        login: String,
        password: Zeroizing<String>,
    },
    /// Shows the window of the app.
    Show,
}

/// Entry in the list of an extension.
#[derive(Debug, PartialEq, Serialize)]
struct Login {
    id: String,
    name: String,
    login: String,
    has_password: bool,
}

/// Successful answer to an extension.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    Entries(Vec<Login>),
    Credentials {
        login: String,
        password: Zeroizing<String>,
    },
    Done,
}

/// Returns the path of the socket.
pub fn socket_path() -> Result<PathBuf, AppError> {
    let group = ns_string!("54K55SFZ83.by.plotno.skarb");
    let container = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(group)
        .and_then(|url| url.path())
        .ok_or_else(|| AppError::other("the container of the app group is not available"))?;
    Ok(PathBuf::from(container.to_string()).join(SOCKET))
}

/// Reads the address of a page.
fn parse_page(url: &str) -> Result<Site, AppError> {
    Site::parse(url).ok_or_else(|| AppError::other("the page is not a website"))
}

/// Checks that the address of an entry belongs to the site of a page.
fn belongs(entry: &Entry, page: &Site) -> bool {
    Site::parse(&entry.url).is_some_and(|site| site.matches(page))
}

/// Finds the entries of the site of a page. The entries with the same host are the first.
fn list(url: &str) -> Result<Vec<Login>, AppError> {
    if !store::exists()? {
        return Err(AppError::NoVault);
    }
    let page = parse_page(url)?;
    let mut found = session::collect_entries(|id, entry| {
        let site = Site::parse(&entry.url)?;
        site.matches(&page).then(|| {
            let login = Login {
                id: id.into(),
                name: entry.name.clone(),
                login: entry.login.clone(),
                has_password: !entry.password.is_empty(),
            };
            (!site.has_same_host(&page), login)
        })
    })?;
    found.sort_by_key(|(is_other_host, _)| *is_other_host);
    Ok(found.into_iter().map(|(_, login)| login).collect())
}

/// Runs an action with an entry if it belongs to the site of a page.
fn with_site_entry<T>(
    id: &str,
    url: &str,
    action: impl FnOnce(&Entry) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let page = parse_page(url)?;
    session::with_entry(id, |entry| {
        if belongs(entry, &page) {
            action(entry)
        } else {
            Err(AppError::other("the entry belongs to another site"))
        }
    })
}

/// Does what an extension asks.
fn handle(request: Request) -> Result<Answer, AppError> {
    session::touch();
    match request {
        Request::List { url } => list(&url).map(Answer::Entries),
        Request::Fill { id, url } => with_site_entry(&id, &url, |entry| {
            Ok(Answer::Credentials {
                login: entry.login.clone(),
                password: Zeroizing::new(entry.password.clone()),
            })
        }),
        Request::CopyPassword { id, url } => {
            with_site_entry(&id, &url, |entry| clipboard::copy_secret(&entry.password))
                .map(|()| Answer::Done)
        }
        Request::CopyText { text } => clipboard::copy_secret(&text).map(|()| Answer::Done),
        Request::Save {
            url,
            name,
            login,
            password,
        } => {
            let entry = Entry {
                name,
                url: parse_page(&url)?.origin(),
                login,
                password: password.to_string(),
                notes: String::new(),
            };
            session::save_entry(None, &entry).map(|_| Answer::Done)
        }
        Request::Show => Ok(Answer::Done),
    }
}

/// Answers one request.
///
/// - checks that a part of Skarb sent it
/// - does what it asks
/// - shows or notifies the window
/// - sends the result
fn serve(app: &AppHandle, mut stream: UnixStream) -> Result<(), AppError> {
    peer::check_own(&stream)?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(TIMEOUT)))
        .map_err(AppError::other)?;
    let mut text = Zeroizing::new(Vec::new());
    Read::by_ref(&mut stream)
        .take(MAX_REQUEST_SIZE)
        .read_to_end(&mut text)
        .map_err(AppError::other)?;
    let request: Request = serde_json::from_slice(&text).map_err(AppError::other)?;
    let is_show = matches!(request, Request::Show);
    let is_save = matches!(request, Request::Save { .. });
    let result = handle(request);
    if is_show {
        window::show(app);
    }
    if is_save && result.is_ok() {
        app.emit(CHANGED_EVENT, ()).map_err(AppError::other)?;
    }
    let answer = Zeroizing::new(serde_json::to_vec(&result).map_err(AppError::other)?);
    stream
        .write_all(&answer)
        .and_then(|()| stream.shutdown(Shutdown::Write))
        .map_err(AppError::other)
}

/// Opens the socket. A socket of a previous launch is replaced.
fn listen() -> Result<UnixListener, AppError> {
    let path = socket_path()?;
    match fs::remove_file(&path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(AppError::other(error)),
        _ => {}
    }
    let listener = UnixListener::bind(&path).map_err(AppError::other)?;
    fs::set_permissions(&path, Permissions::from_mode(SOCKET_MODE)).map_err(AppError::other)?;
    Ok(listener)
}

/// Starts a thread that answers the extensions.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let listener = match listen() {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("Browser extensions are not available: {error:?}");
                return;
            }
        };
        for stream in listener.incoming() {
            if let Err(error) = stream
                .map_err(AppError::other)
                .and_then(|stream| serve(&app, stream))
            {
                eprintln!("Failed to answer an extension: {error:?}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use serde_json::json;

    use super::*;

    const PAGE: &str = "https://login.example.com/session?next=1";

    /// Answers a request in the format of the extension.
    fn ask(request: serde_json::Value) -> serde_json::Value {
        serde_json::to_value(handle(serde_json::from_value(request).unwrap())).unwrap()
    }

    /// Asks for the entries of a page and returns their logins.
    fn logins(url: &str) -> Vec<String> {
        let answer = ask(json!({ "type": "list", "url": url }));
        let entries = answer["Ok"]["entries"].as_array().unwrap();
        entries
            .iter()
            .map(|entry| entry["login"].as_str().unwrap().into())
            .collect()
    }

    #[test]
    fn gives_entries_only_to_their_site() {
        let directory = env::temp_dir().join(format!("skarb-bridge-{}", process::id()));
        store::set_directory(directory.clone());
        let list = json!({ "type": "list", "url": PAGE });
        assert_eq!(ask(list.clone()), json!({ "Err": "no_vault" }));

        session::create("a long password", "").unwrap();
        let save = |url: &str, login: &str| {
            let request = json!({ "type": "save", "url": url, "name": "Example", "login": login, "password": "secret" });
            assert_eq!(ask(request), json!({ "Ok": "done" }));
        };
        save("https://example.com/register", "bob");
        save(PAGE, "ann");
        save("https://example.org", "eve");
        assert_eq!(logins(PAGE), ["ann", "bob"]);
        assert_eq!(logins("https://example.com"), ["bob", "ann"]);
        assert!(logins("https://example.com.evil.net").is_empty());
        assert!(logins("http://example.com").is_empty());

        let answer = ask(list.clone());
        let entry = &answer["Ok"]["entries"][0];
        assert_eq!(entry.get("password"), None);
        let fill = |url: &str| ask(json!({ "type": "fill", "id": entry["id"], "url": url }));
        assert_eq!(
            fill(PAGE),
            json!({ "Ok": { "credentials": { "login": "ann", "password": "secret" } } })
        );
        assert_eq!(fill("https://evil.net"), json!({ "Err": "failed" }));
        let copy = json!({ "type": "copy_password", "id": entry["id"], "url": "https://evil.net" });
        assert_eq!(ask(copy), json!({ "Err": "failed" }));
        let addresses = session::collect_entries(|_, entry| Some(entry.url.clone())).unwrap();
        assert!(addresses.contains(&"https://login.example.com".into()));

        session::lock();
        assert_eq!(ask(list), json!({ "Err": "locked" }));
        assert_eq!(fill(PAGE), json!({ "Err": "locked" }));
        fs::remove_dir_all(directory).unwrap();
    }
}
