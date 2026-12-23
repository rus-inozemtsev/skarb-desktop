/**
 * @see https://v2.tauri.app/develop/calling-rust/
 * @see https://v2.tauri.app/develop/calling-frontend/
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Entry of the vault without its password. */
interface Entry {
  id: string;
  name: string;
  url: string;
  login: string;
  has_password: boolean;
}

/** Answer of the commands that load the entries. */
interface Summary {
  entries: Entry[];
  damaged: number;
}

/** Full-window message with an action. */
interface Message {
  title: string;
  text: string;
  action: string;
  run: () => Promise<void>;
}

type Screen = "loading" | "message" | "locked" | "open";

/** Texts of the errors by their codes. */
const ERRORS: Record<string, string> = {
  sign_in_cancelled: "Not signed in",
  wrong_password: "Wrong master password",
  unknown_scheme: "Update the app to open this vault",
  offline: "No connection",
};

let entries: Entry[] = [];
let selectedId: string | null = null;
let screen: Screen = "loading";
let runMessageAction = async () => {};

/** Finds an element of the page by its identifier. */
function find<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

const password = find<HTMLInputElement>("password");
const search = find<HTMLInputElement>("search");
const unlockButton = find<HTMLButtonElement>("unlock");
const list = find("entries");

/** Shows a short text at the bottom of the window. */
function setStatus(text: string, isError = false) {
  const status = find("status");
  status.textContent = text;
  status.classList.toggle("error", isError);
}

/** Opens one of the screens. */
function show(next: Screen) {
  screen = next;
  for (const id of ["loading", "message", "locked", "open"]) {
    find(id).hidden = id !== next;
  }
}

/** Opens the screen with a message. */
function showMessage({ title, text, action, run }: Message) {
  find("message-title").textContent = title;
  find("message-text").textContent = text;
  find("message-action").textContent = action;
  runMessageAction = run;
  show("message");
  find("message-action").focus();
}

/** Opens the screen with the master password and forgets the entries. */
function showLocked() {
  entries = [];
  list.replaceChildren();
  search.value = "";
  password.value = "";
  show("locked");
  password.focus();
}

/** Signs in through the browser and checks the vault. */
async function signIn() {
  setStatus("Finish signing in in the browser");
  await invoke("sign_in");
  setStatus("");
  await checkVault();
}

/**
 * Shows an error.
 *
 * - opens the screen that lets the user fix a missing sign-in, vault or key
 * - otherwise shows the text of the error
 */
function showError(error: unknown) {
  const code = String(error);
  if (code === "signed_out") {
    setStatus("");
    showMessage({
      title: "Sign in to Skarb",
      text: "The sign-in page opens in the browser.",
      action: "Sign in",
      run: signIn,
    });
  } else if (code === "no_vault") {
    setStatus("");
    showMessage({
      title: "Create a vault first",
      text: "Choose a master password on the website, then return here.",
      action: "Open website",
      run: () => invoke("open_website"),
    });
  } else if (code === "locked") {
    showLocked();
  } else {
    setStatus(ERRORS[code] ?? "Something went wrong", true);
  }
}

/** Runs an action and shows its error. */
async function attempt(action: () => Promise<void>) {
  try {
    await action();
  } catch (error) {
    showError(error);
  }
}

/** Checks the sign-in and the vault, and opens the screen with the master password. */
async function checkVault() {
  try {
    await invoke("check");
    setStatus("");
    showLocked();
  } catch (error) {
    if (screen === "loading") {
      showLocked();
    }
    throw error;
  }
}

