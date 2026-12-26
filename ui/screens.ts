import { find } from "./dom";
import { setMenu } from "./menu";
import { state } from "./state";

/** Identifiers of the screens on the page. */
const SCREENS = [
  "loading",
  "message",
  "locked",
  "create",
  "join",
  "change",
  "open",
  "editor",
  "files",
  "settings",
  "keys",
] as const;

/** Identifier of a screen. */
export type Screen = (typeof SCREENS)[number];

/** Erases the forms with secrets. */
function clearForms() {
  for (const form of document.querySelectorAll("form")) {
    form.reset();
  }
  state.edited = null;
}

/** Opens one of the screens and erases the forms of the others. */
export function show(next: Screen, focused?: HTMLElement) {
  state.screen = next;
  setMenu(false);
  clearForms();
  for (const id of SCREENS) {
    find(id).hidden = id !== next;
  }
  find("menu-box").hidden = next !== "open";
  focused?.focus();
}
