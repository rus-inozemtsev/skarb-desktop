import { find } from "./dom";
import { fileList, list, password, search } from "./elements";
import { show } from "./screens";
import { state } from "./state";
import { loadHint, setHint } from "./vault-hint";

/** Opens the screen with the master password and forgets the entries. */
export function showLocked() {
  state.isOpen = false;
  state.entries = [];
  state.files = [];
  state.openEntry = null;
  list.replaceChildren();
  fileList.replaceChildren();
  find("files-title").textContent = "";
  search.value = "";
  show("locked", password);
  setHint("hint", null);
  void loadHint("hint", "computer").then(() => loadHint("hint", "linked"));
}
