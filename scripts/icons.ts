/**
 * Generates the icons of the app from the "Skarb" ornament.
 *
 * - draws the app icon and the mark of the window
 * - converts the app icon to the formats that Tauri needs
 *
 * @see https://v2.tauri.app/develop/icons/
 * @see https://bun.sh/docs/runtime/shell
 * @see https://bun.sh/docs/runtime/file-io
 */
import { $ } from "bun";

const ICONS_DIR = "src-tauri/icons";

/** Rows of the ornament. The letter X marks a cross. */
const ROWS = [
  "..XXXXX..",
  "...XXX...",
  ".XXXXXXX.",
  "XXXX.XXXX",
  "XXX...XXX",
  "XXXX.XXXX",
  ".XXXXXXX.",
  "..XXXXX..",
];

/** Distance between the crosses. */
const STEP = 75;

/** Size of a cross. */
const SIZE = 48;

/** Builds the path of the ornament from its top left corner. */
function drawOrnament(left: number, top: number): string {
  return ROWS.flatMap((row, y) =>
    [...row].map((cell, x) =>
      cell === "X"
        ? `M${left + x * STEP} ${top + y * STEP}l${SIZE} ${SIZE}m0 ${-SIZE}l${-SIZE} ${SIZE}`
        : "",
    ),
  ).join("");
}

const STROKE =
  'stroke="#fb2c36" stroke-width="22" stroke-linecap="round" fill="none"';

const appIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><rect x="100" y="100" width="824" height="824" rx="185" fill="#0c0a09"/><rect x="106" y="106" width="812" height="812" rx="179" fill="none" stroke="#44403b" stroke-width="12"/><path d="${drawOrnament(188, 226)}" ${STROKE}/></svg>`;
const mark = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 676 601"><path d="${drawOrnament(14, 14)}" ${STROKE}/></svg>`;

await Bun.write(`${ICONS_DIR}/icon.svg`, appIcon);
await Bun.write(`${ICONS_DIR}/mark.svg`, mark);
await $`bun tauri icon ${ICONS_DIR}/icon.svg --output ${ICONS_DIR}`;
await $`rm -rf ${ICONS_DIR}/android ${ICONS_DIR}/ios`;
