/**
 * @see https://v2.tauri.app/develop/calling-rust/
 * @see https://v2.tauri.app/develop/calling-frontend/
 * @see https://v2.tauri.app/reference/javascript/api/namespacewindow/#isfullscreen
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { version } from "../package.json";
import {
  generatePassword,
  type Length,
  LENGTHS,
  loadLength,
  saveLength,
} from "./generator";
import { revealsPassword } from "./hint";

/** Entry in the list, without its password and notes. */
interface Entry {
  id: string;
  name: string;
  url: string;
  login: string;
  has_password: boolean;
  file_count: number;
}

/** File of an entry. The size is in bytes. */
interface AttachedFile {
  id: string;
  name: string;
  size: number;
}

/** Position on the page. */
interface Position {
  x: number;
  y: number;
}

/** Entry in the form. */
interface EntryDetails {
  entry: {
    name: string;
    url: string;
    login: string;
    password: string;
    notes: string;
  };
  version: string;
}

/** Open vault. */
interface Summary {
  entries: Entry[];
  damaged: number;
}

/** State of the synchronization for the settings. */
interface SyncInfo {
  is_signed_in: boolean;
  /** Whether the vault on this computer belongs to an account. */
  is_linked: boolean;
  server: string;
  name: string | null;
  email: string | null;
  synced_at: number | null;
}

/** Settings of the app on this computer. */
interface Settings {
  shortcut: string;
  /** Whether the system has given the shortcut to the app. */
  has_shortcut: boolean;
  is_launched_at_login: boolean;
}

/** Entry or file that will be deleted when the time to undo it ends. */
interface Deletion {
  command: "delete_entry" | "delete_file";
  id: string;
}

/** Full-window message with an action and a way out. */
interface Message {
  title: string;
  text: string;
  action: string;
  run: () => Promise<void>;
  other: string;
  runOther: () => void;
  isDangerous?: boolean;
}

/** Time after which a message about a finished action disappears, in milliseconds. */
const STATUS_DURATION = 5000;

/** Time during which a deletion can be undone, in milliseconds. */
const UNDO_DURATION = 10_000;

/** Errors of the synchronization that need an action of the user. */
const ATTENTION = [
  "join_needed",
  "other_account",
  "too_many_items",
  "storage_full",
];

/** Text about a deletion that failed without a connection. It disappears when the connection returns. */
const NO_CONNECTION = "No connection. Try again.";

/** Errors of the synchronization that mean that the account has no space. */
const FULL_ACCOUNT = ["too_many_items", "storage_full"];

/** Errors of the synchronization that mean that the account has another vault. */
const OTHER_VAULT = ["join_needed", "other_account"];

const SCREENS = [
  "loading",
  "message",
  "locked",
  "create",
  "join",
  "change",
  "open",
  "editor",
  "files",
  "settings",
  "keys",
] as const;

type Screen = (typeof SCREENS)[number];

/** Texts of the errors by their codes. */
const ERRORS: Record<string, string> = {
  shortcut_not_allowed:
    "Use two or more of ⌃⌥⇧⌘, including ⌃ or ⌥, with a letter or a digit.",
  shortcut_taken: "Another app uses this shortcut. Choose another one.",
  sign_in_cancelled: "Not signed in",
  wrong_password: "Wrong master password",
  unknown_scheme: "Update the app to open this vault",
  offline: "No connection",
  signed_out: "Not signed in",
  join_needed: "The account has another vault or master password. Sync first.",
  vault_exists: "This Mac already has a vault",
  too_many_items: "The account has the largest number of entries",
  storage_full: "The files of the account take all available space",
  file_too_large: "A file can take up to 10 MB",
  not_a_file: "Folders cannot be attached. Compress the folder first.",
  file_missing: "The file is not on this Mac yet. Connect to sync.",
  other_account:
    "This vault belongs to another account. Sign in to that one to sync.",
  password_unclear:
    "The server did not answer. Keep both master passwords until the next sync.",
  vault_deleted:
    "The vault was deleted from the account. This Mac keeps its copy.",
};

/** Labels of the state of the synchronization by the codes of its errors. */
const SYNC_LABELS: Record<string, string> = {
  signed_out: "Sign in to sync",
  vault_deleted: "Sign in to sync",
  offline: "No connection",
  join_needed: "Finish syncing",
  other_account: "Another account",
  too_many_items: "Account is full",
  storage_full: "Storage is full",
};

/** Reasons of the errors of the synchronization that differ from the usual texts. */
const SYNC_ERRORS: Record<string, string> = {
  offline: "The server is not available. Check the internet connection.",
  join_needed:
    "The account has another vault or master password. Enter it to join the vaults.",
  unknown_scheme: "The vault needs a newer version of Skarb. Update the app.",
};

/** Reason of an unexpected error of the synchronization. */
const SYNC_FAILURE =
  "The server answered with an error. Your changes are safe on this Mac.";

/** Format of the time of the latest synchronization. */
const CLOCK = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });

/** Format of the date of the latest synchronization. */
const DAY = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium" });

let entries: Entry[] = [];
let selectedId: string | null = null;
let screen: Screen = "loading";
let isOpen = false;
let isDeleting = false;
let syncCode = "";
let isSyncing = false;
let isSyncNeeded = false;
let edited: { id: string; version: string } | null = null;
let files: AttachedFile[] = [];
let selectedFileId: string | null = null;
let openEntry: Entry | null = null;
let statusTimer: ReturnType<typeof setTimeout> | undefined;
let deletion: Deletion | null = null;
let deletionTimer: ReturnType<typeof setTimeout> | undefined;
let runMessageAction = async () => {};
let runMessageOther = () => {};

/** Finds an element of the page by its identifier. */
function find<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

/** Finds an input field by its identifier. */
const field = (id: string) => find<HTMLInputElement>(id);

