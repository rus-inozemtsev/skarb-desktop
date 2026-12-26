/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attempt, showError } from "./attempt";
import { finishDeletion } from "./deletion";
import { field } from "./dom";
import { showEntries, showList } from "./entry-list";
import { showLocked } from "./locked";
import { showMessage } from "./message";
import { show } from "./screens";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import { showSyncState } from "./sync-state";
import type { Summary } from "./types";
import { loadHint, setHint } from "./vault-hint";

/** Opens the first screen of a computer without a vault. */
function showWelcome() {
  showMessage({
    title: "Your passwords stay on this Mac",
    text: "Create an encrypted vault. It works without an account and without a connection.",
    action: "Create a vault",
    run: async () => showCreate(),
    other: "I have an account, sign in",
    runOther: () => void attempt(signIn),
  });
}

/** Opens the form with a new master password. */
function showCreate() {
  setStatus("");
  show("create", field("new-password"));
}

/** Opens the form with the master password of the account. */
export function showJoin() {
  void attempt(finishDeletion);
  setStatus("");
  show("join", field("account-password"));
  setHint("account-hint", null);
  void loadHint("account-hint", "account");
}

/** Signs in through the browser and synchronizes the vault. */
export async function signIn() {
  await finishDeletion();
  setStatus("Finish signing in in the browser", "running");
  await invoke("sign_in");
  setStatus("");
  if (!state.isOpen) {
    await start();
    return;
  }
  showList();
  await sync();
  if (state.syncCode === "join_needed" && state.isOpen) {
    showJoin();
  } else if (state.syncCode === "other_account") {
    await invoke("sign_out");
    showError(state.syncCode);
  }
}

/**
 * Opens the first screen.
 *
 * - asks for the master password if this computer has a vault
 * - downloads the vault of a signed-in user
 * - otherwise offers to create a vault
 */
export async function start() {
  const status = await invoke<string>("get_status");
  if (status === "locked") {
    showLocked();
    return;
  }
  if (status === "new") {
    showWelcome();
    return;
  }
  show("loading");
  try {
    await invoke("download");
    showLocked();
  } catch (error) {
    if (error === "no_vault") {
      showCreate();
      return;
    }
    if (error === "signed_out") {
      showWelcome();
      return;
    }
    showMessage({
      title: "The vault is in your account",
      text: "Connect to the internet to copy it to this Mac. After that it opens without a connection.",
      action: "Try again",
      run: start,
      other: "Create another vault on this Mac",
      runOther: showCreate,
    });
    showError(error);
  }
}

/** Shows a vault that was just opened and synchronizes it. */
export function openVault(summary: Summary) {
  state.isOpen = true;
  setStatus("");
  showSyncState("");
  showEntries(summary);
  showList();
  void sync();
}

/** Locks the vault. */
export async function lock() {
  await finishDeletion();
  await invoke("lock");
  setStatus("");
  showLocked();
}
