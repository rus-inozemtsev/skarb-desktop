import { attempt } from "./attempt";
import { find } from "./dom";
import { revealsPassword } from "./hint";
import { state } from "./state";
import { setStatus } from "./status";

/**
 * Connects a form to an action.
 *
 * - checks that the repeated password is the same and that the hint does not reveal it
 * - blocks the button during the action
 * - selects the first field after an error
 */
export function onSubmit(
  id: string,
  run: () => Promise<void>,
  chosen?: [
    next: HTMLInputElement,
    repeated: HTMLInputElement,
    hint: HTMLInputElement,
  ],
) {
  const form = find<HTMLFormElement>(id);
  const button = form.querySelector<HTMLButtonElement>('[type="submit"]')!;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (button.disabled) {
      return;
    }
    if (chosen) {
      const [next, repeated, hint] = chosen;
      if (next.value !== repeated.value) {
        setStatus("The passwords do not match", "error");
        repeated.select();
        return;
      }
      if (revealsPassword(hint.value, next.value)) {
        setStatus("The hint contains a part of the password", "error");
        hint.select();
        return;
      }
    }
    button.disabled = true;
    setStatus("Please wait…", "running");
    const previous = state.screen;
    void attempt(run).finally(() => {
      button.disabled = false;
      if (state.screen === previous && previous !== "editor") {
        form.querySelector("input")?.select();
      }
    });
  });
}
