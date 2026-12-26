/**
 * @see https://v2.tauri.app/reference/javascript/api/namespacewindow/#isfullscreen
 */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { state } from "./state";
import { setStatus } from "./status";

/** Returns true if the app can restart. An open form has to be saved or closed first. */
export async function prepareRestart() {
  if (state.screen !== "editor") {
    return true;
  }
  setStatus("Save or cancel the entry first: the app will restart.", "error");
  return false;
}

/** Moves the name of the app to the edge while the window has no buttons. */
export async function updateFullScreen() {
  const isFullScreen = await getCurrentWindow().isFullscreen();
  document.documentElement.toggleAttribute("data-fullscreen", isFullScreen);
}
/** Marks the page while the window does not have the focus. */
export function updateFocus() {
  if (document.hasFocus()) {
    delete document.documentElement.dataset.window;
  } else {
    document.documentElement.dataset.window = "inactive";
  }
}
