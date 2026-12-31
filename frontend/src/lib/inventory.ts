import { setCategory } from '$lib/sets';
import type { Lang } from '$lib/i18n/lang';
import { pieceLabel } from '$lib/scene/names';
import type { Verdict } from '$lib/scene/types';
// A person's GraviTrax parts, kept in the browser. Inventories are sets with
// a quantity plus corrections per part (lost or extra pieces), stored as a
// delta against the sets so a fix to a set's contents reaches everyone.

export const INVENTORY_VERSION = 1;
export const STORAGE_KEY = 'murmelbahn.inventory';
/** Key of the earlier format: a plain map of set id to count. */
const LEGACY_KEY = 'mb_inventory';

export type Parts = Record<string, number>;

export interface Inventory {
  version: number;
  sets: Record<string, number>;
  /** Added (positive) or missing (negative) pieces on top of the sets. */
  corrections: Parts;
}

export interface IndexedCourse {
  code: string;
  title: string;
  pieces: number;
  parts: Parts;
  /** Pieces this site has no part for, which no box can supply. */
  unknown?: number;
  /** Facts for the course list; absent in older index versions. */
  format?: string;
  /** Day the course was stored, `YYYY-MM-DD`. */
  added?: string | null;
  plates?: number;
  layers?: number;
  /** Highest point of any piece, in small stackers. */
  height?: number;
  starts?: number;
  marbles?: number;
  /** Marbles that reach a finish in the simulation. */
  finishing?: number;
  /** Marbles that finish, set others free, or stay where the course ends. */
  done?: number;
  /** A marble reaches a finish or comes to rest where the course ends. */
  complete?: boolean;
  power?: boolean;
  skytrax?: boolean;
  /** Why the course does not run to the end in the simulation. */
  verdict?: Verdict;
}

export interface CourseIndex {
  version: number;
  courses: IndexedCourse[];
}

export interface CourseCheck {
  course: IndexedCourse;
  missing: [string, number][];
  missingTotal: number;
  /** Missing part, the part standing in for it, and how many were replaced. */
  swaps: [string, string, number][];
}

export function emptyInventory(): Inventory {
  return { version: INVENTORY_VERSION, sets: {}, corrections: {} };
}

function cleanCounts(value: unknown): Record<string, number> {
  const out: Record<string, number> = {};
  if (!value || typeof value !== 'object') return out;
  for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
    const n = Math.trunc(Number(v));
    if (Number.isFinite(n) && n !== 0) out[k] = n;
  }
  return out;
}

/** Reads an inventory from any format this site has written. */
export function parseInventory(raw: unknown): Inventory {
  if (!raw || typeof raw !== 'object') return emptyInventory();
  const o = raw as Record<string, unknown>;
  if (typeof o.version === 'number') {
    const sets = Object.fromEntries(Object.entries(cleanCounts(o.sets)).filter(([, n]) => n > 0));
    return { version: INVENTORY_VERSION, sets, corrections: cleanCounts(o.corrections) };
  }
  // The earlier format stored only set counts.
  const sets = Object.fromEntries(Object.entries(cleanCounts(o)).filter(([, n]) => n > 0));
  return { version: INVENTORY_VERSION, sets, corrections: {} };
}

export function loadInventory(): Inventory {
  try {
    const current = localStorage.getItem(STORAGE_KEY);
    if (current) return parseInventory(JSON.parse(current));
    const legacy = localStorage.getItem(LEGACY_KEY);
    if (legacy) return parseInventory(JSON.parse(legacy));
  } catch {
    // Storage blocked or corrupt: start empty.
  }
  return emptyInventory();
}

export function saveInventory(inv: Inventory) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(inv));
  } catch {
    // Storage blocked: the inventory lives only in this tab.
  }
}

/** All pieces an inventory has, per part. */
export function totalParts(inv: Inventory, setContents: Record<string, Parts>): Parts {
  const out: Parts = {};
  for (const [id, count] of Object.entries(inv.sets)) {
    for (const [part, n] of Object.entries(setContents[id] ?? {})) {
      out[part] = (out[part] ?? 0) + n * count;
    }
  }
  for (const [part, n] of Object.entries(inv.corrections)) {
    out[part] = Math.max(0, (out[part] ?? 0) + n);
  }
  return out;
}

/**
 * Stand-ins for a missing part, tried in order: the part that can replace it
 * and how many of that part one missing piece takes. Only swaps that always
 * work are listed. Towers and basic tiles are not, since the marble's way
 * through them differs.
 */
