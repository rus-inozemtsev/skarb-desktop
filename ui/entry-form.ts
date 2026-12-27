/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { field, find } from "./dom";
import { search } from "./elements";
import { showEntries, showList } from "./entry-list";
import {
  generatePassword,
  type Length,
  LENGTHS,
  loadLength,
  saveLength,
} from "./generator";
import { show } from "./screens";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import { texts } from "./texts";
import type { Entry, EntryDetails, Summary } from "./types";

/** Field with the password of the entry. */
export const entryPassword = field("entry-password");

/** Buttons that generate a password of each length. */
export const lengthButtons = LENGTHS.map((length, index) => {
  const button = document.createElement("button");
  button.type = "button";
  button.tabIndex = 0;
  button.className = "ui-button ui-button-quiet";
  button.textContent = String(length);
  button.title = `⌥${index + 1}`;
  button.addEventListener("click", () => generate(length));
  return button;
});

/** Fields of the entry form by the names of the fields of an entry. */
const ENTRY_FIELDS = {
  name: field("entry-name"),
  url: field("entry-url"),
  login: field("entry-login"),
  password: entryPassword,
  notes: field("entry-notes"),
};

/** Shows or hides the password in the form. */
export function setReveal(isVisible: boolean) {
  entryPassword.type = isVisible ? "text" : "password";
  find("reveal").innerHTML =
    `${isVisible ? texts.hide : texts.show} <kbd class="ui-key">⌥V</kbd>`;
}

/** Draws the lengths of a generated password and marks the chosen one. */
export function renderLengths() {
  const chosen = loadLength();
  for (const [index, button] of lengthButtons.entries()) {
    const isChosen = LENGTHS[index] === chosen;
    button.ariaPressed = String(isChosen);
    button.classList.toggle("ui-selected", isChosen);
  }
}

/** Remembers the length and puts a new password of this length into the form. */
export function generate(length: Length = loadLength()) {
  saveLength(length);
  renderLengths();
  entryPassword.value = generatePassword(length);
  setReveal(true);
}

/** Opens the form with a new entry. */
export function addEntry() {
  setStatus("");
  show("editor", ENTRY_FIELDS.name);
  setReveal(false);
  find("editor-title").textContent = texts.newTitle;
}

/** Opens the form with an existing entry. */
export async function editEntry({ id }: Entry) {
  const { entry, version } = await invoke<EntryDetails>("get_entry", { id });
  addEntry();
  find("editor-title").textContent = texts.editTitle;
  for (const [name, input] of Object.entries(ENTRY_FIELDS)) {
    input.value = entry[name as keyof typeof entry];
  }
  state.edited = { id, version };
}

/** Saves the entry from the form. */
export async function saveEntry() {
  const { name, url, login, password, notes } = ENTRY_FIELDS;
  state.selectedId = await invoke<string>("save_entry", {
    edited: state.edited,
    entry: {
      name: name.value.trim(),
      url: url.value.trim(),
      login: login.value.trim(),
      password: password.value,
      notes: notes.value,
    },
  });
  search.value = "";
  showEntries(await invoke<Summary>("get_summary"));
  showList();
  setStatus(texts.saved);
  void sync();
}