const password = field("password");
const search = field("search");
const list = find("entries");
const fileList = find("file-list");
const menu = find("menu");
const menuButton = find("menu-button");
const entryPassword = field("entry-password");
const shortcutButton = find("shortcut");
const autostart = field("autostart");

/** Buttons that generate a password of each length. */
const lengthButtons = LENGTHS.map((length, index) => {
  const button = document.createElement("button");
  button.type = "button";
  button.tabIndex = 0;
  button.className = "ui-button ui-button-quiet";
  button.textContent = String(length);
  button.title = `⌥${index + 1}`;
  button.addEventListener("click", () => generate(length));
  return button;
});

/** Fields of the entry form by the names of the fields of an entry. */
const ENTRY_FIELDS = {
  name: field("entry-name"),
  url: field("entry-url"),
  login: field("entry-login"),
  password: entryPassword,
  notes: field("entry-notes"),
};

/**
 * Shows a short text at the bottom of the window.
 *
 * - puts an error of a separate form above the button of the form
 * - keeps an error and the text of a running action until the next text
 * - hides the text of a finished action after a delay
 */
function setStatus(text: string, kind: "done" | "error" | "running" = "done") {
  const status = find("status");
  const button = document.querySelector(
    'main.screen:not([hidden]) form [type="submit"]',
  );
  if (kind === "error" && button) {
    button.before(status);
  } else if (status.parentElement !== document.body) {
    document.body.append(status);
  }
  status.textContent = text;
  status.className = status.parentElement === document.body ? "ui-notice" : "";
  status.classList.toggle("ui-error", kind === "error");
  if (status.parentElement !== document.body) {
    button?.scrollIntoView({ block: "nearest" });
  }
  clearTimeout(statusTimer);
  if (text && kind === "done") {
    statusTimer = setTimeout(() => setStatus(""), STATUS_DURATION);
  }
}

/** Opens or closes the menu. */
function setMenu(isVisible: boolean) {
  menu.hidden = !isVisible;
  menuButton.ariaExpanded = String(isVisible);
  if (isVisible) {
    find("sync").focus();
  }
}

/** Moves the focus between the items of the menu with the arrows. */
function handleMenuKey(event: KeyboardEvent) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") {
    return;
  }
  event.preventDefault();
  const items = [...menu.querySelectorAll("button")];
  const index = items.findIndex((item) => item === document.activeElement);
  const step = event.key === "ArrowDown" ? 1 : items.length - 1;
  items[(index + step) % items.length]?.focus();
}

/** Returns true if the app can restart. An open form has to be saved or closed first. */
async function prepareRestart() {
  if (screen !== "editor") {
    return true;
  }
  setStatus("Save or cancel the entry first: the app will restart.", "error");
  return false;
}

/** Erases the forms with secrets. */
function clearForms() {
  for (const form of document.querySelectorAll("form")) {
    form.reset();
  }
  edited = null;
}

/** Opens one of the screens and erases the forms of the others. */
function show(next: Screen, focused?: HTMLElement) {
  screen = next;
  setMenu(false);
  clearForms();
  for (const id of SCREENS) {
    find(id).hidden = id !== next;
  }
  find("menu-box").hidden = next !== "open";
  focused?.focus();
}

/** Opens the screen with a message. */
function showMessage(message: Message) {
  setStatus("");
  find("message-brand").hidden = isOpen;
  find("message-title").textContent = message.title;
  find("message-text").textContent = message.text;
  const action = find("message-action");
  find("message-label").textContent = message.action;
  action.className = `ui-button ${message.isDangerous ? "ui-button-danger" : "ui-button-primary"}`;
  find("message-other").textContent = message.other;
  runMessageAction = message.isDangerous
    ? () => runDeletion(message.run)
    : message.run;
  runMessageOther = message.runOther;
  show("message", action);
}

/** Blocks the buttons of the message, or returns them to work. */
function setDeleting(isRunning: boolean) {
  isDeleting = isRunning;
  const action = find("message-action");
  action.ariaBusy = String(isRunning);
  action.ariaDisabled = String(isRunning);
  find("message-other").ariaDisabled = String(isRunning);
  find("message-progress").textContent = isRunning ? "Deleting…" : "";
}

/**
 * Runs the deletion that the message asks about.
 *
 * - ignores a repeated start
 * - blocks the buttons and the keys until the end
 * - asks to try again if there is no connection
 */
async function runDeletion(run: () => Promise<void>) {
  if (isDeleting) {
    return;
  }
  setStatus("");
  setDeleting(true);
  try {
    await run();
  } catch (error) {
    if (error !== "offline") {
      throw error;
    }
    setStatus(NO_CONNECTION, "error");
  } finally {
    setDeleting(false);
  }
}

/** Shows the button that reveals a hint, or hides it if there is no hint. */
function setHint(id: string, hint: string | null) {
  find(`${id}-show`).hidden = !hint;
  find(id).hidden = true;
  find(id).textContent = hint;
}

/**
 * Loads the hint of a master password for the current screen.
 *
 * - asks the given vault for its hint
 * - keeps the known hint if the vault is not available or has none
 */
async function loadHint(id: string, source: "computer" | "linked" | "account") {
  const current = screen;
  const hint = await invoke<string | null>("get_hint", { source }).catch(
    () => null,
  );
  if (hint && screen === current && find(id).textContent !== hint) {
    setHint(id, hint);
  }
}

/** Shows a hint instead of its button. */
function revealHint(id: string, input: HTMLInputElement) {
  find(`${id}-show`).hidden = true;
  find(id).hidden = false;
  input.focus();
}

/** Opens the screen with the master password and forgets the entries. */
function showLocked() {
  isOpen = false;
  entries = [];
  files = [];
  openEntry = null;
  list.replaceChildren();
  fileList.replaceChildren();
  find("files-title").textContent = "";
  search.value = "";
  show("locked", password);
  setHint("hint", null);
  void loadHint("hint", "computer").then(() => loadHint("hint", "linked"));
}

