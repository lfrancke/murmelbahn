import type { SetInfo } from '$lib/api';
import { ownedCount, type GenerateParams } from '$lib/generator';
import {
  checkCourse,
  totalParts,
  type CourseIndex,
  type IndexedCourse,
  type Inventory,
  type Parts
} from '$lib/inventory';
import { pieceAt, pieceSlug } from '$lib/pieces';
import { pieceLabel } from '$lib/scene/names';
import FACTS from '$lib/set-facts.json';

/**
 * What Ravensburger's shops and manuals say about a set. A field that is
 * missing is not known. `pieces` is their count, which can differ from ours,
 * and `shop` is where the set was listed in December 2026.
 */
export interface SetFacts {
  articles?: string[];
  year?: number;
  shop?: 'germany' | 'abroad';
  pieces?: number;
  /** Number of the manual in Ravensburger's download area. */
  manual?: number;
}

export function setFacts(id: string): SetFacts {
  return (FACTS as Record<string, SetFacts>)[id] ?? {};
}

export const manualUrl = (manual: number) =>
  `https://product-files.ravensburger.cloud/manuals/${manual}.pdf`;

/** The set a newer or older edition belongs to: `action_looping_22412` is an `action_looping`. */
const family = (id: string) => id.replace(/_\d{5,8}$/, '');

/** Other editions of the same set, which have different contents. */
export function otherEditions(id: string, ids: string[]): string[] {
  return ids.filter((other) => other !== id && family(other) === family(id)).sort();
}

/** Name of the picture of a piece, or null for one without a picture. */
export function pieceKind(label: string): string | null {
  const info = pieceAt(pieceSlug(label));
  const own = info?.variants.find((v) => pieceSlug(pieceLabel(v.kind)) === pieceSlug(label));
  return (own ?? info?.variants[0])?.kind ?? null;
}

/** Other sets a piece may come in and still count as special. */
const FEW_SETS = 3;

/**
 * Pieces of a set without its marbles, those in the fewest other sets first.
 * Among equals, those with a picture come first. Editions of one set count once.
 */
export function rarestFirst(set: SetInfo, sets: SetInfo[]): { label: string; otherSets: number }[] {
  const labels = (s: SetInfo) =>
    new Set(
      Object.entries(s.content)
        .filter(([, n]) => n > 0)
        .map(([part]) => pieceLabel(part))
    );
  const families = new Map<string, Set<string>>();
  for (const s of sets) {
    if (family(s.id) === family(set.id)) continue;
    const all = families.get(family(s.id)) ?? new Set<string>();
    for (const label of labels(s)) all.add(label);
    families.set(family(s.id), all);
  }
  return [...labels(set)]
    .filter((label) => !label.startsWith('Marble '))
    .map((label) => ({
      label,
      otherSets: [...families.values()].filter((all) => all.has(label)).length
    }))
    .sort(
      (a, b) =>
        a.otherSets - b.otherSets ||
        Number(!pieceKind(a.label)) - Number(!pieceKind(b.label)) ||
        a.label.localeCompare(b.label)
    );
}

/** Pieces of a set that come in few other sets, rarest first. */
export const specialPieces = (set: SetInfo, sets: SetInfo[]) =>
  rarestFirst(set, sets).filter((p) => p.otherSets <= FEW_SETS);

/** How the marbles do in the simulation: 2 when all arrive, 1 when some do. */
export function arrival(c: IndexedCourse): 0 | 1 | 2 {
  if (!c.complete) return 0;
  return c.marbles && c.finishing === c.marbles ? 2 : 1;
}

/** Courses worth showing first: where marbles arrive, then named ones, then the largest. */
export function bestCourses(courses: IndexedCourse[], count: number): IndexedCourse[] {
  return [...courses]
    .sort(
      (a, b) =>
        arrival(b) - arrival(a) || Number(!!b.title) - Number(!!a.title) || b.pieces - a.pieces
    )
    .slice(0, count);
}

