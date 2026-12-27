/**
 * @see https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html#method.initialization_script
 */
import { type Language, MESSAGES, type StaticText } from "./messages";

declare global {
  interface Window {
    /** Language that the app sets before the page loads. */
    SKARB_LANGUAGE?: Language;
  }
}

/** Language of the window. */
const LANGUAGE = window.SKARB_LANGUAGE ?? "en";

/** Texts in the language of the window. */
export const texts = MESSAGES[LANGUAGE];

/** Errors of the synchronization that mean that the account has no space. */
export const FULL_ACCOUNT = ["too_many_items", "storage_full"];

/** Errors of the synchronization that mean that the account has another vault. */
export const OTHER_VAULT = ["join_needed", "other_account"];

/** Runs an action for each element with an attribute and passes the text that the attribute names. */
function forEachText(
  attribute: string,
  run: (element: HTMLElement, text: string) => void,
) {
  for (const element of document.querySelectorAll<HTMLElement>(
    `[${attribute}]`,
  )) {
    run(element, texts[element.getAttribute(attribute) as StaticText]);
  }
}

/**
 * Fills the markup of the page with the texts.
 *
 * - sets the language of the page
 * - sets the contents, the names for screen readers and the placeholders
 * - sets the tooltips and adds the keys to them
 */
export function fillPage() {
  document.documentElement.lang = LANGUAGE;
  forEachText("data-text", (element, text) => {
    element.textContent = text;
  });
  forEachText("data-label", (element, text) => {
    element.ariaLabel = text;
  });
  forEachText("data-placeholder", (element, text) => {
    (element as HTMLInputElement).placeholder = text;
    element.ariaLabel = text;
  });
  forEachText("data-title", (element, text) => {
    const { keys } = element.dataset;
    element.ariaLabel = text;
    element.title = keys ? `${text} ${keys}` : text;
  });
}