/** Opens the list of the entries. */
function showList() {
  show("open");
  render();
  focusList();
}

/** Moves the focus to the search, or to the button that adds the first entry. */
function focusList() {
  (entries.length ? search : find("add-first")).focus();
}

/** Opens the first screen of a computer without a vault. */
function showWelcome() {
  showMessage({
    title: "Your passwords stay on this Mac",
    text: "Create an encrypted vault. It works without an account and without a connection.",
    action: "Create a vault",
    run: async () => showCreate(),
    other: "I have an account, sign in",
    runOther: () => void attempt(signIn),
  });
}

/** Opens the form with a new master password. */
function showCreate() {
  setStatus("");
  show("create", field("new-password"));
}

/** Shows an error, or opens the locked vault if the key is gone. */
function showError(error: unknown) {
  const code = String(error);
  if (code === "locked") {
    setStatus("");
    showLocked();
  } else {
    setStatus(ERRORS[code] ?? "Something went wrong", "error");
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

/** Shows the state of the synchronization. */
function showSyncState(code: string) {
  syncCode = code;
  const label = isSyncing
    ? "Syncing…"
    : code
      ? (SYNC_LABELS[code] ?? "Could not sync")
      : "Synced";
  find("sync").textContent = label;
  menuButton.classList.toggle("attention", ATTENTION.includes(code));
  if (screen === "settings") {
    void attempt(showSyncInfo);
  }
}

/** Describes a time, with a word instead of the date for the current day. */
function describeTime(time: number): string {
  const date = new Date(time);
  const clock = CLOCK.format(date);
  return date.toDateString() === new Date().toDateString()
    ? `Today, ${clock}`
    : `${DAY.format(date)}, ${clock}`;
}

/**
 * Shows the account, the server and the result of the latest synchronization in the settings.
 *
 * - without an account shows only the button that signs in
 * - shows the reason of an error and keeps the time of the latest success
 */
async function showSyncInfo() {
  const info = await invoke<SyncInfo>("get_sync_info");
  const isOn = info.is_signed_in;
  const code = isOn && !isSyncing ? syncCode : "";
  const isOffline = code === "offline";
  const syncButton = find<HTMLButtonElement>("sync-now");
  const accountButton = find("account");
  find("sync-off").hidden = isOn;
  find("sync-details").hidden = !isOn;
  find("delete-account-vault").hidden =
    !isOn || !info.is_linked || OTHER_VAULT.includes(syncCode);
  syncButton.hidden = !isOn;
  find("sync-state").textContent = !isOn
    ? ""
    : isSyncing
      ? "Syncing…"
      : isOffline
        ? "No connection"
        : code
          ? "Could not sync"
          : info.synced_at
            ? "Synced"
            : "";
  find("sync-name").textContent = info.name;
  find("sync-email").textContent = info.email ?? (info.name ? "" : "Not yet");
  find("sync-email").classList.toggle("muted", Boolean(info.name));
  find("sync-server").textContent = info.server;
  find("sync-time").textContent = info.synced_at
    ? describeTime(info.synced_at)
    : "Not yet";
  find("sync-error").textContent = code
    ? (SYNC_ERRORS[code] ?? ERRORS[code] ?? SYNC_FAILURE)
    : "";
  syncButton.setAttribute("aria-disabled", String(isSyncing));
  syncButton.textContent =
    code === "join_needed"
      ? "Enter the master password"
      : code
        ? "Try again"
        : "Sync now";
  accountButton.className = `ui-button ${isOn ? "ui-button-quiet" : "ui-button-primary"}`;
  accountButton.innerHTML = `${isOn ? "Sign out" : "Sign in"} <kbd class="ui-key">⇧⌘L</kbd>`;
}

/**
 * Synchronizes the vault in the background.
 *
 * - runs once more if it was requested during the previous run
 * - shows the new entries and the state of the synchronization
 */
async function sync() {
  if (isSyncing) {
    isSyncNeeded = true;
    return;
  }
  isSyncing = true;
  showSyncState(syncCode);
  let code: string;
  do {
    isSyncNeeded = false;
    try {
      code = "";
      showEntries(await invoke<Summary>("sync_vault"));
      if (screen === "files") {
        await loadFiles();
      }
    } catch (error) {
      code = String(error);
    }
  } while (isSyncNeeded && !code);
  isSyncing = false;
  if (!isOpen) {
    return;
  }
  if (code === "vault_deleted") {
    setStatus(ERRORS[code], "error");
  }
  showSyncState(code);
}

/** Opens the form with the master password of the account. */
function showJoin() {
  void attempt(finishDeletion);
  setStatus("");
  show("join", field("account-password"));
  setHint("account-hint", null);
  void loadHint("account-hint", "account");
}

/** Signs in through the browser and synchronizes the vault. */
async function signIn() {
  await finishDeletion();
  setStatus("Finish signing in in the browser", "running");
  await invoke("sign_in");
  setStatus("");
  if (!isOpen) {
    await start();
    return;
  }
  showList();
  await sync();
  if (syncCode === "join_needed" && isOpen) {
    showJoin();
  } else if (syncCode === "other_account") {
    await invoke("sign_out");
    showError(syncCode);
  }
}

/** Signs out. The vault stays open. */
async function signOut() {
  await invoke("sign_out");
  setStatus("Signed out. The vault stays on this Mac.");
}

/** Signs in, or signs out if the user is signed in. */
async function toggleAccount() {
  if (await invoke<boolean>("is_signed_in")) {
    await signOut();
    showSyncState("signed_out");
    if (screen !== "settings") {
      showList();
    }
  } else {
    await signIn();
  }
}

/** Runs the action that the state of the synchronization needs. */
async function resolveSync() {
  if (syncCode === "signed_out" || syncCode === "vault_deleted") {
    await signIn();
  } else if (syncCode === "join_needed") {
    showJoin();
  } else {
    await sync();
    if (syncCode && screen !== "settings") {
      showError(syncCode);
    }
  }
}

/**
 * Opens the first screen.
 *
 * - asks for the master password if this computer has a vault
 * - downloads the vault of a signed-in user
 * - otherwise offers to create a vault
 */
async function start() {
  const status = await invoke<string>("get_status");
  if (status === "locked") {
    showLocked();
    return;
  }
  if (status === "new") {
    showWelcome();
    return;
  }
  show("loading");
  try {
    await invoke("download");
    showLocked();
  } catch (error) {
    if (error === "no_vault") {
      showCreate();
      return;
    }
    if (error === "signed_out") {
      showWelcome();
      return;
    }
    showMessage({
      title: "The vault is in your account",
      text: "Connect to the internet to copy it to this Mac. After that it opens without a connection.",
      action: "Try again",
      run: start,
      other: "Create another vault on this Mac",
      runOther: showCreate,
    });
    showError(error);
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
    setStatus("This entry has no password", "error");
    return;
  }
  await invoke("copy_password", { id: entry.id });
  setStatus("Password copied. It leaves the clipboard in 30 seconds.");
}

/** Copies the login of an entry. */
async function copyLogin(entry: Entry) {
  if (!entry.login) {
    setStatus("This entry has no login", "error");
    return;
  }
  await invoke("copy_login", { id: entry.id });
  setStatus("Login copied");
}

/** Shows or hides the password in the form. */
function setReveal(isVisible: boolean) {
  entryPassword.type = isVisible ? "text" : "password";
  find("reveal").innerHTML =
    `${isVisible ? "Hide" : "Show"} <kbd class="ui-key">⌥V</kbd>`;
}

/** Draws the lengths of a generated password and marks the chosen one. */
function renderLengths() {
  const chosen = loadLength();
  for (const [index, button] of lengthButtons.entries()) {
    const isChosen = LENGTHS[index] === chosen;
    button.ariaPressed = String(isChosen);
    button.classList.toggle("ui-selected", isChosen);
  }
}

/** Remembers the length and puts a new password of this length into the form. */
function generate(length: Length = loadLength()) {
  saveLength(length);
  renderLengths();
  entryPassword.value = generatePassword(length);
  setReveal(true);
}

/** Opens the form with a new entry. */
function addEntry() {
  setStatus("");
  show("editor", ENTRY_FIELDS.name);
  setReveal(false);
  find("editor-title").textContent = "New password";
}

/** Opens the form with an existing entry. */
async function editEntry({ id }: Entry) {
  const { entry, version } = await invoke<EntryDetails>("get_entry", { id });
  addEntry();
  find("editor-title").textContent = "Edit password";
  for (const [name, input] of Object.entries(ENTRY_FIELDS)) {
    input.value = entry[name as keyof typeof entry];
  }
  edited = { id, version };
}

/** Saves the entry from the form. */
async function saveEntry() {
  const { name, url, login, password, notes } = ENTRY_FIELDS;
  selectedId = await invoke<string>("save_entry", {
    edited,
    entry: {
      name: name.value.trim(),
      url: url.value.trim(),
      login: login.value.trim(),
      password: password.value,
      notes: notes.value,
    },
  });
  search.value = "";
  showEntries(await invoke<Summary>("get_summary"));
  showList();
  setStatus("Saved");
  void sync();
}

/** Shows the entries and the files that are left after a deletion or its undoing. */
async function refresh() {
  showEntries(await invoke<Summary>("get_summary"));
  if (screen === "files") {
    await loadFiles();
  }
}

/** Forgets the entry or the file that is waiting for its deletion and returns it. */
function takeDeletion(): Deletion | null {
  const taken = deletion;
  deletion = null;
  clearTimeout(deletionTimer);
  if (find("status").querySelector("button")) {
    setStatus("");
  }
  return taken;
}

/** Deletes the entry or the file whose time to undo has ended. */
async function finishDeletion() {
  const taken = takeDeletion();
  if (taken) {
    await invoke(taken.command, { id: taken.id });
    await refresh();
    void sync();
  }
}

/** Returns the entry or the file that is waiting for its deletion. */
async function undoDeletion() {
  const taken = takeDeletion();
  if (!taken) {
    return;
  }
  if (taken.command === "delete_entry") {
    selectedId = taken.id;
  } else {
    selectedFileId = taken.id;
  }
  await refresh();
  setStatus("Restored");
}

/**
 * Hides an entry or a file and deletes it later.
 *
 * - finishes the previous deletion
 * - hides the entry or the file
 * - shows a button that returns it
 * - deletes it when the time to undo ends
 */
async function startDeletion(next: Deletion) {
  await finishDeletion();
  deletion = next;
  deletionTimer = setTimeout(() => void attempt(finishDeletion), UNDO_DURATION);
  await refresh();
  setStatus("Deleted", "running");
  const button = document.createElement("button");
  button.type = "button";
  button.tabIndex = 0;
  button.className = "ui-button ui-button-quiet";
  button.innerHTML = 'Undo <kbd class="ui-key">⌘Z</kbd>';
  button.addEventListener("click", () => void attempt(undoDeletion));
  find("status").append(button);
}

/** Deletes an entry with its files. */
const deleteEntry = ({ id }: Entry) =>
  startDeletion({ command: "delete_entry", id });

/** Deletes a file. */
const deleteFile = ({ id }: AttachedFile) =>
  startDeletion({ command: "delete_file", id });

/** Formats the size of a file. */
function formatSize(size: number): string {
  if (size < 1000) {
    return `${size} B`;
  }
  return size < 1_000_000
    ? `${(size / 1000).toFixed(1)} KB`
    : `${(size / 1_000_000).toFixed(1)} MB`;
}

/** Creates the row of a file. */
function createFileRow(file: AttachedFile): HTMLLIElement {
  const row = createRow(
    createIcon("clip"),
    file.name,
    formatSize(file.size),
    file.id === selectedFileId,
  );
  row.addEventListener("click", (event) => {
    selectedFileId = file.id;
    renderFiles();
    if (event.detail === 2) {
      void attempt(() => saveFile(file));
    }
  });
  return row;
}

/** Draws the files of the open entry and keeps one of them selected. */
function renderFiles() {
  if (!files.some(({ id }) => id === selectedFileId)) {
    selectedFileId = files[0]?.id ?? null;
  }
  fileList.replaceChildren(...files.map(createFileRow));
  fileList
    .querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest" });
  const isEmpty = files.length === 0;
  find("files-empty").hidden = !isEmpty;
  fileList.hidden = isEmpty;
  find("attach").hidden = isEmpty;
  find("file-actions").hidden = isEmpty;
  if (screen === "files" && document.activeElement === document.body) {
    focusFiles();
  }
}

/** Moves the focus to the files, or to the button that attaches the first one. */
function focusFiles() {
  (files.length ? fileList : find("attach-first")).focus();
}

/** Loads the files of the open entry, or returns to the list if the entry is gone. */
async function loadFiles() {
  const id = openEntry?.id;
  if (!id || !entries.some((entry) => entry.id === id)) {
    showList();
    return;
  }
  const loaded = await invoke<AttachedFile[]>("get_files", { entryId: id });
  if (openEntry?.id === id) {
    files = loaded.filter((file) => file.id !== deletion?.id);
    renderFiles();
  }
}

/** Opens the screen with the files of an entry. */
async function showFiles(entry: Entry) {
  openEntry = entry;
  files = [];
  await loadFiles();
  setStatus("");
  find("files-title").textContent = `Files: ${entry.name}`;
  show("files");
  focusFiles();
}

/**
 * Adds files to an entry.
 *
 * - runs the command that chooses the files
 * - shows the files of the entry and synchronizes the vault
 */
async function attach(command: "attach_files" | "attach_dropped", id: string) {
  setStatus("");
  const count = await invoke<number>(command, { entryId: id });
  if (count === 0) {
    return;
  }
  showEntries(await invoke<Summary>("get_summary"));
  const entry = entries.find((other) => other.id === id);
  if (entry) {
    await showFiles(entry);
  }
  setStatus(count === 1 ? "The file is attached" : `${count} files attached`);
  void sync();
}

/** Adds files that the user chooses to the open entry. */
async function attachFiles() {
  if (openEntry) {
    await attach("attach_files", openEntry.id);
  }
}

/** Saves a decrypted file where the user chooses. */
async function saveFile({ id, name }: AttachedFile) {
  setStatus("");
  if (await invoke<boolean>("save_file", { id })) {
    setStatus(`${name} is saved`);
  }
  fileList.focus();
}

/**
 * Handles the keys of the list of the files.
 *
 * - arrows select a file
 * - Enter saves the file to the disk
 * - Command and Backspace deletes the file
 */
function handleFileKey(event: KeyboardEvent) {
  const index = files.findIndex(({ id }) => id === selectedFileId);
  const file = files[index];
  if (!file) {
    return;
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const next = index + (event.key === "ArrowDown" ? 1 : -1);
    selectedFileId = files[next]?.id ?? selectedFileId;
    renderFiles();
  } else if (event.key === "Enter") {
    event.preventDefault();
    void attempt(() => saveFile(file));
  } else if (event.key === "Backspace" && event.metaKey) {
    event.preventDefault();
    deleteFile(file);
  }
}

/** Finds the entry to which files dropped at a position belong, and its element. */
function findTarget({ x, y }: Position): [Entry, Element] | null {
  if (screen === "files" && openEntry) {
    return [openEntry, find("files")];
  }
  const row = document.elementFromPoint(x, y)?.closest("#entries li");
  const entry = row && findEntries()[[...list.children].indexOf(row)];
  return screen === "open" && entry ? [entry, row] : null;
}

/** Marks the element on which the files will be dropped. */
function markTarget(position: Position | null) {
  for (const element of document.querySelectorAll(".target")) {
    element.classList.remove("target");
  }
  if (position) {
    findTarget(position)?.[1].classList.add("target");
  }
}

/** Runs an action with the selected file. */
function withFile(run: (file: AttachedFile) => Promise<void> | void) {
  const file = files.find(({ id }) => id === selectedFileId);
  if (file) {
    void attempt(async () => run(file));
  }
}

/** Adds dropped files to the entry under the pointer. */
async function dropFiles(position: Position) {
  markTarget(null);
  const target = findTarget(position);
  if (target) {
    await attach("attach_dropped", target[0].id);
  } else if (isOpen) {
    setStatus("Drop the files on an entry", "error");
  }
}

/** Creates an icon of the sprite. */
function createIcon(name: string): SVGSVGElement {
  const namespace = "http://www.w3.org/2000/svg";
  const icon = document.createElementNS(namespace, "svg");
  icon.classList.add("icon");
  icon.ariaHidden = "true";
  const use = document.createElementNS(namespace, "use");
  use.setAttribute("href", `#icon-${name}`);
  icon.append(use);
  return icon;
}

/** Creates a row with a tile, a name and a line of details. */
function createRow(
  tile: string | SVGSVGElement,
  name: string,
  details: string,
  isSelected: boolean,
): HTMLLIElement {
  const row = document.createElement("li");
  row.role = "option";
  row.ariaSelected = String(isSelected);
  const square = document.createElement("span");
  square.className = "tile";
  square.ariaHidden = "true";
  square.append(tile);
  const text = document.createElement("div");
  const title = document.createElement("p");
  title.textContent = name;
  text.append(title);
  if (details) {
    const line = document.createElement("p");
    line.className = "muted";
    line.textContent = details;
    text.append(line);
  }
  row.append(square, text);
  return row;
}

/** Creates the row of an entry. */
function createEntryRow(entry: Entry): HTMLLIElement {
  const letter = [...entry.name.trim()][0]?.toUpperCase() ?? "";
  const details = entry.login || entry.url.replace(/^https?:\/\//, "");
  const row = createRow(letter, entry.name, details, entry.id === selectedId);
  if (entry.file_count > 0) {
    const count = document.createElement("span");
    count.className = "count";
    count.ariaLabel = `Files: ${entry.file_count}`;
    count.append(createIcon("clip"), String(entry.file_count));
    row.append(count);
  }
  row.addEventListener("click", (event) => {
    selectedId = entry.id;
    render();
    if (event.detail === 2) {
      void attempt(() => copyPassword(entry));
    }
  });
  return row;
}

/**
 * Draws the entries that match the search and keeps one of them selected.
 *
 * - shows the invitation to add an entry if the vault is empty
 * - shows the actions of the selected entry
 */
function render() {
  const found = findEntries();
  let selected = found.find(({ id }) => id === selectedId);
  if (!selected) {
    selected = found[0];
    selectedId = selected?.id ?? null;
  }
  list.replaceChildren(...found.map(createEntryRow));
  list
    .querySelector('[aria-selected="true"]')
    ?.scrollIntoView({ block: "nearest" });
  const isEmpty = entries.length === 0;
  const isChanged = find("open").classList.contains("empty") !== isEmpty;
  find("open").classList.toggle("empty", isEmpty);
  find("empty").hidden = !isEmpty;
  find("nothing").hidden = isEmpty || found.length > 0;
  list.hidden = !selected;
  find("entry-actions").hidden = !selected;
  field("copy-password").disabled = !selected?.has_password;
  field("copy-login").disabled = !selected?.login;
  if (isChanged && screen === "open" && menu.hidden) {
    focusList();
  }
}

/** Clears the search. */
function clearSearch() {
  search.value = "";
  render();
  search.focus();
}

/** Shows the entries of the open vault. */
function showEntries(summary: Summary) {
  entries = summary.entries.filter(({ id }) => id !== deletion?.id);
  if (summary.damaged > 0) {
    setStatus(`Damaged entries: ${summary.damaged}`, "error");
  }
  render();
}

/** Shows a vault that was just opened and synchronizes it. */
function openVault(summary: Summary) {
  isOpen = true;
  setStatus("");
  showSyncState("");
  showEntries(summary);
  showList();
  void sync();
}

/** Selects the next or the previous entry. */
function moveSelection(step: number) {
  const found = findEntries();
  const index = found.findIndex(({ id }) => id === selectedId) + step;
  selectedId = found[Math.max(0, Math.min(index, found.length - 1))]?.id;
  render();
}

/** Shows the global shortcut and the launch at login. */
async function showAppSettings() {
  const settings = await invoke<Settings>("get_settings");
  shortcutButton.textContent = "Change";
  find("shortcut-keys").textContent = settings.shortcut;
  find("global-key").textContent = settings.shortcut;
  autostart.checked = settings.is_launched_at_login;
  find("shortcut-error").textContent = settings.has_shortcut
    ? ""
    : ERRORS.shortcut_taken;
}

/** Starts waiting for a new global shortcut. */
function startRecording() {
  shortcutButton.focus();
  shortcutButton.dataset.recording = "";
  shortcutButton.textContent = "Press the keys";
  find("shortcut-error").textContent = "";
}

/** Stops waiting for a new global shortcut and shows the current one. */
async function stopRecording() {
  if ("recording" in shortcutButton.dataset) {
    delete shortcutButton.dataset.recording;
    await showAppSettings();
  }
}

/**
 * Takes the new global shortcut from the pressed keys.
 *
 * - waits until a key that is not a modifier is pressed
 * - leaves the shortcut unchanged if the key is Escape or Tab
 * - replaces the shortcut, or shows why it is not possible
 */
async function recordShortcut(event: KeyboardEvent) {
  if (!("recording" in shortcutButton.dataset)) {
    return;
  }
  event.stopPropagation();
  if (["Control", "Alt", "Shift", "Meta"].includes(event.key)) {
    return;
  }
  if (event.code === "Tab") {
    await stopRecording();
    return;
  }
  event.preventDefault();
  if (event.repeat) {
    return;
  }
  let code = "";
  if (event.code !== "Escape") {
    const shortcut = [
      event.ctrlKey && "Control",
      event.altKey && "Alt",
      event.shiftKey && "Shift",
      event.metaKey && "Super",
      event.code,
    ]
      .filter(Boolean)
      .join("+");
    await invoke("set_shortcut", { shortcut }).catch((error) => {
      code = String(error);
    });
  }
  await stopRecording();
  if (code) {
    find("shortcut-error").textContent = ERRORS[code] ?? "Something went wrong";
  }
}

/** Turns the launch at login on or off and shows the result. */
async function changeAutostart() {
  try {
    await invoke("set_launch_at_login", { isEnabled: autostart.checked });
  } finally {
    await showAppSettings();
  }
}

/** Opens the screen with the account, the app and the vault, and moves the focus to an element. */
async function showSettings(focused?: HTMLElement) {
  await Promise.all([showSyncInfo(), showAppSettings()]);
  setStatus("");
  const syncButton = find("sync-now");
  show(
    "settings",
    focused ?? (syncButton.hidden ? find("account") : syncButton),
  );
}

/** Opens the form with a new master password. */
async function changePassword() {
  setStatus("");
  show("change", field("current-password"));
}

/** Returns the state of the synchronization, or nothing if the vault cannot be read. */
async function loadSyncInfo(): Promise<SyncInfo | null> {
  try {
    return await invoke<SyncInfo>("get_sync_info");
  } catch {
    return null;
  }
}

/**
 * Asks whether to delete the vault from this computer and deletes it.
 *
 * - tells whether the account has a copy
 */
async function forgetVault(cancel: () => void) {
  const info = await loadSyncInfo();
  showMessage({
    title: "Delete the vault from this Mac?",
    text:
      info?.is_linked !== false
        ? "Nobody can recover a master password. Entries that are not in your account will be lost forever. The account keeps its own copy."
        : "All passwords and files on this Mac will be deleted forever. They are not in an account, and nobody can restore them.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      takeDeletion();
      await invoke("forget");
      await startAgain();
    },
    other: "Cancel",
    runOther: cancel,
  });
  find("message-other").focus();
}

/** Erases the deleted vault from the window and opens the first screen. */
async function startAgain() {
  isOpen = false;
  entries = [];
  list.replaceChildren();
  await start();
}

/**
 * Asks whether to delete the vault whose master password is forgotten.
 *
 * - deletes it from this computer and from the account of the signed-in user
 * - without an account or a sign-in deletes it only from this computer
 * - offers to delete it only from this computer if the account has another vault
 */
async function forgetPassword() {
  const info = await loadSyncInfo();
  if (!info?.is_signed_in || !info.is_linked) {
    await forgetVault(showLocked);
    return;
  }
  showMessage({
    title: "Delete the vault and start over?",
    text: "It will be deleted from this Mac and your account forever. Copies on your other Macs still need their master password.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      try {
        await invoke("delete_everywhere");
      } catch (error) {
        if (!OTHER_VAULT.includes(String(error))) {
          throw error;
        }
        await forgetVault(showLocked);
        return;
      }
      await startAgain();
    },
    other: "Cancel",
    runOther: showLocked,
  });
  find("message-other").focus();
}

