/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { setStatus } from "./status";
import type { Entry } from "./types";

/** Copies the password of an entry. */
export async function copyPassword(entry: Entry) {
  if (!entry.has_password) {
    setStatus("This entry has no password", "error");
    return;
  }
  await invoke("copy_password", { id: entry.id });
  setStatus("Password copied. It leaves the clipboard in 30 seconds.");
}

/** Copies the login of an entry. */
export async function copyLogin(entry: Entry) {
  if (!entry.login) {
    setStatus("This entry has no login", "error");
    return;
  }
  await invoke("copy_login", { id: entry.id });
  setStatus("Login copied");
}
