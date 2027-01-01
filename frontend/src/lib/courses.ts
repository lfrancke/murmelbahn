import { collectionById } from '$lib/collections';
import { t } from '$lib/i18n/messages';
import type { Lang } from '$lib/i18n/lang';
import { fold, rank } from '$lib/fold';
import { checkCourse, type IndexedCourse, type Parts } from '$lib/inventory';
import { goodFirst, pieceSlug } from '$lib/pieces';
import { pieceLabel } from '$lib/scene/names';
import { courseReason, courseResult, type Result } from '$lib/scene/route';

/** Filters of the course list, as kept in the address. */
export interface CourseFilter {
  q: string;
  min: number | null;
  max: number | null;
  plates: number | null;
  /** Id of a collection the course has to be in, or empty. */
  collection: string;
  /** Slugs of pieces the course has to use, all of them, see `pieceSlug`. */
  pieces: string[];
  complete: boolean;
  /** Courses that do not run to the end because of the course itself or of the simulation. */
  why: 'any' | 'course' | 'model';
  pro: 'any' | 'yes' | 'no';
  power: 'any' | 'yes' | 'no';
  skytrax: 'any' | 'yes' | 'no';
  /** `missing` needs the visitor's boxes, see `filterInBrowser`. */
  sort: 'good' | 'pieces' | 'newest' | 'title' | 'height' | 'missing';
  /** Buildable with the visitor's boxes, or a few pieces short. */
  mine: '' | 'buildable' | 'almost';
  /** Only the visitor's favourites. */
  fav: boolean;
  page: number;
}

/** The address parameters `parseFilter` reads. */
export const FILTER_PARAMS = [
  'q',
  'min',
  'max',
  'plates',
  'collection',
  'piece',
  'complete',
  'why',
  'pro',
  'power',
  'skytrax',
  'sort',
  'page'
];

export const PAGE_SIZE = 60;
/** Pieces a course may be short to count as almost buildable. */
export const ALMOST = 3;
const MAX_PIECES = 12;
const SORTS = ['pieces', 'newest', 'title', 'height', 'missing'] as const;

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
  const sort = SORTS.find((s) => s === params.get('sort'));
  const mine = params.get('mine');
  return {
    q: (params.get('q') ?? '').slice(0, 80),
    min: int(params.get('min')),
    max: int(params.get('max')),
    plates: int(params.get('plates')),
    collection: collectionById(params.get('collection') ?? '')?.id ?? '',
    pieces: [
      ...new Set(
        (params.get('piece') ?? '')
          .split(',')
          .map((slug) => slug.trim().slice(0, 80))
          .filter(Boolean)
      )
    ].slice(0, MAX_PIECES),
    complete: params.get('complete') === '1',
    why:
      params.get('why') === 'course' || params.get('why') === 'model'
        ? (params.get('why') as 'course' | 'model')
        : 'any',
    pro: triState(params.get('pro')),
    power: triState(params.get('power')),
    skytrax: triState(params.get('skytrax')),
    sort: sort ?? 'good',
    mine: mine === 'buildable' || mine === 'almost' ? mine : '',
    fav: params.get('fav') === '1',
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
  if (f.collection) p.set('collection', f.collection);
  if (f.pieces.length) p.set('piece', f.pieces.join(','));
  if (f.complete) p.set('complete', '1');
  if (f.why !== 'any') p.set('why', f.why);
  if (f.pro !== 'any') p.set('pro', f.pro);
  if (f.power !== 'any') p.set('power', f.power);
  if (f.skytrax !== 'any') p.set('skytrax', f.skytrax);
  if (f.sort !== 'good') p.set('sort', f.sort);
  if (f.mine) p.set('mine', f.mine);
  if (f.fav) p.set('fav', '1');
  if (page > 1) p.set('page', String(page));
  // Commas are allowed in a query and keep the address readable.
  const s = p.toString().replaceAll('%2C', ',');
  return s ? `?${s}` : '';
}

const slugs = new Map<string, string>();
function partSlug(part: string): string {
  let slug = slugs.get(part);
  if (slug === undefined) slugs.set(part, (slug = pieceSlug(pieceLabel(part))));
  return slug;
}

