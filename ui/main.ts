/**
 * @see https://v2.tauri.app/develop/calling-rust/
 * @see https://v2.tauri.app/develop/calling-frontend/
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { version } from "../package.json";
import { resolveSync, toggleAccount } from "./account";
import { attachFiles, dropFiles, markTarget, type Position } from "./attach";
import { attempt } from "./attempt";
import { copyLogin, copyPassword } from "./copy";
import { deleteEntry, deleteFile } from "./deletion";
import { field, find } from "./dom";
import { fileList, password, search } from "./elements";
import {
  addEntry,
  editEntry,
  generate,
  lengthButtons,
  renderLengths,
  saveEntry,
} from "./entry-form";
import {
  clearSearch,
  focusList,
  render,
  showEntries,
  showList,
} from "./entry-list";
import { saveFile } from "./file-list";
import { onSubmit } from "./form-submit";
import { FORM_KEYS, handleKey } from "./keyboard";
import { showLocked } from "./locked";
import { handleMenuKey, menu, setMenu } from "./menu";
import { runMessageAction, runMessageOther } from "./message";
import { leave, openFiles } from "./navigation";
import {
  handleFileKey,
  handleListKey,
  withFile,
  withSelected,
} from "./selection";
import { lock, openVault, start } from "./session";
import { changePassword, showKeys, showSettings } from "./settings";
import {
  autostart,
  changeAutostart,
  recordShortcut,
  shortcutButton,
  startRecording,
  stopRecording,
} from "./shortcut";
import { state } from "./state";
import { setStatus } from "./status";
import { sync } from "./sync";
import { fillPage, texts } from "./texts";
import type { Summary } from "./types";
import {
  deleteAccountVault,
  forgetPassword,
  forgetVault,
} from "./vault-deletion";
import { revealHint } from "./vault-hint";
import { prepareRestart, updateFocus, updateFullScreen } from "./window";

fillPage();
onSubmit("unlock-form", async () => {
  openVault(await invoke("unlock", { password: password.value }));
});
onSubmit(
  "create-form",
  async () => {
    openVault(
      await invoke("create", {
        password: field("new-password").value,
        hint: field("new-hint").value,
      }),
    );
  },
  [field("new-password"), field("new-password-again"), field("new-hint")],
);
onSubmit("join-form", async () => {
  const input = field("account-password");
  openVault(await invoke("join", { password: input.value }));
});
onSubmit(
  "change-form",
  async () => {
    await invoke("change_password", {
      current: field("current-password").value,
      next: field("next-password").value,
      hint: field("next-hint").value,
    });
    if (state.isOpen) {
      showList();
    }
    setStatus(texts.passwordChanged);
  },
  [field("next-password"), field("next-password-again"), field("next-hint")],
);
onSubmit("editor-form", saveEntry);

/** Connects a button to an action. */
function onClick(id: string, run: () => Promise<void> | void) {
  find(id).addEventListener("click", () => {
    void attempt(async () => run());
  });
}

search.addEventListener("input", render);
search.addEventListener("keydown", handleListKey);
fileList.addEventListener("keydown", handleFileKey);
document.addEventListener("keydown", handleKey);
menu.addEventListener("keydown", handleMenuKey);
document.addEventListener("pointerdown", ({ target }) => {
  if (target instanceof Node && !menu.parentElement?.contains(target)) {
    setMenu(false);
  }
});
window.addEventListener("online", () => {
  if (find("status").textContent === texts.noConnection) {
    setStatus("");
  }
});
find("version").textContent = version;
onClick("message-action", () => runMessageAction());
onClick("message-other", () => {
  if (!state.isDeleting) {
    runMessageOther();
  }
});
onClick("hint-show", () => revealHint("hint", password));
onClick("account-hint-show", () =>
  revealHint("account-hint", field("account-password")),
);
onClick("forget", forgetPassword);
onClick("delete-vault", () =>
  forgetVault(() => {
    void attempt(() => showSettings(find("delete-vault")));
  }),
);
onClick("delete-account-vault", deleteAccountVault);
onClick("add", addEntry);
onClick("attach", attachFiles);
onClick("sync", () => {
  setMenu(false);
  focusList();
  return resolveSync();
});
onClick("lock", lock);
onClick("settings-open", showSettings);
onClick("keys-open", showKeys);
onClick("settings-keys", showKeys);
onClick("menu-button", () => setMenu(menu.hidden === true));
onClick("add-first", addEntry);
onClick("attach-first", attachFiles);
onClick("clear", clearSearch);
onClick("copy-password", () => withSelected(copyPassword));
onClick("copy-login", () => withSelected(copyLogin));
onClick("edit", () => withSelected(editEntry));
onClick("files-open", openFiles);
onClick("delete", () => withSelected(deleteEntry));
onClick("file-save", () => withFile(saveFile));
onClick("file-delete", () => withFile(deleteFile));
onClick("account", toggleAccount);
onClick("sync-now", () => resolveSync());
onClick("change-password", changePassword);
onClick("website", () => invoke("open_website"));
onClick("docs", () => invoke("open_docs"));
onClick("reveal", FORM_KEYS.KeyV);
onClick("generate", () => generate());
find("lengths").append(...lengthButtons);
renderLengths();
onClick("shortcut", startRecording);
shortcutButton.addEventListener("keydown", (event) => {
  void attempt(() => recordShortcut(event));
});
shortcutButton.addEventListener("blur", () => void attempt(stopRecording));
autostart.addEventListener("change", () => void attempt(changeAutostart));
onClick("check-updates", () => invoke("plugin:plotno-updater|check"));
for (const id of [
  "create-cancel",
  "join-cancel",
  "change-cancel",
  "editor-cancel",
  "editor-back",
  "files-close",
  "settings-close",
  "keys-close",
]) {
  onClick(id, leave);
}

for (const type of ["keydown", "pointerdown"]) {
  document.addEventListener(type, () => {
    if (state.isOpen) {
      void invoke("touch");
    }
  });
}

window.addEventListener("resize", () => {
  render();
  void attempt(updateFullScreen);
});

window.addEventListener("blur", updateFocus);
window.addEventListener("focus", updateFocus);
updateFocus();
window.addEventListener("focus", () => {
  if (state.screen === "open" && menu.hidden) {
    focusList();
    search.select();
  } else if (state.screen === "locked") {
    password.focus();
  }
  if (state.isOpen) {
    void sync();
  }
});

void listen("locked", () => {
  setStatus("");
  showLocked();
});
void listen<Position>("files-dropped", ({ payload }) =>
  attempt(() => dropFiles(payload)),
);
void listen<{ position: Position }>("tauri://drag-over", ({ payload }) =>
  markTarget(payload.position),
);
void listen("tauri://drag-leave", () => markTarget(null));
void listen("vault-changed", () =>
  attempt(async () => {
    showEntries(await invoke<Summary>("get_summary"));
    void sync();
  }),
);
window.addEventListener("plotno-updater:before-restart", (event) => {
  const { detail } = event as CustomEvent<{
    waitUntil: (task: Promise<boolean>) => void;
  }>;
  detail.waitUntil(prepareRestart());
});
void attempt(start);
