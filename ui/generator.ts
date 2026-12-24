/**
 * @see https://developer.mozilla.org/en-US/docs/Web/API/Crypto/getRandomValues
 * @see https://developer.mozilla.org/en-US/docs/Web/API/Window/localStorage
 */

/** Numbers of characters that a generated password can have. */
export const LENGTHS = [8, 12, 16] as const;

/** Number of characters in a generated password. */
export type Length = (typeof LENGTHS)[number];

/** Length of the first generated password. */
const DEFAULT_LENGTH: Length = 16;

/** Key under which the browser keeps the chosen length. */
const STORAGE_KEY = "password-length";

/**
 * Groups of characters. A generated password has characters of every group.
 * A double click selects a word of these characters as a whole.
 */
const GROUPS = [
  "abcdefghijkmnopqrstuvwxyz",
  "ABCDEFGHJKLMNPQRSTUVWXYZ",
  "23456789",
  "_",
];

const ALPHABET = GROUPS.join("");

/** Number of byte values that map to the alphabet uniformly. */
const BYTE_LIMIT = 256 - (256 % ALPHABET.length);

/** Returns random characters of the alphabet with equal probabilities. */
function randomText(length: number): string {
  let text = "";
  while (text.length < length) {
    for (const byte of crypto.getRandomValues(new Uint8Array(length))) {
      if (byte < BYTE_LIMIT && text.length < length) {
        text += ALPHABET[byte % ALPHABET.length];
      }
    }
  }
  return text;
}

/**
 * Generates a random password that has characters of every group.
 *
 * - generates a random text
 * - repeats until the text has characters of every group, so all suitable passwords have equal probabilities
 */
export function generatePassword(length: Length): string {
  for (;;) {
    const text = randomText(length);
    if (GROUPS.every((group) => [...text].some((c) => group.includes(c)))) {
      return text;
    }
  }
}

/** Returns the length that the user chose last. */
export function loadLength(): Length {
  const saved = Number(localStorage.getItem(STORAGE_KEY));
  return LENGTHS.find((length) => length === saved) ?? DEFAULT_LENGTH;
}

/** Remembers the length that the user chose. */
export function saveLength(length: Length) {
  localStorage.setItem(STORAGE_KEY, String(length));
}
