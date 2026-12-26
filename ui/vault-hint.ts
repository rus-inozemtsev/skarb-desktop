/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { find } from "./dom";
import { state } from "./state";

/** Shows the button that reveals a hint, or hides it if there is no hint. */
export function setHint(id: string, hint: string | null) {
  find(`${id}-show`).hidden = !hint;
  find(id).hidden = true;
  find(id).textContent = hint;
}

/**
 * Loads the hint of a master password for the current screen.
 *
 * - asks the given vault for its hint
 * - keeps the known hint if the vault is not available or has none
 */
export async function loadHint(
  id: string,
  source: "computer" | "linked" | "account",
) {
  const current = state.screen;
  const hint = await invoke<string | null>("get_hint", { source }).catch(
    () => null,
  );
  if (hint && state.screen === current && find(id).textContent !== hint) {
    setHint(id, hint);
  }
}

/** Shows a hint instead of its button. */
export function revealHint(id: string, input: HTMLInputElement) {
  find(`${id}-show`).hidden = true;
  find(id).hidden = false;
  input.focus();
}
