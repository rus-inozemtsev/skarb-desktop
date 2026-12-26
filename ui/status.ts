import { find } from "./dom";

/** Time after which a message about a finished action disappears, in milliseconds. */
const STATUS_DURATION = 5000;
let statusTimer: ReturnType<typeof setTimeout> | undefined;

/**
 * Shows a short text at the bottom of the window.
 *
 * - puts an error of a separate form above the button of the form
 * - keeps an error and the text of a running action until the next text
 * - hides the text of a finished action after a delay
 */
export function setStatus(
  text: string,
  kind: "done" | "error" | "running" = "done",
) {
  const status = find("status");
  const button = document.querySelector(
    'main.screen:not([hidden]) form [type="submit"]',
  );
  if (kind === "error" && button) {
    button.before(status);
  } else if (status.parentElement !== document.body) {
    document.body.append(status);
  }
  status.textContent = text;
  status.className = status.parentElement === document.body ? "ui-notice" : "";
  status.classList.toggle("ui-error", kind === "error");
  if (status.parentElement !== document.body) {
    button?.scrollIntoView({ block: "nearest" });
  }
  clearTimeout(statusTimer);
  if (text && kind === "done") {
    statusTimer = setTimeout(() => setStatus(""), STATUS_DURATION);
  }
}
