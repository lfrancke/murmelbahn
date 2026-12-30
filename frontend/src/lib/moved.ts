/**
 * Boxes, favourites and building progress live in the browser, which keeps
 * them per address. A page at a former address passes them on in the URL's
 * fragment, which never reaches a server.
 */
export const MOVED_KEYS = [
  'murmelbahn.inventory',
  'mb_inventory',
  'murmelbahn.favourites',
  'murmelbahn.build',
  'murmelbahn.saved'
];

const PART = 'moved=';

/** Splits what was passed on from the rest of a fragment. */
export function splitMoved(hash: string): { moved: string | null; rest: string } {
  const parts = hash.replace(/^#/, '').split('&');
  const moved = parts.find((p) => p.startsWith(PART));
  const rest = parts.filter((p) => p && p !== moved).join('&');
  return { moved: moved?.slice(PART.length) ?? null, rest: rest && `#${rest}` };
}

/**
 * Stores what was passed on. Anyone can write such a link, so it only fills
 * what is empty and never replaces anything.
 */
export function storeMoved(moved: string, storage: Pick<Storage, 'getItem' | 'setItem'>) {
  try {
    const values = JSON.parse(decodeURIComponent(moved));
    for (const key of MOVED_KEYS) {
      const value = values?.[key];
      if (typeof value === 'string' && storage.getItem(key) === null) storage.setItem(key, value);
    }
  } catch {
    // Damaged link or blocked storage: the page works without it.
  }
}
