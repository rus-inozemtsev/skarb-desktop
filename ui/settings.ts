import { field, find } from "./dom";
import { show } from "./screens";
import { showAppSettings } from "./shortcut";
import { setStatus } from "./status";
import { showSyncInfo } from "./sync-state";

/** Opens the screen with the account, the app and the vault, and moves the focus to an element. */
export async function showSettings(focused?: HTMLElement) {
  await Promise.all([showSyncInfo(), showAppSettings()]);
  setStatus("");
  const syncButton = find("sync-now");
  show(
    "settings",
    focused ?? (syncButton.hidden ? find("account") : syncButton),
  );
}

/** Opens the form with a new master password. */
export async function changePassword() {
  setStatus("");
  show("change", field("current-password"));
}

/** Opens the list of the keys. */
export async function showKeys() {
  await showAppSettings();
  setStatus("");
  show("keys", find("key-list"));
}
