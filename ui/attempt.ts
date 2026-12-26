import { showLocked } from "./locked";
import { setStatus } from "./status";
import { ERRORS } from "./texts";

/** Shows an error, or opens the locked vault if the key is gone. */
export function showError(error: unknown) {
  const code = String(error);
  if (code === "locked") {
    setStatus("");
    showLocked();
  } else {
    setStatus(ERRORS[code] ?? "Something went wrong", "error");
  }
}

/** Runs an action and shows its error. */
export async function attempt(action: () => Promise<void>) {
  try {
    await action();
  } catch (error) {
    showError(error);
  }
}
