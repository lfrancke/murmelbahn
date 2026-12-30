import type { CourseIndex, IndexedCourse } from '$lib/inventory';
import { PIECES, type PieceGroup, type PieceInfo } from '$lib/piece-info';
import { localPieceName, pieceLabel } from '$lib/scene/names';
import type { Lang } from '$lib/i18n/lang';

/**
 * Address of a piece page. Pieces are addressed by product name, so
 * variants that share a name (and tile kinds and physical parts that share
 * one) lead to the same page.
 */
export function pieceSlug(label: string): string {
  return label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
}

/** Names that lead to a piece's page besides those of its parts and kinds. */
const ALSO: Record<string, string> = {
  'zipline-end': 'zipline',
  'skytrax-connector': 'connector'
};

/** Address part of a piece's own page. */
export function infoSlug(info: PieceInfo): string {
  return pieceSlug(info.title?.[0] ?? pieceLabel(info.parts[0]));
}

const BY_SLUG = new Map<string, PieceInfo>();
for (const info of PIECES) BY_SLUG.set(infoSlug(info), info);
for (const info of PIECES) {
  const names = [...info.parts, ...info.variants.map((v) => v.kind)].map((k) => pieceLabel(k));
  for (const name of names) if (!BY_SLUG.has(pieceSlug(name))) BY_SLUG.set(pieceSlug(name), info);
}
for (const [slug, own] of Object.entries(ALSO)) {
  const info = BY_SLUG.get(own);
  if (info) BY_SLUG.set(slug, info);
}

/** The piece a name in an address means, whatever variant or part it names. */
export function pieceAt(slug: string): PieceInfo | null {
  return BY_SLUG.get(slug) ?? null;
}

/** Path of the page about a piece, given a product name. Null without one, as for marbles. */
export function piecePath(label: string): string | null {
  const info = pieceAt(pieceSlug(label));
  return info ? `/pieces/${infoSlug(info)}` : null;
}

/** Name of a piece's page. German only where the name is confirmed. */
export function pieceTitle(info: PieceInfo, lang: Lang): string {
  if (info.title) return info.title[lang === 'de' ? 1 : 0];
  const label = pieceLabel(info.parts[0]);
  const local = localPieceName(label, lang);
  if (local !== label || info.variants.length !== 1) return local;
  // The tile often has a German name where its part has none.
  const kind = pieceLabel(info.variants[0].kind);
  const localKind = localPieceName(kind, lang);
  return localKind !== kind ? localKind : local;
}

/** The name `/courses?piece=` filters by. */
export function filterSlug(info: PieceInfo): string {
  return pieceSlug(pieceLabel(info.parts[0]));
}

export interface PieceSummary {
  label: string;
  slug: string;
  courses: number;
  pieces: number;
}

/** A piece in the dialog for choosing pieces. */
export interface PickablePiece {
  slug: string;
  label: string;
  group: PieceGroup;
  /** Name of its picture, if it has one. */
  kind: string | null;
  /** What a search finds it by, in lower case. */
  words: string;
  /** A second line, such as how many there are. */
  note?: string;
  /** Shown, but not to be chosen. */
  off?: boolean;
}

/** A piece to choose courses by. */
export interface PieceChoice extends PickablePiece {
  courses: number;
}

const BY_KIND = new Map(PIECES.flatMap((info) => info.variants.map((v) => [v.kind, { info, v }])));

/**
 * Tiles by kind, to choose from. Kinds that share a product name also get what
 * sets them apart, so that no two read the same.
 */
export function tileChoices(kinds: string[], lang: Lang): PickablePiece[] {
  const names = kinds.map((k) => pieceLabel(k, lang));
  return kinds
    .map((kind, i) => {
      const found = BY_KIND.get(kind);
      const info = found?.info ?? pieceAt(pieceSlug(pieceLabel(kind)));
      const apart =
        names.filter((n) => n === names[i]).length > 1 && found?.v.name?.[lang === 'de' ? 1 : 0];
      const label = apart ? `${names[i]} (${apart})` : names[i];
      return {
        slug: kind,
        label,
        group: info?.group ?? 'other',
        kind: found ? kind : (info?.variants[0]?.kind ?? null),
        words: `${label} ${pieceLabel(kind)} ${info ? pieceTitle(info, lang) : ''}`.toLowerCase()
      };
    })
    .sort((a, b) => a.label.localeCompare(b.label, lang));
}

