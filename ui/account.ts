/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { showError } from "./attempt";
import { showList } from "./entry-list";
import { showJoin, signIn } from "./session";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import { showSyncState } from "./sync-state";
import { texts } from "./texts";

/** Signs out. The vault stays open. */
async function signOut() {
  await invoke("sign_out");
  setStatus(texts.signedOut);
}

/** Signs in, or signs out if the user is signed in. */
export async function toggleAccount() {
  if (await invoke<boolean>("is_signed_in")) {
    await signOut();
    showSyncState("signed_out");
    if (state.screen !== "settings") {
      showList();
    }
  } else {
    await signIn();
  }
}

/** Runs the action that the state of the synchronization needs. */
export async function resolveSync() {
  if (state.syncCode === "signed_out" || state.syncCode === "vault_deleted") {
    await signIn();
  } else if (state.syncCode === "join_needed") {
    showJoin();
  } else {
    await sync();
    if (state.syncCode && state.screen !== "settings") {
      showError(state.syncCode);
    }
  }
}