/** Synchronizes the vault and returns the code of the error that prevents its deletion from the account. */
async function prepareAccountDeletion(): Promise<string> {
  await finishDeletion();
  setStatus("Syncing…", "running");
  try {
    showEntries(await invoke<Summary>("sync_vault"));
    return "";
  } catch (error) {
    const code = String(error);
    return FULL_ACCOUNT.includes(code) ? "" : code;
  }
}

/**
 * Asks whether to delete the vault from the account and deletes it.
 *
 * - synchronizes the vault before the question
 * - returns to the settings
 */
async function deleteAccountVault() {
  const code = await prepareAccountDeletion();
  if (!isOpen || screen !== "settings") {
    return;
  }
  if (code) {
    showSyncState(code);
    await showSettings();
    if (code === "locked" || code === "vault_deleted") {
      showError(code);
    }
    return;
  }
  showMessage({
    title: "Delete the vault from the account?",
    text: "The copy in the account cannot be restored. All your Macs will be signed out and stop syncing. Each keeps its own copy.",
    action: "Delete the vault",
    isDangerous: true,
    run: async () => {
      await invoke("delete_account_vault");
      if (!isOpen) {
        return;
      }
      showSyncState("vault_deleted");
      await showSettings();
      setStatus(ERRORS.vault_deleted ?? "");
    },
    other: "Cancel",
    runOther: () => {
      void attempt(() => showSettings(find("delete-account-vault")));
    },
  });
  find("message-other").focus();
}

