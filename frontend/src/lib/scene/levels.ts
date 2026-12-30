/**
 * The levels a course can be cut at, and what a cut hides. All heights are
 * counts of small stackers. `slice.ts` does the same sums on the graphics card.
 */
import { SMALL_STACKER, type Vec3 } from './geometry';
import type { Scene, SceneRail } from './types';

/** More levels than this are too fine for a slider under a thumb. */
const MOST_LEVELS = 7;
/** From the lowest to the highest piece of one level, unless a course is too tall for that. */
const LEVEL_SPAN = 5;
/** Fewer pieces than this are no level of their own, such as a lone start on its tower. */
const LEVEL_PIECES = 3;
/** Two floors differ by at least a clear layer on its stackers. */
const FLOOR_HEIGHT = 7;
/** A cut is of use from this many pieces that lie under or right beside a higher floor. */
const COVERED_PIECES = 5;

interface Group {
  low: number;
  high: number;
  pieces: number;
}

/**
 * Splits heights into as few groups as `span` allows and, among those, into
 * the ones whose heights lie closest together.
 */
function group(heights: [height: number, pieces: number][], span: number): Group[] {
  const spread = (from: number, to: number) => {
    const own = heights.slice(from, to);
    const pieces = own.reduce((n, [, p]) => n + p, 0);
    const mean = own.reduce((n, [h, p]) => n + h * p, 0) / pieces;
    return own.reduce((n, [h, p]) => n + p * (h - mean) ** 2, 0);
  };
  // The best way to split the first `n` heights.
  const best: { groups: number; cost: number; from: number }[] = [{ groups: 0, cost: 0, from: 0 }];
  for (let n = 1; n <= heights.length; n++)
    for (let from = n - 1; from >= 0 && heights[n - 1][0] - heights[from][0] <= span; from--) {
      const groups = best[from].groups + 1;
      const cost = best[from].cost + spread(from, n);
      const known = best[n];
      if (!known || groups < known.groups || (groups === known.groups && cost < known.cost))
        best[n] = { groups, cost, from };
    }
  const out: Group[] = [];
  for (let n = heights.length; n > 0; n = best[n].from) {
    const own = heights.slice(best[n].from, n);
    out.unshift({
      low: own[0][0],
      high: own[own.length - 1][0],
      pieces: own.reduce((sum, [, p]) => sum + p, 0)
    });
  }
  return out;
}

/** How many pieces have another one over them, or over a cell next to theirs, a floor higher. */
function covered({ tiles }: Scene): number {
  return tiles.filter((t) =>
    tiles.some((over) => {
      if (over.level < t.level + FLOOR_HEIGHT) return false;
      const [q, r] = [over.cell[0] - t.cell[0], over.cell[1] - t.cell[1]];
      return Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) <= 1;
    })
  ).length;
}

/**
 * The levels of a course from the bottom up, each given by the height of its
 * highest piece. Empty when no level hides much of another.
 */
export function levelsOf(scene: Scene): number[] {
  const counts = new Map<number, number>();
  for (const t of scene.tiles) counts.set(t.level, (counts.get(t.level) ?? 0) + 1);
  const heights = [...counts].sort((a, b) => a[0] - b[0]);
  if (covered(scene) < COVERED_PIECES) return [];

  let groups = group(heights, LEVEL_SPAN);
  for (let span = LEVEL_SPAN + 1; groups.length > MOST_LEVELS; span++)
    groups = group(heights, span);

  // A level with hardly any pieces joins the nearer one next to it.
  for (;;) {
    const i = groups.findIndex((g) => g.pieces < LEVEL_PIECES);
    if (i < 0 || groups.length < 2) break;
    const below = i > 0 ? groups[i].low - groups[i - 1].high : Infinity;
    const above = i < groups.length - 1 ? groups[i + 1].low - groups[i].high : Infinity;
    const first = below <= above ? i - 1 : i;
    const [a, b] = [groups[first], groups[first + 1]];
    groups.splice(first, 2, { low: a.low, high: b.high, pieces: a.pieces + b.pieces });
  }
  return groups.length > 1 ? groups.map((g) => g.high) : [];
}

/** The number of levels, from 1, it takes to show what stands at `height`. */
export function levelFor(levels: number[], height: number): number {
  const i = levels.findIndex((top) => height <= top);
  return i < 0 ? levels.length : i + 1;
}

/** The height a rail belongs to: that of the piece at its upper end. */
export function railHeight(scene: Scene, rail: SceneRail): number {
  const ends = rail.ends.map(({ cell, point }) => {
    if (!point) return 0;
    const reach = point[1] / SMALL_STACKER;
    return Math.max(
      0,
      ...scene.tiles
        .filter((t) => t.cell[0] === cell[0] && t.cell[1] === cell[1] && t.level <= reach)
        .map((t) => t.level)
    );
  });
  return Math.max(...ends);
}

function smoothstep(from: number, to: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - from) / (to - from)));
  return t * t * (3 - 2 * t);
}

export interface Cut {
  /** Pieces up to this height stay. */
  height: number;
  /** Over how many small stackers above it pieces fade, 1 when the cut rests. */
  band: number;
}

/** How far a cut hides a piece at `height`: 0 shows it, 1 hides it. */
export function hiddenBy(cut: Cut, height: number): number {
  return smoothstep(cut.height, cut.height + cut.band, height);
}

export interface Follow {
  /** 0 when no marble is followed, up to 1. */
  amount: number;
  marble: Vec3;
  /** Height of the piece the marble is on. */
  height: number;
  /** Where the camera is. */
  eye: Vec3;
}

/** A piece this much higher than the marble's may cover it. */
export const CLEARANCE = 2;
/** Everything this close to the line from the marble to the camera goes, up to `FAR` partly. */
export const NEAR = 5.8;
export const FAR = 6.8;

/** How far following a marble hides the piece at `(x, z)` and `height`. */
export function hiddenAround(follow: Follow, x: number, z: number, height: number): number {
  const [mx, my, mz] = follow.marble;
  const line = [follow.eye[0] - mx, follow.eye[1] - my, follow.eye[2] - mz];
  const to = [x - mx, height * SMALL_STACKER - my, z - mz];
  const length = line.reduce((n, v) => n + v * v, 0);
  const t = Math.min(1, Math.max(0, line.reduce((n, v, i) => n + v * to[i], 0) / length));
  const away = Math.hypot(...to.map((v, i) => v - line[i] * t));
  const over = smoothstep(follow.height + CLEARANCE, follow.height + CLEARANCE + 1, height);
  return follow.amount * over * (1 - smoothstep(NEAR, FAR, away));
}

/** Height of the piece a marble is on, for each point of its way. */
export function wayHeights(
  scene: Scene,
  steps: { tile: number }[],
  begins: number[],
  points: number
): number[] {
  const out = new Array<number>(points).fill(0);
  steps.forEach(({ tile }, i) =>
    out.fill(scene.tiles[tile]?.level ?? 0, begins[i], begins[i + 1] ?? points)
  );
  return out;
}
