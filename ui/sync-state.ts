/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attempt } from "./attempt";
import { find } from "./dom";
import { menuButton } from "./menu";
import { state } from "./state";
import {
  ERRORS,
  OTHER_VAULT,
  SYNC_ERRORS,
  SYNC_FAILURE,
  SYNC_LABELS,
} from "./texts";
import type { SyncInfo } from "./types";

/** Errors of the synchronization that need an action of the user. */
const ATTENTION = [
  "join_needed",
  "other_account",
  "too_many_items",
  "storage_full",
];

/** Format of the time of the latest synchronization. */
const CLOCK = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });

/** Format of the date of the latest synchronization. */
const DAY = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium" });

/** Shows the state of the synchronization. */
export function showSyncState(code: string) {
  state.syncCode = code;
  const label = state.isSyncing
    ? "Syncing…"
    : code
      ? (SYNC_LABELS[code] ?? "Could not sync")
      : "Synced";
  find("sync").textContent = label;
  menuButton.classList.toggle("attention", ATTENTION.includes(code));
  if (state.screen === "settings") {
    void attempt(showSyncInfo);
  }
}

/** Describes a time, with a word instead of the date for the current day. */
function describeTime(time: number): string {
  const date = new Date(time);
  const clock = CLOCK.format(date);
  return date.toDateString() === new Date().toDateString()
    ? `Today, ${clock}`
    : `${DAY.format(date)}, ${clock}`;
}

/**
 * Shows the account, the server and the result of the latest synchronization in the settings.
 *
 * - without an account shows only the button that signs in
 * - shows the reason of an error and keeps the time of the latest success
 */
export async function showSyncInfo() {
  const info = await invoke<SyncInfo>("get_sync_info");
  const isOn = info.is_signed_in;
  const code = isOn && !state.isSyncing ? state.syncCode : "";
  const isOffline = code === "offline";
  const syncButton = find<HTMLButtonElement>("sync-now");
  const accountButton = find("account");
  find("sync-off").hidden = isOn;
  find("sync-details").hidden = !isOn;
  find("delete-account-vault").hidden =
    !isOn || !info.is_linked || OTHER_VAULT.includes(state.syncCode);
  syncButton.hidden = !isOn;
  find("sync-state").textContent = !isOn
    ? ""
    : state.isSyncing
      ? "Syncing…"
      : isOffline
        ? "No connection"
        : code
          ? "Could not sync"
          : info.synced_at
            ? "Synced"
            : "";
  find("sync-name").textContent = info.name;
  find("sync-email").textContent = info.email ?? (info.name ? "" : "Not yet");
  find("sync-email").classList.toggle("muted", Boolean(info.name));
  find("sync-server").textContent = info.server;
  find("sync-time").textContent = info.synced_at
    ? describeTime(info.synced_at)
    : "Not yet";
  find("sync-error").textContent = code
    ? (SYNC_ERRORS[code] ?? ERRORS[code] ?? SYNC_FAILURE)
    : "";
  syncButton.setAttribute("aria-disabled", String(state.isSyncing));
  syncButton.textContent =
    code === "join_needed"
      ? "Enter the master password"
      : code
        ? "Try again"
        : "Sync now";
  accountButton.className = `ui-button ${isOn ? "ui-button-quiet" : "ui-button-primary"}`;
  accountButton.innerHTML = `${isOn ? "Sign out" : "Sign in"} <kbd class="ui-key">⇧⌘L</kbd>`;
}