/** Locks the vault. */
async function lock() {
  await finishDeletion();
  await invoke("lock");
  setStatus("");
  showLocked();
}

/**
 * Connects a form to an action.
 *
 * - checks that the repeated password is the same and that the hint does not reveal it
 * - blocks the button during the action
 * - selects the first field after an error
 */
function onSubmit(
  id: string,
  run: () => Promise<void>,
  chosen?: [
    next: HTMLInputElement,
    repeated: HTMLInputElement,
    hint: HTMLInputElement,
  ],
) {
  const form = find<HTMLFormElement>(id);
  const button = form.querySelector<HTMLButtonElement>('[type="submit"]')!;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (button.disabled) {
      return;
    }
    if (chosen) {
      const [next, repeated, hint] = chosen;
      if (next.value !== repeated.value) {
        setStatus("The passwords do not match", "error");
        repeated.select();
        return;
      }
      if (revealsPassword(hint.value, next.value)) {
        setStatus("The hint contains a part of the password", "error");
        hint.select();
        return;
      }
    }
    button.disabled = true;
    setStatus("Please wait…", "running");
    const previous = screen;
    void attempt(run).finally(() => {
      button.disabled = false;
      if (screen === previous && previous !== "editor") {
        form.querySelector("input")?.select();
      }
    });
  });
}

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
    if (isOpen) {
      showList();
    }
    setStatus("The master password is changed");
  },
  [field("next-password"), field("next-password-again"), field("next-hint")],
);
onSubmit("editor-form", saveEntry);

