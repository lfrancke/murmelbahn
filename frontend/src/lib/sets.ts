import { PIECES, type PieceInfo } from '$lib/piece-info';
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

/** Groups items by set family, families in builder order, items by name, the plain starter sets first. */
export function groupSets<T extends { id: string; name: string }>(
  sets: T[]
): { category: SetCategory; sets: T[] }[] {
  return SET_CATEGORIES.map((category) => ({
    category,
    sets: startersFirst(
      sets
        .filter((s) => setCategory(s.id) === category)
        .sort((a, b) => a.name.localeCompare(b.name)),
      category
    )
  })).filter((g) => g.sets.length > 0);
}

const LINES = ['classic', 'pro', 'power', 'go', 'game', 'advent'];

/** Starter sets with the two plain ones first, then by product line. The order within one stays. */
export function startersFirst<T extends { id: string }>(
  sets: T[],
  category: SetCategory = 'Starter sets'
): T[] {
  if (category !== 'Starter sets') return sets;
  const place = (id: string) => {
    const plain = ['starter', 'starter_xxl'].indexOf(id);
    return plain >= 0 ? plain : 2 + LINES.indexOf(setLine(id));
  };
  return [...sets].sort((a, b) => place(a.id) - place(b.id));
}

const INFO = new Map<string, PieceInfo>();
for (const info of PIECES) for (const part of info.parts) INFO.set(part, info);

/** Parts to show first for a set where the rarest one says little about it. */
const TYPICAL: Record<string, string> = {
  ext_skytrax: 'KstCurveCatch',
  game_switch: 'SwitchInsert',
  pro_ext_vertical: 'WallLarge',
  pro_starter_vertical: 'WallLarge'
};

/** Tiles first, then rails, then stackers and walls. */
const dullness = (part: string) => ['rails', 'height'].indexOf(INFO.get(part)?.group ?? '') + 1;

/** Picture for a part, or null for one that has none or that says nothing, like a plate. */
function pictureOf(part: string): string | null {
  const info = INFO.get(part);
  if (!info || info.group === 'plates' || info.group === 'other') return null;
  return (info.variants.find((v) => v.kind === part) ?? info.variants[0])?.kind ?? null;
}

/** Marbles with a picture, shown for a set that has nothing else to show. */
const MARBLES = ['MarbleSilver', 'MarbleRed', 'MarbleBlue', 'MarbleGreen'];

/** Pieces on the picture of a set. */
const ON_STAGE = 3;

/**
 * Names of the piece pictures that stand for each set, the most typical first:
 * the pieces the fewest other sets have. Of equally rare ones it is those the
 * set has most of. Rails, stackers and walls only fill up what is left.
 */
export function setPictures(
  sets: { id: string; content: Record<string, number> }[]
): Record<string, string[]> {
  const parts = (s: (typeof sets)[number]) =>
    Object.keys(s.content).filter((p) => s.content[p] > 0 && pictureOf(p));
  const boxes = new Map<string, number>();
  for (const s of sets) for (const p of parts(s)) boxes.set(p, (boxes.get(p) ?? 0) + 1);
  return Object.fromEntries(
    sets.map((s) => {
      const own = parts(s).sort(
        (a, b) =>
          Number(b === TYPICAL[s.id]) - Number(a === TYPICAL[s.id]) ||
          dullness(a) - dullness(b) ||
          boxes.get(a)! - boxes.get(b)! ||
          s.content[b] - s.content[a] ||
          a.localeCompare(b)
      );
      const kinds = own.length
        ? own.map((p) => pictureOf(p)!)
        : MARBLES.filter((p) => (s.content[p] ?? 0) > 0);
      return [s.id, [...new Set(kinds)].slice(0, ON_STAGE)];
    })
  );
}

/** Product line a set is sold in, which gives its picture the ground. */
export type SetLine = 'classic' | 'pro' | 'power' | 'go' | 'game' | 'advent';

export function setLine(id: string): SetLine {
  const line = /^(pro|power|go|game|advent)_/.exec(id)?.[1];
  return (line as SetLine | undefined) ?? 'classic';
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
