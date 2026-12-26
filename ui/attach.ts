/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { find } from "./dom";
import { list } from "./elements";
import { findEntries, showEntries } from "./entry-list";
import { showFiles } from "./file-list";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import type { Entry, Summary } from "./types";

/** Position on the page. */
export interface Position {
  x: number;
  y: number;
}

/**
 * Adds files to an entry.
 *
 * - runs the command that chooses the files
 * - shows the files of the entry and synchronizes the vault
 */
async function attach(command: "attach_files" | "attach_dropped", id: string) {
  setStatus("");
  const count = await invoke<number>(command, { entryId: id });
  if (count === 0) {
    return;
  }
  showEntries(await invoke<Summary>("get_summary"));
  const entry = state.entries.find((other) => other.id === id);
  if (entry) {
    await showFiles(entry);
  }
  setStatus(count === 1 ? "The file is attached" : `${count} files attached`);
  void sync();
}

/** Adds files that the user chooses to the open entry. */
export async function attachFiles() {
  if (state.openEntry) {
    await attach("attach_files", state.openEntry.id);
  }
}

/** Finds the entry to which files dropped at a position belong, and its element. */
function findTarget({ x, y }: Position): [Entry, Element] | null {
  if (state.screen === "files" && state.openEntry) {
    return [state.openEntry, find("files")];
  }
  const row = document.elementFromPoint(x, y)?.closest("#entries li");
  const entry = row && findEntries()[[...list.children].indexOf(row)];
  return state.screen === "open" && entry ? [entry, row] : null;
}

/** Marks the element on which the files will be dropped. */
export function markTarget(position: Position | null) {
  for (const element of document.querySelectorAll(".target")) {
    element.classList.remove("target");
  }
  if (position) {
    findTarget(position)?.[1].classList.add("target");
  }
}

/** Adds dropped files to the entry under the pointer. */
export async function dropFiles(position: Position) {
  markTarget(null);
  const target = findTarget(position);
  if (target) {
    await attach("attach_dropped", target[0].id);
  } else if (state.isOpen) {
    setStatus("Drop the files on an entry", "error");
  }
}
