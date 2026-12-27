# Skarb for Mac

**Status: alpha.**

A password manager that keeps an encrypted vault with passwords and files on the computer. It works without a connection and without an account. With an account of [Skarb](https://github.com/rus-inozemtsev/skarb) the vault syncs with other computers. The app is built with [Tauri](https://v2.tauri.app).

## Use

1. Choose a master password. Nobody can recover it.
2. Add entries with `⌘N`.
3. Type a part of the name, the address or the login, and press `Enter` to copy the password.

Everything works from the keyboard:

| Keys           | Action                                                                 |
| -------------- | ---------------------------------------------------------------------- |
| `⌃⌥⌘P`         | Shows and hides the window from any app, can be changed in Settings    |
| `⌘K`           | Moves the focus to the search                                          |
| `↑` `↓`        | Selects an entry                                                       |
| `Enter`        | Copies the password; on the screen with files, saves one               |
| `Shift+Enter`  | Copies the login                                                       |
| `⌘E`           | Edits the selected entry                                               |
| `⌘Enter`       | Saves the form                                                         |
| `⌘N`           | Adds an entry                                                          |
| `⌘O`           | Opens the files of the selected entry; on their screen, attaches files |
| `⌘⌫`           | Deletes the selected entry or file                                     |
| `⌘Z`           | Undoes the deletion                                                    |
| `⌥G`           | Generates a password in the form                                       |
| `⌥1` `⌥2` `⌥3` | Generates a password of 8, 12 or 16 characters                         |
| `⌥V`           | Shows or hides the password in the form                                |
| `⌘L`           | Locks the vault                                                        |
| `⇧⌘L`          | Signs in or out                                                        |
| `⇧⌘O`          | Opens the website                                                      |
| `⌘U`           | Installs a new version when there is one                               |
| `⌘,`           | Opens the settings                                                     |
| `?` `⌘/`       | Shows the list of the keys                                             |
| `Esc`          | Goes back or clears the search, then hides the window                  |

- An entry can have several files of up to 10 MB, such as SSH keys and certificates. Files can also be dropped on an entry or on the screen with its files.
- A saved file can be read only by the current user of the computer.
- A deleted entry or file disappears at once and can be returned for a few seconds. If the app quits during this time, it is not deleted.
- The app speaks English, Belarusian or Russian: it takes the first of these languages in the language settings of macOS. The texts of the window are in `ui/messages.ts`, the texts of the menu are in `src-tauri/src/messages.rs`.
- With a mouse, a click selects an entry and a double click copies its password. The other actions of the selected entry are at the bottom of the window.
- [The documentation](https://plotno.by/docs/skarb) opens from the menu Help and from the settings.
- Closing the window hides it. The app stays in the Dock. `⌘Q` quits.
- The settings can open the app at login. Its window stays hidden until the global shortcut or a click on the Dock icon.
- A generated password has lowercase and uppercase letters, digits and `_`, at least one of each. A double click selects it as a whole.
- A copied password leaves the clipboard after a delay and when the app quits, unless the clipboard has changed.
- The vault locks after a period without activity and when the app quits.

## Installation

The app offers to move itself to Applications when it runs from the disk image. After that it offers to move the disk image to the Trash. After a refusal it does not ask again.

## Browser extension

[Skarb for Chrome](https://github.com/rus-inozemtsev/skarb-extension) fills in logins and saves new passwords when the user clicks its icon. It is not offered to new users for now, and an installed one keeps working. The app writes its address to `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/by.plotno.skarb.json` when it starts.

## Storage

The vault is in `~/Library/Application Support/by.plotno.skarb/vault.json`. Names, addresses, logins, passwords and notes are encrypted. The optional hint of the master password is not: the app needs it before the vault opens. The app rejects a hint that contains a part of the password. The files of the entries are in the folder `files` next to it. Their contents and names are encrypted too. `vault.json` also has the identifier of the account, and the identifiers, sizes and revisions of the entries. After a sign-in `profile.json` has the name and the email of the user and the time of the last synchronization. The app deletes it when the user signs out. `settings.json` has the global shortcut if the user has changed it. Without an account `vault.json` is the only copy, so include the whole folder in your backups.

## Synchronization

The app exchanges encrypted entries with the account after unlocking, after each change and when the window gets the focus. The rules are in `src-tauri/src/sync.rs`:

- An account without a vault receives the vault of the computer.
- If the account has another vault or master password, the app asks for the master password of the account. The entries of the computer are encrypted with the key of the account and added to it.
- An entry that changed in both places becomes two entries. The version of the computer gets the mark "(from this Mac)".
- An edit or a new file has priority over a deletion.
- Files never change. They are uploaded, downloaded for use without a connection, and deleted together with their entry.
- If the vault is deleted from the account, the computer keeps its copy and the app signs out.
- **Delete the vault from the account** in the settings synchronizes first. The button is hidden while the account has another vault or master password.
- The deletion of a vault with a forgotten master password also deletes it from the account of the signed-in user.
- Signing out leaves the vault on the computer.

A change of the master password goes to the account first and then to the computer, so it needs a connection when the vault is in an account. Another computer asks for the new master password when it syncs or unlocks.

## Security

- The [encryption](https://github.com/rus-inozemtsev/skarb#encryption) is described in the repository of the service. It is in `src-tauri/src/crypto.rs`, with the `argon2` and `aes-gcm` crates of [RustCrypto](https://github.com/RustCrypto).
- The master password never leaves the app. The decrypted passwords stay in the Rust process. The window receives names, addresses and logins, the names of the files, and the password and the notes of one entry while its form is open. It never receives the contents or the paths of files.
- The app signs in with OAuth and PKCE. The refresh token is in the keychain. It gives access only to encrypted data and to the hint of the master password. The sign-in, the global shortcut and the installation come from [plotno-desktop](https://github.com/rus-inozemtsev/plotno-desktop), which all apps share.
- A copied password is marked as concealed, so clipboard managers that support [nspasteboard.org](https://nspasteboard.org) do not save it.
- The app answers the browser extension through a socket in its group container. It accepts only programs with its own signature. The executable that Chrome starts answers only to Google Chrome and to the identifier of the extension.
- An extension receives the entries of the site that is open, without passwords, and the password of the entry that the user chooses. The app compares the registrable domains itself, see `src-tauri/src/sites.rs`.
- Without a sign-in the app sends only requests for updates. At launch, every hour and when the window gets the focus after that time, [plotno-updater](https://github.com/rus-inozemtsev/plotno-updater) asks GitHub for the number of the latest version. The requests contain nothing about the vault.
- An update is installed only when the user asks for it, and only if it is signed with the key of the developer.

## Development

```bash
bun install
bun tauri dev
```

`SKARB_URL` and `SKARB_AUTH_URL` set other addresses of the services when the app is built.

`bun icons` generates the icons from the ornament in `scripts/icons.ts`.

## Checks

`bun install` sets up a pre-commit hook that checks the scripts and the window with the tools of Bun and the format of the Rust code. Run the same checks by hand:

```bash
bun run check
```

Run in `src-tauri` after `bun run build`:

```bash
cargo clippy --all-targets -- -D warnings && cargo test
```

`src-tauri/tests/website.json` has a vault that the former website encrypted. The tests open it. The tests of the synchronization are ignored by default because they need a running service.

## Release

The release uses the Developer ID certificate in the login keychain and the variables `APPLE_SIGNING_IDENTITY`, `APPLE_API_ISSUER`, `APPLE_API_KEY`, `APPLE_API_KEY_PATH`, `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` from `~/.tauri/skarb-desktop.env`. The last two sign the updates. Installed apps accept only updates with this key, so keep a copy of it.

1. Change `version` in `package.json` and commit it.
2. Run `bun release:build`. It builds, signs and notarizes the app.
3. Run `bun release:publish`. It creates the release on GitHub.

## License

[PolyForm Strict License 1.0.0](LICENSE) with [additional permissions](ADDITIONAL-PERMISSIONS.md).
