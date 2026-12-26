/** Text about a deletion that failed without a connection. It disappears when the connection returns. */
export const NO_CONNECTION = "No connection. Try again.";

/** Errors of the synchronization that mean that the account has no space. */
export const FULL_ACCOUNT = ["too_many_items", "storage_full"];

/** Errors of the synchronization that mean that the account has another vault. */
export const OTHER_VAULT = ["join_needed", "other_account"];

/** Texts of the errors by their codes. */
export const ERRORS: Record<string, string> = {
  shortcut_not_allowed:
    "Use two or more of ⌃⌥⇧⌘, including ⌃ or ⌥, with a letter or a digit.",
  shortcut_taken: "Another app uses this shortcut. Choose another one.",
  sign_in_cancelled: "Not signed in",
  wrong_password: "Wrong master password",
  unknown_scheme: "Update the app to open this vault",
  offline: "No connection",
  signed_out: "Not signed in",
  join_needed: "The account has another vault or master password. Sync first.",
  vault_exists: "This Mac already has a vault",
  too_many_items: "The account has the largest number of entries",
  storage_full: "The files of the account take all available space",
  file_too_large: "A file can take up to 10 MB",
  not_a_file: "Folders cannot be attached. Compress the folder first.",
  file_missing: "The file is not on this Mac yet. Connect to sync.",
  other_account:
    "This vault belongs to another account. Sign in to that one to sync.",
  password_unclear:
    "The server did not answer. Keep both master passwords until the next sync.",
  vault_deleted:
    "The vault was deleted from the account. This Mac keeps its copy.",
};

/** Labels of the state of the synchronization by the codes of its errors. */
export const SYNC_LABELS: Record<string, string> = {
  signed_out: "Sign in to sync",
  vault_deleted: "Sign in to sync",
  offline: "No connection",
  join_needed: "Finish syncing",
  other_account: "Another account",
  too_many_items: "Account is full",
  storage_full: "Storage is full",
};

/** Reasons of the errors of the synchronization that differ from the usual texts. */
export const SYNC_ERRORS: Record<string, string> = {
  offline: "The server is not available. Check the internet connection.",
  join_needed:
    "The account has another vault or master password. Enter it to join the vaults.",
  unknown_scheme: "The vault needs a newer version of Skarb. Update the app.",
};

/** Reason of an unexpected error of the synchronization. */
export const SYNC_FAILURE =
  "The server answered with an error. Your changes are safe on this Mac.";
