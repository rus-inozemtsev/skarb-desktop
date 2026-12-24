/**
 * @see https://bun.com/docs/test/writing-tests
 */
import { expect, test } from "bun:test";
import { generatePassword, LENGTHS } from "./generator";

/** Number of passwords of each length in the test. */
const COUNT = 50_000;

test.each([...LENGTHS])("generates passwords of %d characters", (length) => {
  const passwords = Array.from({ length: COUNT }, () =>
    generatePassword(length),
  );
  const isSuitable = (text: string) =>
    text.length === length &&
    /^\w+$/.test(text) &&
    /[a-z]/.test(text) &&
    /[A-Z]/.test(text) &&
    /\d/.test(text) &&
    text.includes("_");
  expect(passwords.filter((text) => !isSuitable(text))).toEqual([]);
  expect(new Set(passwords).size).toBe(COUNT);
});

test("spreads characters evenly", () => {
  const length = 16;
  const underscores = new Array<number>(length).fill(0);
  const letters = new Map<string, number>();
  for (let index = 0; index < COUNT; index++) {
    [...generatePassword(length)].forEach((character, position) => {
      if (character === "_") {
        underscores[position]++;
      } else if (/[a-z]/.test(character)) {
        letters.set(character, (letters.get(character) ?? 0) + 1);
      }
    });
  }
  for (const counts of [underscores, [...letters.values()]]) {
    const mean = counts.reduce((sum, count) => sum + count, 0) / counts.length;
    expect(Math.min(...counts)).toBeGreaterThan(mean * 0.9);
    expect(Math.max(...counts)).toBeLessThan(mean * 1.1);
  }
});