/** Runs an action with the selected entry. */
function withSelected(run: (entry: Entry) => Promise<void> | void) {
  const entry = entries.find(({ id }) => id === selectedId);
  if (entry) {
    void attempt(async () => run(entry));
  }
}

/**
 * Handles the keys of the list.
 *
 * - arrows select an entry
 * - Enter copies the password, with Shift the login
 * - Command and Enter opens the form
 * - Command and Backspace deletes the entry if the search is empty
 */
function handleListKey(event: KeyboardEvent) {
  if (event.isComposing) {
    return;
  }
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    moveSelection(event.key === "ArrowDown" ? 1 : -1);
  } else if (event.key === "Enter") {
    event.preventDefault();
    withSelected(
      event.metaKey ? editEntry : event.shiftKey ? copyLogin : copyPassword,
    );
  } else if (event.key === "Backspace" && event.metaKey && !search.value) {
    event.preventDefault();
    withSelected(deleteEntry);
  }
}

/** Returns to the previous screen, or hides the window if there is none. */
function goBack() {
  if (!menu.hidden) {
    setMenu(false);
    focusList();
  } else if (screen === "open" && search.value) {
    clearSearch();
  } else if (screen === "message" && isOpen) {
    runMessageOther();
  } else if (screen === "message" || screen === "create") {
    if (screen === "create") {
      leave();
    } else {
      void invoke("hide");
    }
  } else if (isOpen && screen !== "open") {
    leave();
  } else {
    void invoke("hide");
  }
}

