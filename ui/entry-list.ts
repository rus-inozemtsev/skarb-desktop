import { attempt } from "./attempt";
import { copyPassword } from "./copy";
import { createIcon, createRow, field, find } from "./dom";
import { list, search } from "./elements";
import { menu } from "./menu";
import { show } from "./screens";
import { state } from "./state";
import { setStatus } from "./status";
import { texts } from "./texts";
import type { Entry, Summary } from "./types";

/** Opens the list of the entries. */
export function showList() {
  show("open");
  render();
  focusList();
}

/** Moves the focus to the search, or to the button that adds the first entry. */
export function focusList() {
  (state.entries.length ? search : find("add-first")).focus();
}

/** Returns the entries that have every word of the search. */
export function findEntries(): Entry[] {
  const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
  return state.entries.filter(({ name, url, login }) => {
    const text = `${name} ${url} ${login}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** Creates the row of an entry. */
function createEntryRow(entry: Entry): HTMLLIElement {
  const letter = [...entry.name.trim()][0]?.toUpperCase() ?? "";
  const details = entry.login || entry.url.replace(/^https?:\/\//, "");
  const row = createRow(
    letter,
    entry.name,
    details,
    entry.id === state.selectedId,
  );
  if (entry.file_count > 0) {
    const count = document.createElement("span");
    count.className = "count";
    count.ariaLabel = texts.fileCount(entry.file_count);
    count.append(createIcon("clip"), String(entry.file_count));
    row.append(count);
  }
  row.addEventListener("click", (event) => {
    state.selectedId = entry.id;
    render();
    if (event.detail === 2) {
      void attempt(() => copyPassword(entry));
    }
  });
  return row;
}

/**
 * Draws the entries that match the search and keeps one of them selected.
 *
 * - shows the invitation to add an entry if the vault is empty
 * - shows the actions of the selected entry
 */
export function render() {
  const found = findEntries();
  let selected = found.find(({ id }) => id === state.selectedId);
  if (!selected) {
    selected = found[0];
    state.selectedId = selected?.id ?? null;
  }
  list.replaceChildren(...found.map(createEntryRow));
  list
    .querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest" });
  const isEmpty = state.entries.length === 0;
  const isChanged = find("open").classList.contains("empty") !== isEmpty;
  find("open").classList.toggle("empty", isEmpty);
  find("empty").hidden = !isEmpty;
  find("nothing").hidden = isEmpty || found.length > 0;
  list.hidden = !selected;
  find("entry-actions").hidden = !selected;
  field("copy-password").disabled = !selected?.has_password;
  field("copy-login").disabled = !selected?.login;
  if (isChanged && state.screen === "open" && menu.hidden) {
    focusList();
  }
}

/** Clears the search. */
export function clearSearch() {
  search.value = "";
  render();
  search.focus();
}

/** Shows the entries of the open vault. */
export function showEntries(summary: Summary) {
  state.entries = summary.entries.filter(({ id }) => id !== state.deletion?.id);
  if (summary.damaged > 0) {
    setStatus(texts.damaged(summary.damaged), "error");
  }
  render();
}

/** Selects the next or the previous entry. */
export function moveSelection(step: number) {
  const found = findEntries();
  const index = found.findIndex(({ id }) => id === state.selectedId) + step;
  state.selectedId = found[Math.max(0, Math.min(index, found.length - 1))]?.id;
  render();
}
