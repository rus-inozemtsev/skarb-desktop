/**
 * @see https://bun.com/docs/runtime/file-io
 * @see https://bun.com/docs/test/writing-tests
 */
import { expect, test } from "bun:test";
import { MESSAGES } from "./messages";

const page = await Bun.file(new URL("index.html", import.meta.url)).text();

test("the page uses only the texts that every language has", () => {
  const names = [
    ...page.matchAll(/data-(?:text|label|title|placeholder)="([^"]+)"/g),
  ].map(([, name]) => name);
  expect(names).not.toBeEmpty();
  for (const texts of Object.values(MESSAGES)) {
    const missing = names.filter(
      (name) => typeof texts[name as keyof typeof texts] !== "string",
    );
    expect(missing).toEqual([]);
  }
});

test("every language explains the same errors", () => {
  const { be, en, ru } = MESSAGES;
  for (const group of ["errors", "syncLabels", "syncErrors"] as const) {
    const codes = Object.keys(en[group]).sort();
    expect(Object.keys(be[group]).sort()).toEqual(codes);
    expect(Object.keys(ru[group]).sort()).toEqual(codes);
  }
});