export const SUBSTITUTES: Record<string, [string, number][]> = {
  Stacker: [
    ['LightStacker', 1],
    ['StackerSmall', 2],
    ['LightStackerSmall', 2]
  ],
  LightStacker: [
    ['Stacker', 1],
    ['LightStackerSmall', 2],
    ['StackerSmall', 2]
  ],
  StackerSmall: [['LightStackerSmall', 1]],
  LightStackerSmall: [['StackerSmall', 1]]
};

/** Stands for the pieces of a course that this site does not know. */
export const UNKNOWN_PART = 'Unknown';

export interface NextSet {
  id: string;
  /** Courses that become buildable. */
  gained: number;
  pieces: number;
}

/** Every starter set but the smallest has more pieces than this, most other boxes fewer. */
const LARGE_BOX = 100;

export function checkCourse(have: Parts, course: IndexedCourse): CourseCheck {
  const spare: Parts = { ...have };
  const short: Parts = {};
  for (const [part, need] of Object.entries(course.parts)) {
    const left = (spare[part] ?? 0) - need;
    spare[part] = Math.max(0, left);
    if (left < 0) short[part] = -left;
  }
  const swaps: [string, string, number][] = [];
  // Small stackers go to small gaps first, where one is enough instead of two.
  const gaps = Object.entries(short).sort(
    ([a], [b]) => Number(b.endsWith('StackerSmall')) - Number(a.endsWith('StackerSmall'))
  );
  for (const [part, missing] of gaps) {
    let open = missing;
    for (const [sub, per] of SUBSTITUTES[part] ?? []) {
      const usable = Math.min(open, Math.floor((spare[sub] ?? 0) / per));
      if (usable > 0) {
        spare[sub] -= usable * per;
        open -= usable;
        swaps.push([part, sub, usable]);
      }
    }
    short[part] = open;
  }
  if (course.unknown) short[UNKNOWN_PART] = course.unknown;
  const missing = Object.entries(short)
    .filter(([, n]) => n > 0)
    .sort((a, b) => b[1] - a[1]);
  const missingTotal = missing.reduce((sum, [, n]) => sum + n, 0);
  return { course, missing, missingTotal, swaps };
}

/** Courses buildable now, and those missing at most `maxMissing` pieces. */
export function checkAll(have: Parts, index: CourseIndex, maxMissing: number) {
  const buildable: CourseCheck[] = [];
  const almost: CourseCheck[] = [];
  for (const course of index.courses) {
    const c = checkCourse(have, course);
    if (c.missingTotal === 0) buildable.push(c);
    else if (c.missingTotal <= maxMissing) almost.push(c);
  }
  buildable.sort((a, b) => b.course.pieces - a.course.pieces);
  almost.sort((a, b) => a.missingTotal - b.missingTotal || b.course.pieces - a.course.pieces);
  return { buildable, almost };
}

/**
 * For each set, how many more courses become buildable with one more of it.
 * Large boxes nearly always win on that, so they are listed apart from small ones.
 */
export function bestNextSets(
  inv: Inventory,
  setContents: Record<string, Parts>,
  index: CourseIndex,
  limit: number
): { small: NextSet[]; large: NextSet[] } {
  const base = totalParts(inv, setContents);
  const now = index.courses.filter((c) => checkCourse(base, c).missingTotal === 0).length;
  const out: NextSet[] = [];
  for (const id of Object.keys(setContents)) {
    // Each one is only in the shops for a few weeks.
    if (setCategory(id) === 'Advent calendars') continue;
    const have = { ...base };
    for (const [part, n] of Object.entries(setContents[id])) have[part] = (have[part] ?? 0) + n;
    const count = index.courses.filter((c) => checkCourse(have, c).missingTotal === 0).length;
    if (count > now) {
      const pieces = Object.values(setContents[id]).reduce((sum, n) => sum + n, 0);
      out.push({ id, gained: count - now, pieces });
    }
  }
  out.sort((a, b) => b.gained - a.gained || a.pieces - b.pieces);
  return {
    small: out.filter((s) => s.pieces < LARGE_BOX).slice(0, limit),
    large: out.filter((s) => s.pieces >= LARGE_BOX).slice(0, limit)
  };
}

/** Product name of a part. */
export function partLabel(part: string, lang: Lang = 'en'): string {
  return pieceLabel(part, lang);
}
