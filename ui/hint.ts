/** Largest number of characters in a hint of the master password. */
export const MAX_HINT_LENGTH = 200;

/** Number of adjacent characters of a password that a hint must not contain. */
const FRAGMENT_LENGTH = 5;

/** Leaves only letters and digits in lowercase. */
function simplify(text: string): string {
  return text
    .normalize("NFKC")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, "");
}

/** Checks that a text contains adjacent characters of a password. */
function hasFragment(text: string, password: string): boolean {
  for (let start = 0; start + FRAGMENT_LENGTH <= password.length; start++) {
    if (text.includes(password.slice(start, start + FRAGMENT_LENGTH))) {
      return true;
    }
  }
  return false;
}

/**
 * Checks that a hint reveals the password or a part of it.
 *
 * - compares the texts as they are
 * - compares only their letters and digits, without regard to case
 */
export function revealsPassword(hint: string, password: string): boolean {
  return (
    hasFragment(hint, password) ||
    hasFragment(simplify(hint), simplify(password))
  );
}
