/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { toggleAccount } from "./account";
import { attempt } from "./attempt";
import { undoDeletion } from "./deletion";
import { find } from "./dom";
import { search } from "./elements";
import { entryPassword, generate, setReveal } from "./entry-form";
import { LENGTHS } from "./generator";
import { add, edit, goBack, openFiles, openSearch, remove } from "./navigation";
import { lock } from "./session";
import { showKeys, showSettings } from "./settings";
import { state } from "./state";

/** Checks that a key types a character into a field that is not the empty search. */
function isTyping({ target }: KeyboardEvent): boolean {
  return target === search
    ? search.value !== ""
    : target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement;
}

/** Actions of the keys with Command. */
const COMMANDS: Record<string, () => Promise<void> | void> = {
  KeyN: add,
  KeyO: openFiles,
  KeyE: edit,
  KeyK: openSearch,
  KeyL: lock,
  Comma: showSettings,
  Slash: showKeys,
};

/** Actions of the keys with Shift and Command. */
const SHIFT_COMMANDS: Record<string, () => Promise<void> | void> = {
  KeyL: toggleAccount,
  KeyO: () => invoke("open_website"),
};

/** Actions of the keys without modifiers outside the fields. */
const PLAIN_KEYS: Record<string, () => Promise<void> | void> = {
  KeyN: add,
  KeyE: edit,
  Slash: openSearch,
  Backspace: remove,
};

/** Actions of the keys with Option in the form of an entry. */
export const FORM_KEYS: Record<string, () => void> = {
  KeyG: () => generate(),
  Digit1: () => generate(LENGTHS[0]),
  Digit2: () => generate(LENGTHS[1]),
  Digit3: () => generate(LENGTHS[2]),
  KeyV: () => setReveal(entryPassword.type === "password"),
};

/**
 * Handles the keys that work on every screen.
 *
 * - skips keys that the list has handled and all keys during a deletion
 * - runs the action of a key with Command, or with Shift and Command, if the vault is open
 * - undoes a deletion with Command and Z outside a filled field
 * - runs the action of a key with Option in the form
 * - submits the form with Command and Enter
 * - opens the list of the keys with the question mark outside a filled field
 * - runs the action of a key without modifiers outside the fields of the lists
 * - goes back with Escape
 */
export function handleKey(event: KeyboardEvent) {
  if (event.defaultPrevented) {
    return;
  }
  if (state.isDeleting) {
    if (event.key === "Escape") {
      event.preventDefault();
    }
    return;
  }
  const isCommand = event.metaKey && !event.ctrlKey && !event.altKey;
  const isOption = event.altKey && !event.metaKey && !event.ctrlKey;
  const isPlain =
    !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
  const isOnList = state.screen === "open" || state.screen === "files";
  const command = (event.shiftKey ? SHIFT_COMMANDS : COMMANDS)[event.code];
  const formKey = FORM_KEYS[event.code];
  const plainKey = PLAIN_KEYS[event.code];
  if (isCommand && event.code === "KeyZ" && state.deletion) {
    if (!event.shiftKey && !isTyping(event)) {
      event.preventDefault();
      void attempt(undoDeletion);
    }
  } else if (isCommand && command) {
    event.preventDefault();
    if (state.isOpen && !(event.code === "KeyN" && state.screen === "editor")) {
      void attempt(async () => command());
    }
  } else if (state.screen === "editor" && isOption && formKey) {
    event.preventDefault();
    formKey();
  } else if (state.screen === "editor" && isCommand && event.key === "Enter") {
    event.preventDefault();
    find<HTMLFormElement>("editor-form").requestSubmit();
  } else if (event.key === "?" && state.isOpen && !isTyping(event)) {
    event.preventDefault();
    void attempt(showKeys);
  } else if (
    isPlain &&
    isOnList &&
    plainKey &&
    !(event.target instanceof HTMLInputElement)
  ) {
    event.preventDefault();
    void attempt(async () => plainKey());
  } else if (event.key === "Escape" && !event.isComposing) {
    event.preventDefault();
    goBack();
  }
}
