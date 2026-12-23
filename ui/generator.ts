/**
 * @see https://developer.mozilla.org/en-US/docs/Web/API/Crypto/getRandomValues
 */

/** Number of characters in a generated password. */
const LENGTH = 20;

/** Groups of characters. A generated password has characters of every group. */
const GROUPS = [
  "abcdefghijkmnopqrstuvwxyz",
  "ABCDEFGHJKLMNPQRSTUVWXYZ",
  "23456789",
  "!#$%&*+-=?@_",
];

const ALPHABET = GROUPS.join("");

/** Number of byte values that map to the alphabet uniformly. */
const BYTE_LIMIT = 256 - (256 % ALPHABET.length);

/** Returns random characters of the alphabet with equal probabilities. */
function randomText(): string {
  let text = "";
  while (text.length < LENGTH) {
    const [byte] = crypto.getRandomValues(new Uint8Array(1));
    if (byte < BYTE_LIMIT) {
      text += ALPHABET[byte % ALPHABET.length];
    }
  }
  return text;
}

/** Generates a random password that has characters of every group. */
export function generatePassword(): string {
  for (;;) {
    const text = randomText();
    if (GROUPS.every((group) => [...text].some((c) => group.includes(c)))) {
      return text;
    }
  }
}
