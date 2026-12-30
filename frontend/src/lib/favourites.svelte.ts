import { SvelteSet } from 'svelte/reactivity';

/** Courses marked as favourites, by code. They are kept only in this browser. */
export const FAVOURITES_KEY = 'murmelbahn.favourites';
const VERSION = 1;
/** Enough for anyone, and it keeps a damaged entry from filling the page. */
const MAX = 1000;
const CODE = /^[A-Z0-9]{4,16}$/;

/** Reads what is stored, newest first, dropping anything that is not a code. */
export function parseFavourites(raw: string | null): string[] {
  try {
    const value = JSON.parse(raw ?? 'null') as { codes?: unknown } | null;
    if (!Array.isArray(value?.codes)) return [];
    const codes = value.codes.filter((c): c is string => typeof c === 'string' && CODE.test(c));
    return codes.filter((c, n) => codes.indexOf(c) === n).slice(0, MAX);
  } catch {
    return [];
  }
}

class Favourites {
  readonly codes = new SvelteSet<string>();
  /** The browser refuses to store anything, so marks last only until the page is left. */
  blocked = $state(false);
  /** Whether the stored favourites are read yet. Never true on the server. */
  ready = $state(false);

  /** Reads the stored favourites and follows changes made in other tabs. */
  start(): () => void {
    this.#read();
    this.ready = true;
    const changed = (e: StorageEvent) => {
      if (e.key === FAVOURITES_KEY || e.key === null) this.#read();
    };
    window.addEventListener('storage', changed);
    return () => window.removeEventListener('storage', changed);
  }

  toggle(code: string) {
    const add = !this.codes.has(code);
    // Another tab may have written since.
    this.#read();
    const rest = [...this.codes].filter((c) => c !== code);
    const next = add ? [code, ...rest].slice(0, MAX) : rest;
    this.#set(next);
    try {
      localStorage.setItem(FAVOURITES_KEY, JSON.stringify({ version: VERSION, codes: next }));
      this.blocked = false;
    } catch {
      this.blocked = true;
    }
  }

  #set(codes: string[]) {
    this.codes.clear();
    for (const c of codes) this.codes.add(c);
  }

  #read() {
    // What could not be stored is only here.
    if (this.blocked) return;
    try {
      this.#set(parseFavourites(localStorage.getItem(FAVOURITES_KEY)));
    } catch {
      this.blocked = true;
    }
  }
}

export const favourites = new Favourites();
