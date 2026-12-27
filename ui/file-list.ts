/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { attempt } from "./attempt";
import { createIcon, createRow, find } from "./dom";
import { fileList } from "./elements";
import { showList } from "./entry-list";
import { show } from "./screens";
import { state } from "./state";
import { setStatus } from "./status";
import { texts } from "./texts";
import type { AttachedFile, Entry } from "./types";

/** Format of the size of a file in kilobytes and megabytes. */
const SIZE = new Intl.NumberFormat(texts.formats, {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

/** Formats the size of a file. */
function formatSize(size: number): string {
  if (size < 1000) {
    return `${size} ${texts.sizes.bytes}`;
  }
  return size < 1_000_000
    ? `${SIZE.format(size / 1000)} ${texts.sizes.kilobytes}`
    : `${SIZE.format(size / 1_000_000)} ${texts.sizes.megabytes}`;
}

/** Creates the row of a file. */
function createFileRow(file: AttachedFile): HTMLLIElement {
  const row = createRow(
    createIcon("clip"),
    file.name,
    formatSize(file.size),
    file.id === state.selectedFileId,
  );
  row.addEventListener("click", (event) => {
    state.selectedFileId = file.id;
    renderFiles();
    if (event.detail === 2) {
      void attempt(() => saveFile(file));
    }
  });
  return row;
}

/** Draws the files of the open entry and keeps one of them selected. */
export function renderFiles() {
  if (!state.files.some(({ id }) => id === state.selectedFileId)) {
    state.selectedFileId = state.files[0]?.id ?? null;
  }
  fileList.replaceChildren(...state.files.map(createFileRow));
  fileList
    .querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest" });
  const isEmpty = state.files.length === 0;
  find("files-empty").hidden = !isEmpty;
  fileList.hidden = isEmpty;
  find("attach").hidden = isEmpty;
  find("file-actions").hidden = isEmpty;
  if (state.screen === "files" && document.activeElement === document.body) {
    focusFiles();
  }
}

/** Moves the focus to the files, or to the button that attaches the first one. */
function focusFiles() {
  (state.files.length ? fileList : find("attach-first")).focus();
}

/** Loads the files of the open entry, or returns to the list if the entry is gone. */
export async function loadFiles() {
  const id = state.openEntry?.id;
  if (!id || !state.entries.some((entry) => entry.id === id)) {
    showList();
    return;
  }
  const loaded = await invoke<AttachedFile[]>("get_files", { entryId: id });
  if (state.openEntry?.id === id) {
    state.files = loaded.filter((file) => file.id !== state.deletion?.id);
    renderFiles();
  }
}

/** Opens the screen with the files of an entry. */
export async function showFiles(entry: Entry) {
  state.openEntry = entry;
  state.files = [];
  await loadFiles();
  setStatus("");
  find("files-title").textContent = texts.filesOf(entry.name);
  show("files");
  focusFiles();
}

/** Saves a decrypted file where the user chooses. */
export async function saveFile({ id, name }: AttachedFile) {
  setStatus("");
  if (await invoke<boolean>("save_file", { id })) {
    setStatus(texts.fileSaved(name));
  }
  fileList.focus();
}
