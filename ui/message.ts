import { find } from "./dom";
import { show } from "./screens";
import { state } from "./state";
import { setStatus } from "./status";
import { NO_CONNECTION } from "./texts";

/** Full-window message with an action and a way out. */
interface Message {
  title: string;
  text: string;
  action: string;
  run: () => Promise<void>;
  other: string;
  runOther: () => void;
  isDangerous?: boolean;
}

/** Runs the action of the open message. */
export let runMessageAction = async () => {};

/** Leaves the open message. */
export let runMessageOther = () => {};

/** Opens the screen with a message. */
export function showMessage(message: Message) {
  setStatus("");
  find("message-brand").hidden = state.isOpen;
  find("message-title").textContent = message.title;
  find("message-text").textContent = message.text;
  const action = find("message-action");
  find("message-label").textContent = message.action;
  action.className = `ui-button ${message.isDangerous ? "ui-button-danger" : "ui-button-primary"}`;
  find("message-other").textContent = message.other;
  runMessageAction = message.isDangerous
    ? () => runDeletion(message.run)
    : message.run;
  runMessageOther = message.runOther;
  show("message", action);
}

/** Blocks the buttons of the message, or returns them to work. */
function setDeleting(isRunning: boolean) {
  state.isDeleting = isRunning;
  const action = find("message-action");
  action.ariaBusy = String(isRunning);
  action.ariaDisabled = String(isRunning);
  find("message-other").ariaDisabled = String(isRunning);
  find("message-progress").textContent = isRunning ? "Deleting…" : "";
}

/**
 * Runs the deletion that the message asks about.
 *
 * - ignores a repeated start
 * - blocks the buttons and the keys until the end
 * - asks to try again if there is no connection
 */
async function runDeletion(run: () => Promise<void>) {
  if (state.isDeleting) {
    return;
  }
  setStatus("");
  setDeleting(true);
  try {
    await run();
  } catch (error) {
    if (error !== "offline") {
      throw error;
    }
    setStatus(NO_CONNECTION, "error");
  } finally {
    setDeleting(false);
  }
}
