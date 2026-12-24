/**
 * @see https://bun.com/docs/test/writing-tests
 */
import { expect, test } from "bun:test";
import { revealsPassword } from "./hint";

const PASSWORD = "Correct-Horse 42 battery";

test.each([
  PASSWORD,
  "it is correct-horse 42 BATTERY",
  "starts with corre",
  "c o r r e c t",
  "ends with 42battery",
])("rejects the hint %p", (hint) => {
  expect(revealsPassword(hint, PASSWORD)).toBe(true);
});

test.each(["", "that comic about four words", "42", "Першы кот"])(
  "accepts the hint %p",
  (hint) => {
    expect(revealsPassword(hint, PASSWORD)).toBe(false);
  },
);

test("rejects a hint with a password of symbols", () => {
  expect(revealsPassword("!!??!!??!!??", "!!??!!??!!??")).toBe(true);
});
