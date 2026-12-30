import type { SetInfo } from '$lib/api';
import { fold, rank } from '$lib/fold';
import type { Lang } from '$lib/i18n/lang';
import type { CourseIndex, IndexedCourse } from '$lib/inventory';
import { PIECES } from '$lib/piece-info';
import { goodFirst, infoSlug, pieceTitle } from '$lib/pieces';
import { pieceLabel } from '$lib/scene/names';
import facts from '$lib/set-facts.json';

export const MAX_QUERY = 80;
/** Courses on a result page. The course list shows the others. */
export const COURSES_SHOWN = 12;

const ARTICLES = facts as Record<string, { articles?: string[] }>;

/** The query as a course code, or null when it cannot be one. */
export function asCode(query: string): string | null {
  const code = query.replace(/[\s-]/g, '').toUpperCase();
  return /^[A-Z0-9]{8,12}$/.test(code) ? code : null;
}

/**
 * The course a query leads to without a result page: a saved one, or a code
 * that no name looks like. Codes from the app have ten characters.
 */
export function courseAt(query: string, index: CourseIndex | null): string | null {
  const code = asCode(query);
  if (!code) return null;
  if (index?.courses.some((c) => c.code === code)) return code;
  const mixed = code.length === 10 && /\d/.test(code) && /[A-Z]/.test(code);
  return mixed && !/\s/.test(query.trim()) ? code : null;
}

interface Named<T> {
  names: string[];
  item: T;
}

function best<T>(all: Named<T>[], query: string): { rank: number; item: T }[] {
  return all
    .map(({ names, item }) => ({ rank: rank(names, query), item }))
    .filter((x): x is { rank: number; item: T } => x.rank !== null)
    .sort((a, b) => a.rank - b.rank);
}

const PIECE_NAMES = PIECES.map((info) => ({
  names: [
    ...new Set(
      (['en', 'de'] as const).flatMap((lang) => [
        pieceTitle(info, lang),
        ...info.parts.map((p) => pieceLabel(p, lang)),
        ...info.variants.map((v) => pieceLabel(v.kind, lang))
      ])
    )
  ].map(fold),
  item: info
}));

const courseNames = new WeakMap<CourseIndex, Named<IndexedCourse>[]>();

/** Names of the courses, good ones first. Prepared once per index. */
function namesOf(index: CourseIndex): Named<IndexedCourse>[] {
  let names = courseNames.get(index);
  if (!names) {
    names = goodFirst(index.courses).map((c) => ({
      names: [fold(c.title), fold(c.code)],
      item: c
    }));
    courseNames.set(index, names);
  }
  return names;
}

export type Kind = 'courses' | 'pieces' | 'sets';

export interface Found {
  courses: IndexedCourse[];
  /** All courses that match, of which `courses` are the first. */
  matching: number;
  pieces: { slug: string; name: string; kind: string | null }[];
  sets: string[];
  /** The kinds with a result, the one with the best match first. */
  order: Kind[];
}

/** Courses, pieces and sets whose English or German name has every word of the query. */
export function search(
  query: string,
  lang: Lang,
  index: CourseIndex | null,
  sets: SetInfo[]
): Found {
  const q = fold(query);
  const courses = index ? best(namesOf(index), q) : [];
  const pieces = best(PIECE_NAMES, q);
  const boxes = best(
    sets.map((s) => ({
      names: [...s.names.map((n) => fold(n.name)), ...(ARTICLES[s.id]?.articles ?? [])],
      item: s.id
    })),
    q
  );
  const found: Record<Kind, { rank: number }[]> = { pieces, sets: boxes, courses };
  return {
    courses: courses.slice(0, COURSES_SHOWN).map((c) => c.item),
    matching: courses.length,
    pieces: pieces.map(({ item }) => ({
      slug: infoSlug(item),
      name: pieceTitle(item, lang),
      kind: item.variants[0]?.kind ?? null
    })),
    sets: boxes.map((b) => b.item),
    order: (['pieces', 'sets', 'courses'] as const)
      .filter((k) => found[k].length > 0)
      .sort((a, b) => found[a][0].rank - found[b][0].rank)
  };
}