/** Closes a form or a message. */
function leave() {
  setStatus("");
  if (isOpen) {
    showList();
  } else {
    void attempt(start);
  }
}

/** Opens the files of the selected entry, or adds files on the screen with the files. */
function openFiles() {
  if (screen === "open") {
    withSelected(showFiles);
  } else if (screen === "files") {
    return attachFiles();
  }
}

/** Opens the form with the selected entry. */
function edit() {
  if (screen === "open") {
    withSelected(editEntry);
  }
}

/** Deletes the selected entry or file. */
function remove() {
  if (screen === "open") {
    withSelected(deleteEntry);
  } else if (screen === "files") {
    withFile(deleteFile);
  }
}

/** Moves the focus to the search, and from another screen returns to the list. */
function openSearch() {
  if (screen !== "open") {
    leave();
  }
  setMenu(false);
  search.focus();
  search.select();
}

/** Adds files to the open entry on the screen with the files, or an entry on the other screens. */
function add() {
  return screen === "files" ? attachFiles() : addEntry();
}

/** Opens the list of the keys. */
async function showKeys() {
  await showAppSettings();
  setStatus("");
  show("keys", find("key-list"));
}

/** Checks that a key types a character into a field that is not the empty search. */
function isTyping({ target }: KeyboardEvent): boolean {
  return target === search
    ? search.value !== ""
    : target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement;
}