/** Every piece the courses use, named and sorted for the visitor. */
export function pieceChoices(index: CourseIndex, lang: Lang): PieceChoice[] {
  return piecesInIndex(index)
    .map((p) => {
      const info = pieceAt(p.slug);
      const variant =
        info?.variants.find((v) => pieceSlug(pieceLabel(v.kind)) === p.slug) ?? info?.variants[0];
      const label = localPieceName(p.label, lang);
      return {
        slug: p.slug,
        label,
        group: info?.group ?? 'other',
        kind: variant?.kind ?? null,
        courses: p.courses,
        // People search for the name on the box as well as for ours.
        words: `${label} ${p.label} ${info ? pieceTitle(info, lang) : ''}`.toLowerCase()
      };
    })
    .sort((a, b) => a.label.localeCompare(b.label, lang));
}

const summaries = new WeakMap<CourseIndex, PieceSummary[]>();

/** Every piece in the index, with how many courses use it. Counted once per index. */
export function piecesInIndex(index: CourseIndex): PieceSummary[] {
  let pieces = summaries.get(index);
  if (!pieces) summaries.set(index, (pieces = countPieces(index)));
  return pieces;
}

function countPieces(index: CourseIndex): PieceSummary[] {
  const by = new Map<string, PieceSummary>();
  for (const c of index.courses) {
    const seen = new Set<string>();
    for (const [part, n] of Object.entries(c.parts)) {
      if (n <= 0) continue;
      const label = pieceLabel(part);
      const entry = by.get(label) ?? { label, slug: pieceSlug(label), courses: 0, pieces: 0 };
      entry.pieces += n;
      if (!seen.has(label)) entry.courses += 1;
      seen.add(label);
      by.set(label, entry);
    }
  }
  return [...by.values()].sort((a, b) => b.courses - a.courses || a.label.localeCompare(b.label));
}

/** Size most people can build in an evening, for sorting. */
const HANDY: [number, number] = [40, 180];

const isHandy = (c: IndexedCourse) => c.pieces >= HANDY[0] && c.pieces <= HANDY[1];

/**
 * Courses using a part: those where marbles get to the end first, then those
 * of a size one can build, then the ones using the most of it.
 */
export function coursesWithPart(courses: IndexedCourse[], part: string): IndexedCourse[] {
  return courses
    .filter((c) => (c.parts[part] ?? 0) > 0)
    .sort(
      (a, b) =>
        Number(!!b.complete) - Number(!!a.complete) ||
        Number(isHandy(b)) - Number(isHandy(a)) ||
        b.parts[part] - a.parts[part] ||
        a.pieces - b.pieces
    );
}

/** Titles that programs give their courses, such as "gravitrax-gen-h12". */
const MACHINE_NAME = /^\w*-?gen-/i;

/**
 * Named courses of a size one can build, where marbles get to the end, come
 * first: those where every marble arrives, then those with the most kinds of
 * pieces. Named courses that run follow, then named ones, then the rest, each
 * largest first.
 */
export function goodFirst(courses: IndexedCourse[]): IndexedCourse[] {
  const rank = (c: IndexedCourse) => {
    if (!c.title || MACHINE_NAME.test(c.title)) return 3;
    if (!c.complete) return 2;
    return isHandy(c) ? 0 : 1;
  };
  return courses
    .map((c) => ({
      c,
      rank: rank(c),
      all: Number(!!c.marbles && c.finishing === c.marbles),
      kinds: Object.values(c.parts).filter((n) => n > 0).length
    }))
    .sort(
      (a, b) =>
        a.rank - b.rank ||
        (a.rank === 0 ? b.all - a.all || b.kinds - a.kinds : 0) ||
        b.c.pieces - a.c.pieces ||
        (a.c.title || a.c.code).localeCompare(b.c.title || b.c.code)
    )
    .map((x) => x.c);
}

/** The first good courses, with only one of a series such as "Track 1" and "Track 2". */
export function goodCourses(courses: IndexedCourse[], count: number): IndexedCourse[] {
  const series = new Set<string>();
  return goodFirst(courses)
    .filter((c) => {
      const name =
        c.title
          .toLowerCase()
          .split(/[^\p{L}]+/u)
          .find(Boolean) ?? c.title;
      if (!c.title || MACHINE_NAME.test(c.title) || !c.complete || series.has(name)) return false;
      series.add(name);
      return true;
    })
    .slice(0, count);
}
