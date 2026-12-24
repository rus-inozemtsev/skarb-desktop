//! @see https://doc.rust-lang.org/std/fmt/trait.Display.html
//! @see https://v2.tauri.app/develop/calling-rust/#error-handling

use std::fmt;

use serde::{Serialize, Serializer};

/// Reason why an action failed.
#[derive(Debug)]
pub enum AppError {
    /// The user is not signed in.
    SignedOut,
    /// The user did not finish the sign-in.
    SignInCancelled,
    /// The user has not created a vault.
    NoVault,
    /// There is already a vault on this computer.
    VaultExists,
    /// The vault of the account has another master password or another key.
    JoinNeeded,
    /// The vault on this computer belongs to another account.
    OtherAccount,
    /// The vault was deleted from the account.
    VaultDeleted,
    /// The account has the largest number of entries.
    TooManyItems,
    /// The files of the account take all available space.
    StorageFull,
    /// The file is larger than the vault accepts.
    FileTooLarge,
    /// A folder cannot be added to an entry.
    NotAFile,
    /// The contents of the file are not on this computer yet.
    FileMissing,
    /// The vault is locked.
    Locked,
    /// The master password does not open the vault.
    WrongPassword,
    /// The vault was encrypted by a newer version of the service.
    UnknownScheme,
    /// The service cannot be reached.
    Offline,
    /// The app does not answer the browser extension, because it is closed.
    NotRunning,
    /// The global shortcut has too few modifier keys or an unsuitable key.
    ShortcutNotAllowed,
    /// Another app uses the global shortcut.
    ShortcutTaken,
    /// Any other failure, with its description.
    Failed(String),
}

impl AppError {
    /// Wraps an unexpected error.
    pub fn other(error: impl fmt::Display) -> Self {
        Self::Failed(error.to_string())
    }

    /// Returns the code of the error for the window.
    fn code(&self) -> &'static str {
        match self {
            Self::SignedOut => "signed_out",
            Self::SignInCancelled => "sign_in_cancelled",
            Self::NoVault => "no_vault",
            Self::VaultExists => "vault_exists",
            Self::JoinNeeded => "join_needed",
            Self::OtherAccount => "other_account",
            Self::VaultDeleted => "vault_deleted",
            Self::TooManyItems => "too_many_items",
            Self::StorageFull => "storage_full",
            Self::FileTooLarge => "file_too_large",
            Self::NotAFile => "not_a_file",
            Self::FileMissing => "file_missing",
            Self::Locked => "locked",
            Self::WrongPassword => "wrong_password",
            Self::UnknownScheme => "unknown_scheme",
            Self::Offline => "offline",
            Self::NotRunning => "not_running",
            Self::ShortcutNotAllowed => "shortcut_not_allowed",
            Self::ShortcutTaken => "shortcut_taken",
            Self::Failed(_) => "failed",
        }
    }
}

impl Serialize for AppError {
    /// Writes the code of the error and prints the description of an unexpected failure.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Self::Failed(details) = self {
            eprintln!("The action failed: {details}");
        }
        serializer.serialize_str(self.code())
    }
}