/** Returns the entries that have every word of the search. */
function findEntries(): Entry[] {
  const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
  return entries.filter(({ name, url, login }) => {
    const text = `${name} ${url} ${login}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** Copies the password of an entry. */
async function copyPassword(entry: Entry) {
  if (!entry.has_password) {
    setStatus("This entry has no password", true);
    return;
  }
  await invoke("copy_password", { id: entry.id });
  setStatus(
    `Password of ${entry.name} copied. It leaves the clipboard in 30 seconds.`,
  );
}

/** Copies the login of an entry. */
async function copyLogin(entry: Entry) {
  if (!entry.login) {
    setStatus("This entry has no login", true);
    return;
  }
  await invoke("copy_login", { id: entry.id });
  setStatus(`Login of ${entry.name} copied`);
}

/** Creates the row of an entry. */
function createRow(entry: Entry): HTMLLIElement {
  const row = document.createElement("li");
  row.role = "option";
  row.ariaSelected = String(entry.id === selectedId);
  const text = document.createElement("div");
  const name = document.createElement("p");
  name.textContent = entry.name;
  const login = document.createElement("p");
  login.className = "muted";
  login.textContent = entry.login;
  text.append(name, login);
  row.append(text);
  if (entry.login) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "link";
    button.textContent = "Copy login";
    button.title = "⇧↩";
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      void attempt(() => copyLogin(entry));
    });
    row.append(button);
  }
  row.addEventListener("click", () => {
    selectedId = entry.id;
    render();
    void attempt(() => copyPassword(entry));
  });
  return row;
}

/** Draws the entries that match the search and keeps one of them selected. */
function render() {
  const found = findEntries();
  if (!found.some(({ id }) => id === selectedId)) {
    selectedId = found[0]?.id ?? null;
  }
  list.replaceChildren(...found.map(createRow));
  list
    .querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest" });
  const empty = find("empty");
  empty.hidden = found.length > 0;
  empty.textContent = entries.length
    ? "Nothing found"
    : "No entries yet. Add them on the website.";
}

/** Shows loaded entries. */
function showEntries(summary: Summary) {
  entries = summary.entries;
  if (summary.damaged > 0) {
    setStatus(`Damaged entries: ${summary.damaged}`, true);
  }
  render();
}

/** Selects the next or the previous entry. */
function moveSelection(step: number) {
  const found = findEntries();
  const index = found.findIndex(({ id }) => id === selectedId) + step;
  selectedId = found[Math.max(0, Math.min(index, found.length - 1))]?.id;
  render();
}

find("unlock-form").addEventListener("submit", (event) => {
  event.preventDefault();
  unlockButton.disabled = true;
  setStatus("Please wait…");
  void attempt(async () => {
    const summary = await invoke<Summary>("unlock", {
      password: password.value,
    });
    password.value = "";
    setStatus("");
    show("open");
    showEntries(summary);
    search.focus();
  }).finally(() => {
    unlockButton.disabled = false;
    if (screen === "locked") {
      password.select();
    }
  });
});

search.addEventListener("input", render);
search.addEventListener("keydown", (event) => {
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    moveSelection(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Enter" && !event.isComposing) {
    const entry = entries.find(({ id }) => id === selectedId);
    if (entry) {
      void attempt(() =>
        event.shiftKey ? copyLogin(entry) : copyPassword(entry),
      );
    }
  }
});

find("message-action").addEventListener("click", () => {
  void attempt(() => runMessageAction());
});
find("message-retry").addEventListener("click", () => {
  void attempt(checkVault);
});
find("website").addEventListener("click", () => {
  void attempt(() => invoke("open_website"));
});

/** Signs the user out and opens the screen with the sign-in. */
async function signOut() {
  await invoke("sign_out");
  showError("signed_out");
}

/** Locks the vault. */
async function lock() {
  await invoke("lock");
  setStatus("");
  showLocked();
}

/**
 * Handles the keys that work on every screen.
 *
 * - Command and N opens the website, where entries are added
 * - Command and L locks the vault
 * - Shift, Command and L signs the user out
 * - Escape clears the search, or hides the window if there is nothing to clear
 */
function handleKey(event: KeyboardEvent) {
  const isCommand = event.metaKey && !event.ctrlKey && !event.altKey;
  if (isCommand && !event.shiftKey && event.code === "KeyN") {
    event.preventDefault();
    void attempt(() => invoke("open_website"));
  } else if (isCommand && event.code === "KeyL") {
    event.preventDefault();
    if (event.shiftKey && (screen === "open" || screen === "locked")) {
      void attempt(signOut);
    } else if (!event.shiftKey && screen === "open") {
      void attempt(lock);
    }
  } else if (event.key === "Escape" && !event.isComposing) {
    event.preventDefault();
    if (screen === "open" && search.value) {
      search.value = "";
      render();
    } else {
      void invoke("hide");
    }
  }
}

document.addEventListener("keydown", handleKey);
find("lock").addEventListener("click", () => {
  void attempt(lock);
});
for (const button of document.querySelectorAll(".sign-out")) {
  button.addEventListener("click", () => {
    void attempt(signOut);
  });
}

for (const type of ["keydown", "pointerdown"]) {
  document.addEventListener(type, () => {
    if (screen === "open") {
      void invoke("touch");
    }
  });
}

window.addEventListener("focus", () => {
  if (screen === "open") {
    search.select();
    void attempt(async () => showEntries(await invoke<Summary>("refresh")));
  } else if (screen === "locked") {
    password.focus();
  }
});

void listen("locked", () => {
  setStatus("");
  showLocked();
});
void attempt(checkVault);
