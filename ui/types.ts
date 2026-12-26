/** Entry in the list, without its password and notes. */
export interface Entry {
  id: string;
  name: string;
  url: string;
  login: string;
  has_password: boolean;
  file_count: number;
}

/** File of an entry. The size is in bytes. */
export interface AttachedFile {
  id: string;
  name: string;
  size: number;
}

/** Entry in the form. */
export interface EntryDetails {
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
export interface Summary {
  entries: Entry[];
  damaged: number;
}

/** State of the synchronization for the settings. */
export interface SyncInfo {
  is_signed_in: boolean;
  /** Whether the vault on this computer belongs to an account. */
  is_linked: boolean;
  server: string;
  name: string | null;
  email: string | null;
  synced_at: number | null;
}

/** Settings of the app on this computer. */
export interface Settings {
  shortcut: string;
  /** Whether the system has given the shortcut to the app. */
  has_shortcut: boolean;
  is_launched_at_login: boolean;
}

/** Entry or file that will be deleted when the time to undo it ends. */
export interface Deletion {
  command: "delete_entry" | "delete_file";
  id: string;
}
