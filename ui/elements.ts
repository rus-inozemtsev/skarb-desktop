import { field, find } from "./dom";

/** Field with the master password of the locked vault. */
export const password = field("password");

/** Field with the search in the entries. */
export const search = field("search");

/** List of the entries. */
export const list = find("entries");

/** List of the files of an entry. */
export const fileList = find("file-list");