function usesPieces(c: IndexedCourse, wanted: string[]): boolean {
  if (wanted.length === 0) return true;
  const used = new Set<string>();
  for (const [part, n] of Object.entries(c.parts)) if (n > 0) used.add(partSlug(part));
  return wanted.every((slug) => used.has(slug));
}

/** Parts that came with the PRO line, some of them in other boxes as well by now. */
const PRO_PARTS = [
  'Balcony',
  'Carousel',
  'DoubleBalcony',
  'Helix',
  'Mixer',
  'Splitter',
  'StackerTowerClosed',
  'StackerTowerOpened',
  'Turntable',
  'WallLarge',
  'WallMedium',
  'WallSmall'
];

const needsPro = (c: IndexedCourse) => PRO_PARTS.some((part) => (c.parts[part] ?? 0) > 0);

export type CourseLine = 'pro' | 'power' | 'skytrax';

/** Product lines beyond the basic one whose pieces a course needs. */
export function linesOf(c: IndexedCourse): CourseLine[] {
  const lines: CourseLine[] = [];
  if (needsPro(c)) lines.push('pro');
  if (c.power) lines.push('power');
  if (c.skytrax) lines.push('skytrax');
  return lines;
}

const names = new WeakMap<IndexedCourse, string[]>();
/** What a search finds a course by. */
function namesOf(c: IndexedCourse): string[] {
  let own = names.get(c);
  if (!own) names.set(c, (own = [fold(c.title), fold(c.code)]));
  return own;
}

/**
 * Courses matching a filter, sorted; paging is left to the caller. What needs
 * the visitor's boxes or favourites is left to `filterInBrowser`.
 */
export function filterCourses(courses: IndexedCourse[], f: CourseFilter): IndexedCourse[] {
  const q = fold(f.q);
  const collection = f.collection ? new Set(collectionById(f.collection)?.courses) : null;
  const matches = (wanted: 'any' | 'yes' | 'no', has: boolean | undefined) =>
    wanted === 'any' || (wanted === 'yes') === !!has;
  const out = courses.filter(
    (c) =>
      (!q || rank(namesOf(c), q) !== null) &&
      (f.min === null || c.pieces >= f.min) &&
      (f.max === null || c.pieces <= f.max) &&
      (f.plates === null || (c.plates ?? 0) <= f.plates) &&
      (!collection || collection.has(c.code)) &&
      usesPieces(c, f.pieces) &&
      (!f.complete || c.complete === true) &&
      (f.why === 'any' || c.verdict?.blame === f.why) &&
      matches(f.pro, needsPro(c)) &&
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
    // For `missing` the visitor's boxes decide first, see `filterInBrowser`.
    case 'good':
    case 'missing':
      return goodFirst(out);
    default:
      return out.sort((a, b) => b.pieces - a.pieces || byTitle(a, b));
  }
}

/** Whether a filter needs what only the visitor's browser knows. */
export function needsBrowser(f: CourseFilter): boolean {
  return f.mine !== '' || f.fav || f.sort === 'missing';
}

/** Applies the whole filter with the visitor's own pieces and favourites. Null counts as no boxes. */
export function filterInBrowser(
  courses: IndexedCourse[],
  f: CourseFilter,
  have: Parts | null,
  favourites: ReadonlySet<string>
): IndexedCourse[] {
  let out = filterCourses(courses, f);
  if (f.fav) out = out.filter((c) => favourites.has(c.code));
  if (!have || (f.mine === '' && f.sort !== 'missing')) return out;
  const short = new Map(out.map((c) => [c, checkCourse(have, c).missingTotal]));
  if (f.mine) {
    const limit = f.mine === 'almost' ? ALMOST : 0;
    out = out.filter((c) => short.get(c)! <= limit);
  }
  // Sorting is stable, so of equally short courses the good ones stay first.
  if (f.sort === 'missing') out.sort((a, b) => short.get(a)! - short.get(b)!);
  return out;
}

/** A few words for a card on how a course does in the simulation. */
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
    lang,
    true
  );
  if (verdict) return verdict;
  const own = courseReason(c.verdict, lang);
  if (own) return { text: own, result: 'none' };
  if (c.verdict?.kind)
    return { text: m.simStopsAt(pieceLabel(c.verdict.kind, lang)), result: 'none' };
  return { text: m.simNot, result: 'none' };
}
