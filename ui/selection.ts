import { attempt } from "./attempt";
import { copyLogin, copyPassword } from "./copy";
import { deleteEntry, deleteFile } from "./deletion";
import { search } from "./elements";
import { editEntry } from "./entry-form";
import { moveSelection } from "./entry-list";
import { renderFiles, saveFile } from "./file-list";
import { state } from "./state";
import type { AttachedFile, Entry } from "./types";

/**
 * Handles the keys of the list of the files.
 *
 * - arrows select a file
 * - Enter saves the file to the disk
 * - Command and Backspace deletes the file
 */
export function handleFileKey(event: KeyboardEvent) {
  const index = state.files.findIndex(({ id }) => id === state.selectedFileId);
  const file = state.files[index];
  if (!file) {
    return;
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const next = index + (event.key === "ArrowDown" ? 1 : -1);
    state.selectedFileId = state.files[next]?.id ?? state.selectedFileId;
    renderFiles();
  } else if (event.key === "Enter") {
    event.preventDefault();
    void attempt(() => saveFile(file));
  } else if (event.key === "Backspace" && event.metaKey) {
    event.preventDefault();
    deleteFile(file);
  }
}

/** Runs an action with the selected file. */
export function withFile(run: (file: AttachedFile) => Promise<void> | void) {
  const file = state.files.find(({ id }) => id === state.selectedFileId);
  if (file) {
    void attempt(async () => run(file));
  }
}

/** Runs an action with the selected entry. */
export function withSelected(run: (entry: Entry) => Promise<void> | void) {
  const entry = state.entries.find(({ id }) => id === state.selectedId);
  if (entry) {
    void attempt(async () => run(entry));
  }
}

/**
 * Handles the keys of the list.
 *
 * - arrows select an entry
 * - Enter copies the password, with Shift the login
 * - Command and Enter opens the form
 * - Command and Backspace deletes the entry if the search is empty
 */
export function handleListKey(event: KeyboardEvent) {
  if (event.isComposing) {
    return;
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    moveSelection(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Enter") {
    event.preventDefault();
    withSelected(
      event.metaKey ? editEntry : event.shiftKey ? copyLogin : copyPassword,
    );
  } else if (event.key === "Backspace" && event.metaKey && !search.value) {
    event.preventDefault();
    withSelected(deleteEntry);
  }
}
