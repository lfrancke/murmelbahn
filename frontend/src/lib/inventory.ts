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
}

export interface CourseIndex {
  version: number;
  courses: IndexedCourse[];
}

export interface CourseCheck {
  course: IndexedCourse;
  missing: [string, number][];
  missingTotal: number;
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

export function checkCourse(have: Parts, course: IndexedCourse): CourseCheck {
  const missing: [string, number][] = [];
  let missingTotal = 0;
  for (const [part, need] of Object.entries(course.parts)) {
    const short = need - (have[part] ?? 0);
    if (short > 0) {
      missing.push([part, short]);
      missingTotal += short;
    }
  }
  missing.sort((a, b) => b[1] - a[1]);
  return { course, missing, missingTotal };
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

/** For each set, how many more courses become buildable with one more of it. */
export function bestNextSets(
  inv: Inventory,
  setContents: Record<string, Parts>,
  index: CourseIndex,
  limit: number
): { id: string; gained: number }[] {
  const base = totalParts(inv, setContents);
  const now = index.courses.filter((c) => checkCourse(base, c).missingTotal === 0).length;
  const out: { id: string; gained: number }[] = [];
  for (const id of Object.keys(setContents)) {
    const have = { ...base };
    for (const [part, n] of Object.entries(setContents[id])) have[part] = (have[part] ?? 0) + n;
    const count = index.courses.filter((c) => checkCourse(have, c).missingTotal === 0).length;
    if (count > now) out.push({ id, gained: count - now });
  }
  return out.sort((a, b) => b.gained - a.gained).slice(0, limit);
}

/** Readable name of a part: "StraightSmall" becomes "Straight small". */
export function partLabel(part: string): string {
  const words = part
    .replace(/([a-z])([A-Z0-9])/g, '$1 $2')
    .replace(/([0-9])([A-Z])/g, '$1 $2')
    .toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}
