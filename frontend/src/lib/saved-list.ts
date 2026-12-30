import type { Inventory } from '$lib/inventory';
import { inventoryHash } from '$lib/share-inventory';

/** Remembers which list the visitor last saved as a link or a file. */
export const SAVED_KEY = 'murmelbahn.saved';

export interface SavedList {
  /** The saved list, written as in a link. */
  list: string;
  /** The visitor does not want to hear about changes until the next save. */
  quiet: boolean;
}

export const savedList = (inv: Inventory): SavedList => ({
  list: inventoryHash(inv),
  quiet: false
});

export function loadSaved(): SavedList | null {
  try {
    const value = JSON.parse(localStorage.getItem(SAVED_KEY) ?? 'null');
    return typeof value?.list === 'string'
      ? { list: value.list, quiet: value.quiet === true }
      : null;
  } catch {
    return null;
  }
}

export function storeSaved(saved: SavedList) {
  try {
    localStorage.setItem(SAVED_KEY, JSON.stringify(saved));
  } catch {
    // Storage blocked: there is nothing to remind of later.
  }
}

/** Whether the list on this device is no longer the one that was saved. */
export const outdated = (saved: SavedList | null, inv: Inventory): boolean =>
  saved !== null && !saved.quiet && saved.list !== inventoryHash(inv);
