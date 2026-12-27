/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attempt } from "./attempt";
import { find } from "./dom";
import { showEntries } from "./entry-list";
import { loadFiles } from "./file-list";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import { texts } from "./texts";
import type { AttachedFile, Deletion, Entry, Summary } from "./types";

/** Time during which a deletion can be undone, in milliseconds. */
const UNDO_DURATION = 10_000;
let deletionTimer: ReturnType<typeof setTimeout> | undefined;

/** Shows the entries and the files that are left after a deletion or its undoing. */
async function refresh() {
  showEntries(await invoke<Summary>("get_summary"));
  if (state.screen === "files") {
    await loadFiles();
  }
}

/** Forgets the entry or the file that is waiting for its deletion and returns it. */
export function takeDeletion(): Deletion | null {
  const taken = state.deletion;
  state.deletion = null;
  clearTimeout(deletionTimer);
  if (find("status").querySelector("button")) {
    setStatus("");
  }
  return taken;
}

/** Deletes the entry or the file whose time to undo has ended. */
export async function finishDeletion() {
  const taken = takeDeletion();
  if (taken) {
    await invoke(taken.command, { id: taken.id });
    await refresh();
    void sync();
  }
}

/** Returns the entry or the file that is waiting for its deletion. */
export async function undoDeletion() {
  const taken = takeDeletion();
  if (!taken) {
    return;
  }
  if (taken.command === "delete_entry") {
    state.selectedId = taken.id;
  } else {
    state.selectedFileId = taken.id;
  }
  await refresh();
  setStatus(texts.restored);
}

/**
 * Hides an entry or a file and deletes it later.
 *
 * - finishes the previous deletion
 * - hides the entry or the file
 * - shows a button that returns it
 * - deletes it when the time to undo ends
 */
async function startDeletion(next: Deletion) {
  await finishDeletion();
  state.deletion = next;
  deletionTimer = setTimeout(() => void attempt(finishDeletion), UNDO_DURATION);
  await refresh();
  setStatus(texts.deleted, "running");
  const button = document.createElement("button");
  button.type = "button";
  button.tabIndex = 0;
  button.className = "ui-button ui-button-quiet";
  button.innerHTML = `${texts.undo} <kbd class="ui-key">⌘Z</kbd>`;
  button.addEventListener("click", () => void attempt(undoDeletion));
  find("status").append(button);
}

/** Deletes an entry with its files. */
export const deleteEntry = ({ id }: Entry) =>
  startDeletion({ command: "delete_entry", id });

/** Deletes a file. */
export const deleteFile = ({ id }: AttachedFile) =>
  startDeletion({ command: "delete_file", id });
