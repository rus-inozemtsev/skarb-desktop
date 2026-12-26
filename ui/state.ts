import type { Screen } from "./screens";
import type { AttachedFile, Deletion, Entry } from "./types";

/** State of the window that several modules use. */
interface State {
  /** Screen that is open. */
  screen: Screen;
  /** Whether the vault is open. */
  isOpen: boolean;
  /** Entries of the open vault. */
  entries: Entry[];
  /** Selected entry in the list. */
  selectedId: string | null;
  /** Entry in the form and its version. A new entry has none. */
  edited: { id: string; version: string } | null;
  /** Entry whose files are open. */
  openEntry: Entry | null;
  /** Files of the open entry. */
  files: AttachedFile[];
  /** Selected file in the list. */
  selectedFileId: string | null;
  /** Entry or file that is waiting for its deletion. */
  deletion: Deletion | null;
  /** Whether the vault is being deleted. */
  isDeleting: boolean;
  /** Whether the vault is being synchronized. */
  isSyncing: boolean;
  /** Code of the error of the latest synchronization, or an empty string. */
  syncCode: string;
}

/** Current state of the window. */
export const state: State = {
  screen: "loading",
  isOpen: false,
  entries: [],
  selectedId: null,
  edited: null,
  openEntry: null,
  files: [],
  selectedFileId: null,
  deletion: null,
  isDeleting: false,
  isSyncing: false,
  syncCode: "",
};