const buildable = (have: Parts, index: CourseIndex) =>
  index.courses.filter((c) => checkCourse(have, c).missingTotal === 0);

function added(more: IndexedCourse[], fewer: IndexedCourse[]): IndexedCourse[] {
  const before = new Set(fewer.map((c) => c.code));
  return more.filter((c) => !before.has(c.code));
}

export interface SetGains {
  /** Courses this set can build by itself. */
  alone: IndexedCourse[];
  /** What it adds to one Starter-Set. Null for the Starter-Set itself. */
  withStarter: { before: number; gained: IndexedCourse[] } | null;
}

export const STARTER = 'starter';

const known = new WeakMap<CourseIndex, Map<string, SetGains>>();

/** What a set can build, worked out once per set and course index. */
export function setGains(id: string, contents: Record<string, Parts>, index: CourseIndex) {
  let bySet = known.get(index);
  if (!bySet) known.set(index, (bySet = new Map()));
  let gains = bySet.get(id);
  if (!gains) {
    const starter = contents[STARTER];
    let withStarter: SetGains['withStarter'] = null;
    if (starter && id !== STARTER) {
      const before = buildable(starter, index);
      const both = { version: 1, sets: { [STARTER]: 1, [id]: 1 }, corrections: {} };
      const after = buildable(totalParts(both, contents), index);
      withStarter = { before: before.length, gained: added(after, before) };
    }
    gains = { alone: buildable(contents[id] ?? {}, index), withStarter };
    bySet.set(id, gains);
  }
  return gains;
}

/** What a set means to somebody who counted their boxes. */
export interface OwnGains {
  /** Courses that need this set when it is owned, or that it would add. */
  courses: IndexedCourse[];
  /** Pieces from all other boxes. */
  others: Parts;
}

export function ownGains(
  id: string,
  inv: Inventory,
  contents: Record<string, Parts>,
  index: CourseIndex
): OwnGains {
  const { [id]: count = 0, ...rest } = inv.sets;
  const others = totalParts({ ...inv, sets: rest }, contents);
  const all = totalParts({ ...inv, sets: { ...rest, [id]: Math.max(1, count) } }, contents);
  return { courses: added(buildable(all, index), buildable(others, index)), others };
}

/** The inventory with another count of one set. */
export function withCount(inv: Inventory, id: string, count: number): Inventory {
  const sets = { ...inv.sets };
  if (count > 0) sets[id] = count;
  else delete sets[id];
  return { ...inv, sets };
}

const START = ['Starter', 'DomeStarter', 'KstStarter'];
const FINISH = ['GoalBasin', 'GoalRail', 'FinishArena', 'KstFinish'];

/** Pieces the generator finds no course for with only a Starter-Set around them. */
const TOO_HARD = ['Volcano', 'Flip'];

/**
 * What to generate a course from: the set alone when it has a plate, a start
 * and a finish, otherwise with a Starter-Set and the first of its pieces that
 * the generator can place, so the course shows what the set adds. Null when
 * there is no such piece.
 */
export function generateWith(
  set: SetInfo,
  starter: Parts,
  pieces: string[],
  placeable: { kind: string; parts: string[] }[]
): (Pick<GenerateParams, 'required' | 'size'> & { sets: Record<string, number> }) | null {
  const has = (part: string) => (set.content[part] ?? 0) > 0;
  if (has('BaseLayer') && START.some(has) && FINISH.some(has)) {
    return { sets: { [set.id]: 1 }, required: [], size: 'medium' };
  }
  const both = { ...starter };
  for (const [part, n] of Object.entries(set.content)) both[part] = (both[part] ?? 0) + n;
  const usable = placeable.filter(
    (p) => !TOO_HARD.includes(p.kind) && ownedCount(both, p.parts) > 0
  );
  const own = pieces
    .map((label) => usable.find((p) => p.parts.some((q) => has(q) && pieceLabel(q) === label)))
    .find((p) => p !== undefined);
  return own ? { sets: { [STARTER]: 1, [set.id]: 1 }, required: [own.kind], size: 'small' } : null;
}
