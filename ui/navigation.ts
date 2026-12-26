/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attachFiles } from "./attach";
import { attempt } from "./attempt";
import { deleteEntry, deleteFile } from "./deletion";
import { search } from "./elements";
import { addEntry, editEntry } from "./entry-form";
import { clearSearch, focusList, showList } from "./entry-list";
import { showFiles } from "./file-list";
import { menu, setMenu } from "./menu";
import { runMessageOther } from "./message";
import { withFile, withSelected } from "./selection";
import { start } from "./session";
import { state } from "./state";
import { setStatus } from "./status";

/** Returns to the previous screen, or hides the window if there is none. */
export function goBack() {
  if (!menu.hidden) {
    setMenu(false);
    focusList();
  } else if (state.screen === "open" && search.value) {
    clearSearch();
  } else if (state.screen === "message" && state.isOpen) {
    runMessageOther();
  } else if (state.screen === "message" || state.screen === "create") {
    if (state.screen === "create") {
      leave();
    } else {
      void invoke("hide");
    }
  } else if (state.isOpen && state.screen !== "open") {
    leave();
  } else {
    void invoke("hide");
  }
}

/** Closes a form or a message. */
export function leave() {
  setStatus("");
  if (state.isOpen) {
    showList();
  } else {
    void attempt(start);
  }
}

/** Opens the files of the selected entry, or adds files on the screen with the files. */
export function openFiles() {
  if (state.screen === "open") {
    withSelected(showFiles);
  } else if (state.screen === "files") {
    return attachFiles();
  }
}

/** Opens the form with the selected entry. */
export function edit() {
  if (state.screen === "open") {
    withSelected(editEntry);
  }
}

/** Deletes the selected entry or file. */
export function remove() {
  if (state.screen === "open") {
    withSelected(deleteEntry);
  } else if (state.screen === "files") {
    withFile(deleteFile);
  }
}

/** Moves the focus to the search, and from another screen returns to the list. */
export function openSearch() {
  if (state.screen !== "open") {
    leave();
  }
  setMenu(false);
  search.focus();
  search.select();
}

/** Adds files to the open entry on the screen with the files, or an entry on the other screens. */
export function add() {
  return state.screen === "files" ? attachFiles() : addEntry();
}
