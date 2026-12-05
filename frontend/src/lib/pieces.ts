import type { CourseIndex } from '$lib/inventory';
import { pieceLabel } from '$lib/scene/names';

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

export function pieceHref(kindOrPart: string): string {
  return `/pieces/${pieceSlug(pieceLabel(kindOrPart))}`;
}

export interface PieceSummary {
  label: string;
  slug: string;
  courses: number;
  pieces: number;
}

/** Every piece in the index, with how many courses use it. */
export function piecesInIndex(index: CourseIndex): PieceSummary[] {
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

/** Courses using the piece at `slug`, most of it first, then the bigger course. */
export function coursesWithPiece(index: CourseIndex, slug: string) {
  let label: string | null = null;
  const courses = index.courses
    .map((c) => {
      let count = 0;
      for (const [part, n] of Object.entries(c.parts)) {
        if (n > 0 && pieceSlug(pieceLabel(part)) === slug) {
          count += n;
          label ??= pieceLabel(part);
        }
      }
      return { code: c.code, title: c.title, pieces: c.pieces, count };
    })
    .filter((c) => c.count > 0)
    .sort((a, b) => b.count - a.count || b.pieces - a.pieces);
  return { label, courses };
}
