/** Finds an element of the page by its identifier. */
export function find<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

/** Finds an input field by its identifier. */
export const field = (id: string) => find<HTMLInputElement>(id);

/** Creates an icon of the sprite. */
export function createIcon(name: string): SVGSVGElement {
  const namespace = "http://www.w3.org/2000/svg";
  const icon = document.createElementNS(namespace, "svg");
  icon.classList.add("icon");
  icon.ariaHidden = "true";
  const use = document.createElementNS(namespace, "use");
  use.setAttribute("href", `#icon-${name}`);
  icon.append(use);
  return icon;
}

/** Creates a row with a tile, a name and a line of details. */
export function createRow(
  tile: string | SVGSVGElement,
  name: string,
  details: string,
  isSelected: boolean,
): HTMLLIElement {
  const row = document.createElement("li");
  row.role = "option";
  row.ariaSelected = String(isSelected);
  const square = document.createElement("span");
  square.className = "tile";
  square.ariaHidden = "true";
  square.append(tile);
  const text = document.createElement("div");
  const title = document.createElement("p");
  title.textContent = name;
  text.append(title);
  if (details) {
    const line = document.createElement("p");
    line.className = "muted";
    line.textContent = details;
    text.append(line);
  }
  row.append(square, text);
  return row;
}
