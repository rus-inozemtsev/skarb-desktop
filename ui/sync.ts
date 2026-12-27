/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { showEntries } from "./entry-list";
import { loadFiles } from "./file-list";
import { state } from "./state";
import { setStatus } from "./status";
import { showSyncState } from "./sync-state";
import { texts } from "./texts";
import type { Summary } from "./types";

let isSyncNeeded = false;

/**
 * Synchronizes the vault in the background.
 *
 * - runs once more if it was requested during the previous run
 * - shows the new entries and the state of the synchronization
 */
export async function sync() {
  if (state.isSyncing) {
    isSyncNeeded = true;
    return;
  }
  state.isSyncing = true;
  showSyncState(state.syncCode);
  let code: string;
  do {
    isSyncNeeded = false;
    try {
      code = "";
      showEntries(await invoke<Summary>("sync_vault"));
      if (state.screen === "files") {
        await loadFiles();
      }
    } catch (error) {
      code = String(error);
    }
  } while (isSyncNeeded && !code);
  state.isSyncing = false;
  if (!state.isOpen) {
    return;
  }
  if (code === "vault_deleted") {
    setStatus(texts.errors[code] ?? "", "error");
  }
  showSyncState(code);
}
