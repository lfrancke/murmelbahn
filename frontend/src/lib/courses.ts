import { t } from '$lib/i18n/messages';
import type { Lang } from '$lib/i18n/lang';
import type { IndexedCourse } from '$lib/inventory';
import { pieceSlug } from '$lib/pieces';
import { pieceLabel } from '$lib/scene/names';
import { courseReason, courseResult, type Result } from '$lib/scene/route';

/** Filters of the course list, as kept in the address. */
export interface CourseFilter {
  q: string;
  min: number | null;
  max: number | null;
  plates: number | null;
  /** Piece slug, see `pieceSlug`. */
  piece: string;
  complete: boolean;
  /** Courses that do not run to the end because of the course itself or of the simulation. */
  why: 'any' | 'course' | 'model';
  power: 'any' | 'yes' | 'no';
  skytrax: 'any' | 'yes' | 'no';
  sort: 'pieces' | 'newest' | 'title' | 'height';
  page: number;
}

/** The address parameters `parseFilter` reads. */
export const FILTER_PARAMS = [
  'q',
  'min',
  'max',
  'plates',
  'piece',
  'complete',
  'why',
  'power',
  'skytrax',
  'sort',
  'page'
];

export const PAGE_SIZE = 60;

const int = (v: string | null) => {
  if (v === null || v.trim() === '') return null;
  const n = Math.trunc(Number(v));
  return Number.isFinite(n) && n >= 0 ? n : null;
};

/**
 * A whole number from a number input, or null when it is empty. Svelte binds
 * such an input as a number, and as null or undefined once it is emptied.
 */
export function countOf(v: string | number | null | undefined): number | null {
  return int(v === null || v === undefined ? null : String(v));
}

const triState = (v: string | null): 'any' | 'yes' | 'no' =>
  v === 'yes' || v === 'no' ? v : 'any';

export function parseFilter(params: URLSearchParams): CourseFilter {
  const sort = params.get('sort');
  return {
    q: (params.get('q') ?? '').slice(0, 80),
    min: int(params.get('min')),
    max: int(params.get('max')),
    plates: int(params.get('plates')),
    piece: (params.get('piece') ?? '').slice(0, 80),
    complete: params.get('complete') === '1',
    why:
      params.get('why') === 'course' || params.get('why') === 'model'
        ? (params.get('why') as 'course' | 'model')
        : 'any',
    power: triState(params.get('power')),
    skytrax: triState(params.get('skytrax')),
    sort: sort === 'newest' || sort === 'title' || sort === 'height' ? sort : 'pieces',
    page: Math.max(1, int(params.get('page')) ?? 1)
  };
}

/** Query string for a filter, leaving out defaults so addresses stay short. */
export function filterQuery(f: CourseFilter, page = f.page): string {
  const p = new URLSearchParams();
  if (f.q) p.set('q', f.q);
  if (f.min !== null) p.set('min', String(f.min));
  if (f.max !== null) p.set('max', String(f.max));
  if (f.plates !== null) p.set('plates', String(f.plates));
  if (f.piece) p.set('piece', f.piece);
  if (f.complete) p.set('complete', '1');
  if (f.why !== 'any') p.set('why', f.why);
  if (f.power !== 'any') p.set('power', f.power);
  if (f.skytrax !== 'any') p.set('skytrax', f.skytrax);
  if (f.sort !== 'pieces') p.set('sort', f.sort);
  if (page > 1) p.set('page', String(page));
  const s = p.toString();
  return s ? `?${s}` : '';
}

function usesPiece(c: IndexedCourse, slug: string): boolean {
  return Object.entries(c.parts).some(([part, n]) => n > 0 && pieceSlug(pieceLabel(part)) === slug);
}

/** Courses matching a filter, sorted; paging is left to the caller. */
export function filterCourses(courses: IndexedCourse[], f: CourseFilter): IndexedCourse[] {
  const q = f.q.trim().toLowerCase();
  const matches = (wanted: 'any' | 'yes' | 'no', has: boolean | undefined) =>
    wanted === 'any' || (wanted === 'yes') === !!has;
  const out = courses.filter(
    (c) =>
      (!q || c.title.toLowerCase().includes(q) || c.code.toLowerCase().includes(q)) &&
      (f.min === null || c.pieces >= f.min) &&
      (f.max === null || c.pieces <= f.max) &&
      (f.plates === null || (c.plates ?? 0) <= f.plates) &&
      (!f.piece || usesPiece(c, f.piece)) &&
      (!f.complete || c.complete === true) &&
      (f.why === 'any' || c.verdict?.blame === f.why) &&
      matches(f.power, c.power) &&
      matches(f.skytrax, c.skytrax)
  );
  const byTitle = (a: IndexedCourse, b: IndexedCourse) =>
    (a.title || a.code).localeCompare(b.title || b.code);
  switch (f.sort) {
    case 'title':
      return out.sort(byTitle);
    case 'newest':
      return out.sort(
        (a, b) => (b.added ?? '').localeCompare(a.added ?? '') || b.pieces - a.pieces
      );
    case 'height':
      return out.sort((a, b) => (b.height ?? 0) - (a.height ?? 0) || b.pieces - a.pieces);
    default:
      return out.sort((a, b) => b.pieces - a.pieces || byTitle(a, b));
  }
}

/** One line on how a course does in the simulation, as on its own page. */
export function simulationLabel(
  c: IndexedCourse,
  lang: Lang = 'en'
): { text: string; result: Result } | null {
  const m = t(lang).courses;
  if (c.marbles === undefined) return null;
  const verdict = courseResult(
    {
      total: c.marbles,
      finished: c.finishing ?? 0,
      done: c.done,
      complete: c.complete === true
    },
    lang
  );
  if (verdict) return verdict;
  const own = courseReason(c.verdict, lang);
  if (own) return { text: own, result: 'none' };
  if (c.verdict?.kind)
    return { text: m.simStopsAt(pieceLabel(c.verdict.kind, lang)), result: 'none' };
  return { text: m.simNot, result: 'none' };
}
