/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { field, find } from "./dom";
import { texts } from "./texts";
import type { Settings } from "./types";

/** Button that changes the global shortcut. */
export const shortcutButton = find("shortcut");

/** Switch of the launch at login. */
export const autostart = field("autostart");

/** Shows the global shortcut and the launch at login. */
export async function showAppSettings() {
  const settings = await invoke<Settings>("get_settings");
  shortcutButton.textContent = texts.change;
  find("shortcut-keys").textContent = settings.shortcut;
  find("global-key").textContent = settings.shortcut;
  autostart.checked = settings.is_launched_at_login;
  find("shortcut-error").textContent = settings.has_shortcut
    ? ""
    : (texts.errors.shortcut_taken ?? "");
}

/** Starts waiting for a new global shortcut. */
export function startRecording() {
  shortcutButton.focus();
  shortcutButton.dataset.recording = "";
  shortcutButton.textContent = texts.pressKeys;
  find("shortcut-error").textContent = "";
}

/** Stops waiting for a new global shortcut and shows the current one. */
export async function stopRecording() {
  if ("recording" in shortcutButton.dataset) {
    delete shortcutButton.dataset.recording;
    await showAppSettings();
  }
}

/**
 * Takes the new global shortcut from the pressed keys.
 *
 * - waits until a key that is not a modifier is pressed
 * - leaves the shortcut unchanged if the key is Escape or Tab
 * - replaces the shortcut, or shows why it is not possible
 */
export async function recordShortcut(event: KeyboardEvent) {
  if (!("recording" in shortcutButton.dataset)) {
    return;
  }
  event.stopPropagation();
  if (["Control", "Alt", "Shift", "Meta"].includes(event.key)) {
    return;
  }
  if (event.code === "Tab") {
    await stopRecording();
    return;
  }
  event.preventDefault();
  if (event.repeat) {
    return;
  }
  let code = "";
  if (event.code !== "Escape") {
    const shortcut = [
      event.ctrlKey && "Control",
      event.altKey && "Alt",
      event.shiftKey && "Shift",
      event.metaKey && "Super",
      event.code,
    ]
      .filter(Boolean)
      .join("+");
    await invoke("set_shortcut", { shortcut }).catch((error) => {
      code = String(error);
    });
  }
  await stopRecording();
  if (code) {
    find("shortcut-error").textContent = texts.errors[code] ?? texts.failed;
  }
}

/** Turns the launch at login on or off and shows the result. */
export async function changeAutostart() {
  try {
    await invoke("set_launch_at_login", { isEnabled: autostart.checked });
  } finally {
    await showAppSettings();
  }
}
