/**
 * @see https://v2.tauri.app/develop/calling-rust/
 */
import { invoke } from "@tauri-apps/api/core";
import { setStatus } from "./status";
import { texts } from "./texts";
import type { Entry } from "./types";

/** Copies the password of an entry. */
export async function copyPassword(entry: Entry) {
  if (!entry.has_password) {
    setStatus(texts.noPassword, "error");
    return;
  }
  await invoke("copy_password", { id: entry.id });
  setStatus(texts.passwordCopied);
}

/** Copies the login of an entry. */
export async function copyLogin(entry: Entry) {
  if (!entry.login) {
    setStatus(texts.noLogin, "error");
    return;
  }
  await invoke("copy_login", { id: entry.id });
  setStatus(texts.loginCopied);
}
