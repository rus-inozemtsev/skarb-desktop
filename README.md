# Skarb for Mac

An app that finds and copies passwords from the vault of [Skarb](https://github.com/rus-inozemtsev/skarb). It is built with [Tauri](https://v2.tauri.app). Entries are created and changed on the website: <https://skarb.plotno.by>.

## Use

1. Sign in through the browser and enter the master password.
2. Type a part of the name, the address or the login.
3. Press `Enter` to copy the password of the selected entry, or click any entry.

Everything works from the keyboard:

| Keys          | Action                                   |
| ------------- | ---------------------------------------- |
| `⌃⌥⌘P`        | Shows and hides the window from any app  |
| `↑` `↓`       | Selects an entry                         |
| `Enter`       | Copies the password                      |
| `Shift+Enter` | Copies the login                         |
| `⌘N`          | Opens the website to add or edit entries |
| `⌘L`          | Locks the vault                          |
| `⇧⌘L`         | Signs out                                |
| `Esc`         | Clears the search, then hides the window |

- Closing the window hides it. The app stays in the Dock. `⌘Q` quits.
- A copied password leaves the clipboard after a delay and when the app quits, unless the clipboard has changed.
- The vault locks after a period without activity and when the app quits.

The app needs a connection to the service: it does not store the vault on the computer.

## Security

- The [encryption](https://github.com/rus-inozemtsev/skarb#encryption) is the same as on the website. The app only decrypts, in `src-tauri/src/crypto.rs`, with the `argon2` and `aes-gcm` crates of [RustCrypto](https://github.com/RustCrypto).
- The master password never leaves the app. The decrypted passwords stay in the Rust process, and the window receives only names, addresses and logins.
- The app signs in with OAuth and PKCE. The refresh token is in the keychain. It gives access only to encrypted data.
- A copied password is marked as concealed, so clipboard managers that support [nspasteboard.org](https://nspasteboard.org) do not save it.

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

`src-tauri/tests/website.json` has a vault that the website encrypted. The tests open it.

## Release

The release uses the Developer ID certificate in the login keychain and the variables `APPLE_SIGNING_IDENTITY`, `APPLE_API_ISSUER`, `APPLE_API_KEY` and `APPLE_API_KEY_PATH` from `~/.tauri/sontsa-desktop.env`.

1. Change `version` in `package.json` and commit it.
2. Run `bun release:build`. It builds, signs and notarizes the app.
3. Run `bun release:publish`. It creates the release on GitHub.
