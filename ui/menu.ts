import { find } from "./dom";

/** Menu of the list. */
export const menu = find("menu");

/** Button that opens the menu. */
export const menuButton = find("menu-button");

/** Opens or closes the menu. */
export function setMenu(isVisible: boolean) {
  menu.hidden = !isVisible;
  menuButton.ariaExpanded = String(isVisible);
  if (isVisible) {
    find("sync").focus();
  }
}

/** Moves the focus between the items of the menu with the arrows. */
export function handleMenuKey(event: KeyboardEvent) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") {
    return;
  }
  event.preventDefault();
  const items = [...menu.querySelectorAll("button")];
  const index = items.findIndex((item) => item === document.activeElement);
  const step = event.key === "ArrowDown" ? 1 : items.length - 1;
  items[(index + step) % items.length]?.focus();
}
