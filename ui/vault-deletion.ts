/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attempt, showError } from "./attempt";
import { finishDeletion, takeDeletion } from "./deletion";
import { find } from "./dom";
import { list } from "./elements";
import { showEntries } from "./entry-list";
import { showLocked } from "./locked";
import { showMessage } from "./message";
import { start } from "./session";
import { showSettings } from "./settings";
import { state } from "./state";
import { setStatus } from "./status";
import { showSyncState } from "./sync-state";
import { ERRORS, FULL_ACCOUNT, OTHER_VAULT } from "./texts";
import type { Summary, SyncInfo } from "./types";

/** Returns the state of the synchronization, or nothing if the vault cannot be read. */
async function loadSyncInfo(): Promise<SyncInfo | null> {
  try {
    return await invoke<SyncInfo>("get_sync_info");
  } catch {
    return null;
  }
}

/**
 * Asks whether to delete the vault from this computer and deletes it.
 *
 * - tells whether the account has a copy
 */
export async function forgetVault(cancel: () => void) {
  const info = await loadSyncInfo();
  showMessage({
    title: "Delete the vault from this Mac?",
    text:
      info?.is_linked !== false
        ? "Nobody can recover a master password. Entries that are not in your account will be lost forever. The account keeps its own copy."
        : "All passwords and files on this Mac will be deleted forever. They are not in an account, and nobody can restore them.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      takeDeletion();
      await invoke("forget");
      await startAgain();
    },
    other: "Cancel",
    runOther: cancel,
  });
  find("message-other").focus();
}

/** Erases the deleted vault from the window and opens the first screen. */
async function startAgain() {
  state.isOpen = false;
  state.entries = [];
  list.replaceChildren();
  await start();
}

/**
 * Asks whether to delete the vault whose master password is forgotten.
 *
 * - deletes it from this computer and from the account of the signed-in user
 * - without an account or a sign-in deletes it only from this computer
 * - offers to delete it only from this computer if the account has another vault
 */
export async function forgetPassword() {
  const info = await loadSyncInfo();
  if (!info?.is_signed_in || !info.is_linked) {
    await forgetVault(showLocked);
    return;
  }
  showMessage({
    title: "Delete the vault and start over?",
    text: "It will be deleted from this Mac and your account forever. Copies on your other Macs still need their master password.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      try {
        await invoke("delete_everywhere");
      } catch (error) {
        if (!OTHER_VAULT.includes(String(error))) {
          throw error;
        }
        await forgetVault(showLocked);
        return;
      }
      await startAgain();
    },
    other: "Cancel",
    runOther: showLocked,
  });
  find("message-other").focus();
}

/** Synchronizes the vault and returns the code of the error that prevents its deletion from the account. */
async function prepareAccountDeletion(): Promise<string> {
  await finishDeletion();
  setStatus("Syncing…", "running");
  try {
    showEntries(await invoke<Summary>("sync_vault"));
    return "";
  } catch (error) {
    const code = String(error);
    return FULL_ACCOUNT.includes(code) ? "" : code;
  }
}

/**
 * Asks whether to delete the vault from the account and deletes it.
 *
 * - synchronizes the vault before the question
 * - returns to the settings
 */
export async function deleteAccountVault() {
  const code = await prepareAccountDeletion();
  if (!state.isOpen || state.screen !== "settings") {
    return;
  }
  if (code) {
    showSyncState(code);
    await showSettings();
    if (code === "locked" || code === "vault_deleted") {
      showError(code);
    }
    return;
  }
  showMessage({
    title: "Delete the vault from the account?",
    text: "The copy in the account cannot be restored. All your Macs will be signed out and stop syncing. Each keeps its own copy.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      await invoke("delete_account_vault");
      if (!state.isOpen) {
        return;
      }
      showSyncState("vault_deleted");
      await showSettings();
      setStatus(ERRORS.vault_deleted ?? "");
    },
    other: "Cancel",
    runOther: () => {
      void attempt(() => showSettings(find("delete-account-vault")));
    },
  });
  find("message-other").focus();
}