/** Actions of the keys with Command. */
const COMMANDS: Record<string, () => Promise<void> | void> = {
  KeyN: add,
  KeyO: openFiles,
  KeyE: edit,
  KeyK: openSearch,
  KeyL: lock,
  Comma: showSettings,
  Slash: showKeys,
};

/** Actions of the keys with Shift and Command. */
const SHIFT_COMMANDS: Record<string, () => Promise<void> | void> = {
  KeyL: toggleAccount,
  KeyO: () => invoke("open_website"),
};

/** Actions of the keys without modifiers outside the fields. */
const PLAIN_KEYS: Record<string, () => Promise<void> | void> = {
  KeyN: add,
  KeyE: edit,
  Slash: openSearch,
  Backspace: remove,
};

/** Actions of the keys with Option in the form of an entry. */
const FORM_KEYS: Record<string, () => void> = {
  KeyG: () => generate(),
  Digit1: () => generate(LENGTHS[0]),
  Digit2: () => generate(LENGTHS[1]),
  Digit3: () => generate(LENGTHS[2]),
  KeyV: () => setReveal(entryPassword.type === "password"),
};

/**
 * Handles the keys that work on every screen.
 *
 * - skips keys that the list has handled and all keys during a deletion
 * - runs the action of a key with Command, or with Shift and Command, if the vault is open
 * - undoes a deletion with Command and Z outside a filled field
 * - runs the action of a key with Option in the form
 * - submits the form with Command and Enter
 * - opens the list of the keys with the question mark outside a filled field
 * - runs the action of a key without modifiers outside the fields of the lists
 * - goes back with Escape
 */
function handleKey(event: KeyboardEvent) {
  if (event.defaultPrevented) {
    return;
  }
  if (isDeleting) {
    if (event.key === "Escape") {
      event.preventDefault();
    }
    return;
  }
  const isCommand = event.metaKey && !event.ctrlKey && !event.altKey;
  const isOption = event.altKey && !event.metaKey && !event.ctrlKey;
  const isPlain =
    !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
  const isOnList = screen === "open" || screen === "files";
  const command = (event.shiftKey ? SHIFT_COMMANDS : COMMANDS)[event.code];
  const formKey = FORM_KEYS[event.code];
  const plainKey = PLAIN_KEYS[event.code];
  if (isCommand && event.code === "KeyZ" && deletion) {
    if (!event.shiftKey && !isTyping(event)) {
      event.preventDefault();
      void attempt(undoDeletion);
    }
  } else if (isCommand && command) {
    event.preventDefault();
    if (isOpen && !(event.code === "KeyN" && screen === "editor")) {
      void attempt(async () => command());
    }
  } else if (screen === "editor" && isOption && formKey) {
    event.preventDefault();
    formKey();
  } else if (screen === "editor" && isCommand && event.key === "Enter") {
    event.preventDefault();
    find<HTMLFormElement>("editor-form").requestSubmit();
  } else if (event.key === "?" && isOpen && !isTyping(event)) {
    event.preventDefault();
    void attempt(showKeys);
  } else if (
    isPlain &&
    isOnList &&
    plainKey &&
    !(event.target instanceof HTMLInputElement)
  ) {
    event.preventDefault();
    void attempt(async () => plainKey());
  } else if (event.key === "Escape" && !event.isComposing) {
    event.preventDefault();
    goBack();
  }
}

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
  if (find("status").textContent === NO_CONNECTION) {
    setStatus("");
  }
});
find("version").textContent = version;
onClick("message-action", () => runMessageAction());
onClick("message-other", () => {
  if (!isDeleting) {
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
    if (isOpen) {
      void invoke("touch");
    }
  });
}

/** Moves the name of the app to the edge while the window has no buttons. */
async function updateFullScreen() {
  const isFullScreen = await getCurrentWindow().isFullscreen();
  document.documentElement.toggleAttribute("data-fullscreen", isFullScreen);
}

window.addEventListener("resize", () => {
  render();
  void attempt(updateFullScreen);
});
/** Marks the page while the window does not have the focus. */
function updateFocus() {
  if (document.hasFocus()) {
    delete document.documentElement.dataset.window;
  } else {
    document.documentElement.dataset.window = "inactive";
  }
}

window.addEventListener("blur", updateFocus);
window.addEventListener("focus", updateFocus);
updateFocus();
window.addEventListener("focus", () => {
  if (screen === "open" && menu.hidden) {
    focusList();
    search.select();
  } else if (screen === "locked") {
    password.focus();
  }
  if (isOpen) {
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
