import { pieceLabel } from '$lib/scene/names';

/** Set families, in the order a builder looks for them. */
export const SET_CATEGORIES = [
  'Starter sets',
  'Extensions',
  'Action pieces',
  'Games',
  'GraviTrax GO',
  'Advent calendars'
] as const;

export type SetCategory = (typeof SET_CATEGORIES)[number];

/** Family of a set, from the prefix of its id (`starter_xxl`, `pro_action_helix`). */
export function setCategory(id: string): SetCategory {
  const base = id.replace(/^(pro|power)_/, '');
  if (base.startsWith('starter')) return 'Starter sets';
  if (base.startsWith('ext_')) return 'Extensions';
  if (base.startsWith('action_')) return 'Action pieces';
  if (base.startsWith('game_')) return 'Games';
  if (base.startsWith('go_')) return 'GraviTrax GO';
  if (base.startsWith('advent_')) return 'Advent calendars';
  return 'Extensions';
}

/** Groups items by set family, families in builder order, items by name. */
export function groupSets<T extends { id: string; name: string }>(
  sets: T[]
): { category: SetCategory; sets: T[] }[] {
  return SET_CATEGORIES.map((category) => ({
    category,
    sets: sets
      .filter((s) => setCategory(s.id) === category)
      .sort((a, b) => a.name.localeCompare(b.name))
  })).filter((g) => g.sets.length > 0);
}

export interface PieceCount {
  label: string;
  count: number;
}

/** What is in a set, by the names people know the pieces by, most first. */
export function setPieces(content: Record<string, number>): PieceCount[] {
  const counts = new Map<string, number>();
  for (const [part, count] of Object.entries(content)) {
    if (count > 0) counts.set(pieceLabel(part), (counts.get(pieceLabel(part)) ?? 0) + count);
  }
  return [...counts]
    .map(([label, count]) => ({ label, count }))
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

export const MAX_COMPARED = 4;

/** The sets an address asks to compare: known ones, each once, at most four. */
export function comparedIds(params: URLSearchParams, known: Set<string>): string[] {
  return [...new Set(params.getAll('s'))].filter((id) => known.has(id)).slice(0, MAX_COMPARED);
}

export interface ComparedPiece {
  label: string;
  /** How many each set has, in the order of the sets. */
  counts: number[];
  differs: boolean;
}

/** Every piece in any of the sets with its count in each, most first. */
export function comparePieces(sets: PieceCount[][]): ComparedPiece[] {
  const bySet = sets.map((pieces) => new Map(pieces.map((p) => [p.label, p.count])));
  const labels = new Set(sets.flatMap((pieces) => pieces.map((p) => p.label)));
  return [...labels]
    .map((label) => {
      const counts = bySet.map((m) => m.get(label) ?? 0);
      return { label, counts, differs: counts.some((n) => n !== counts[0]) };
    })
    .sort(
      (a, b) => Math.max(...b.counts) - Math.max(...a.counts) || a.label.localeCompare(b.label)
    );
}
