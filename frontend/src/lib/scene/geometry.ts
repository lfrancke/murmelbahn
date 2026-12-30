import { armOf, armWay } from './movement';
import type { Marble, Scene, SceneTile } from './types';

export const CELL_RADIUS = 2.5;
export const EXIT_DISTANCE = 2.1;
export const SMALL_STACKER = 0.36;
export const MARBLE_RADIUS = 0.42;
/** How far the holes and landing spots of SkyTrax tiles are from the middle. */
export const HOLE_DISTANCE = 1.15;
/** A stacker tower is fourteen small stackers tall. */
export const TOWER_STACKERS = 14;

/** Neighbour offset per world side, matching the save format. */
export const SIDE_OFFSETS: [number, number][] = [
  [0, -1],
  [1, -1],
  [1, 0],
  [0, 1],
  [-1, 1],
  [-1, 0]
];

export type Vec3 = [number, number, number];

export function cellCentre([q, r]: [number, number]): [number, number] {
  return [1.5 * CELL_RADIUS * q, Math.sqrt(3) * CELL_RADIUS * (r + q / 2)];
}

/** Unit vector on the ground plane from a cell centre towards a world side. */
export function sideDirection(side: number): [number, number] {
  const [x, z] = cellCentre(SIDE_OFFSETS[((side % 6) + 6) % 6]);
  const length = Math.hypot(x, z);
  return [x / length, z / length];
}

/** A tile exit on local side `local` faces world side `local - rotation`. */
export function worldSide(local: number, rotation: number): number {
  return (((local - rotation) % 6) + 6) % 6;
}

export function localSide(world: number, rotation: number): number {
  return (((world + rotation) % 6) + 6) % 6;
}

export function levelHeight(level: number): number {
  return level * SMALL_STACKER;
}

/** Point on a cell's edge where an exit on `side` sits, at height `y`. */
export function exitPoint(cell: [number, number], side: number, y: number): Vec3 {
  const [cx, cz] = cellCentre(cell);
  const [dx, dz] = sideDirection(side);
  return [cx + dx * EXIT_DISTANCE, y, cz + dz * EXIT_DISTANCE];
}

/** Lowest exit height on a world side of a tile, in world units, or null. */
export function exitHeight(scene: Scene, tile: SceneTile, world: number): number | null {
  const local = localSide(world, tile.rotation);
  const heights = (scene.exits[tile.kind] ?? [])
    .filter((e) => e.side === local)
    .map((e) => e.height);
  if (heights.length === 0) return null;
  return levelHeight(tile.level) + Math.min(...heights);
}

/** Groove floor of a tile: its lowest exit, or a default for tiles without exits. */
export function grooveHeight(scene: Scene, tile: SceneTile): number {
  const heights = (scene.exits[tile.kind] ?? []).map((e) => e.height);
  return levelHeight(tile.level) + (heights.length ? Math.min(...heights) : 0.27);
}

/**
 * Top of a zipline mast, where the rope is tied: towards local side 3, which
 * on both the start and the end piece faces the other one.
 */
export function zipMastTop(scene: Scene, tile: SceneTile): Vec3 {
  const [cx, cz] = cellCentre(tile.cell);
  const [dx, dz] = sideDirection(worldSide(3, tile.rotation));
  const mast = tile.kind === 'ZiplineStart' ? 4.2 : 3.0;
  return [cx + dx * 0.9, grooveHeight(scene, tile) + mast, cz + dz * 0.9];
}

export type Family =
  | 'start'
  | 'finish'
  | 'track'
  | 'tunnel'
  | 'switch'
  | 'mechanism'
  | 'skytrax'
  | 'holder'
  | 'stacker';

export function family(kind: string): Family {
  if (/^(Starter|DomeStarter|KstStarter|ZiplineStart|Spinner)$/.test(kind)) return 'start';
  if (/^(Goal|KstFinish|FinishTrigger)/.test(kind)) return 'finish';
  if (/^(StackerTower|Stacker|StackerSmall|LightStacker)/.test(kind)) return 'stacker';
  if (/^(KstHs|DoubleBalcony|LightBase)/.test(kind)) return 'holder';
  if (kind.startsWith('Kst')) return 'skytrax';
  if (kind.includes('Tunnel')) return 'tunnel';
  if (/^(Switch|TwoWay|Trigger|Bridge|Splitter)/.test(kind)) return 'switch';
  if (
    /^(Curve|Cross|Threeway|Straight|DoubleSmallCurve|DoubleBigCurve|TripleSmallCurve|SmallCurve|BigCurve|Loop|Junction|Catch|Drop|Flexible|TwoInOne|Ribbon|MultiJunction|Basic|K[A-Z0-9]\w*Slope)/.test(
      kind
    )
  )
    return 'track';
  return 'mechanism';
}

export function isTower(kind: string): boolean {
  return kind === 'StackerTowerOpened' || kind === 'StackerTowerClosed';
}

/** Base plate slots in column order, then the three half slots. */
export const BASE_PLATE_SLOTS: [number, number][] = [
  [0, 0],
  [0, -1],
  [0, -2],
  [0, -3],
  [0, -4],
  [1, -1],
  [1, -2],
  [1, -3],
  [1, -4],
  [2, -1],
  [2, -2],
  [2, -3],
  [2, -4],
  [2, -5],
  [3, -2],
  [3, -3],
  [3, -4],
  [3, -5],
  [4, -2],
  [4, -3],
  [4, -4],
  [4, -5],
  [4, -6],
  [5, -3],
  [5, -4],
  [5, -5],
  [5, -6]
];
export const BASE_PLATE_HALF_SLOTS: [number, number][] = [
  [1, 0],
  [3, -1],
  [5, -2]
];

function hexagon(radius: number): [number, number][] {
  const cells: [number, number][] = [];
  for (let q = -radius; q <= radius; q++) {
    for (let r = Math.max(-radius, -q - radius); r <= Math.min(radius, -q + radius); r++) {
      cells.push([q, r]);
    }
  }
  return cells;
}

/**
 * Cells a layer covers, relative to its position. A base plate's half slots
 * count as full cells where another plate sits five rows further on.
 */
export function layerCells(
  kind: string,
  cell: [number, number],
  plateCells: Set<string>
): { cells: [number, number][]; half: [number, number][] } {
  if (kind === 'LargeLayer') return { cells: hexagon(2), half: [] };
  if (kind === 'SmallLayer') return { cells: hexagon(1), half: [] };
  const completed = plateCells.has(`${cell[0]},${cell[1] + 5}`);
  return completed
    ? { cells: [...BASE_PLATE_SLOTS, ...BASE_PLATE_HALF_SLOTS], half: [] }
    : { cells: BASE_PLATE_SLOTS, half: BASE_PLATE_HALF_SLOTS };
}

/**
 * The way through a tile between two exits: the arc that leaves both sides at
 * a right angle, or a straight line between opposite sides.
 */
export function arcPoints(a: Vec3, b: Vec3, centre: Vec3, steps: number): Vec3[] {
  const [ax, az, bx, bz] = [a[0] - centre[0], a[2] - centre[2], b[0] - centre[0], b[2] - centre[2]];
  const between = Math.acos(
    Math.max(-1, Math.min(1, (ax * bx + az * bz) / (Math.hypot(ax, az) * Math.hypot(bx, bz))))
  );
  if (between > Math.PI - 0.01) return [a, [centre[0], (a[1] + b[1]) / 2, centre[2]], b];
  // The arc turns by what is missing to a half turn, around a point on the
  // line that halves the angle between the exits.
  const away = Math.hypot(ax, az) / Math.cos(between / 2) / Math.hypot(ax + bx, az + bz);
  const mx = centre[0] + (ax + bx) * away;
  const mz = centre[2] + (az + bz) * away;
  const radius = Math.hypot(a[0] - mx, a[2] - mz);
  const first = Math.atan2(a[2] - mz, a[0] - mx);
  let turn = Math.atan2(b[2] - mz, b[0] - mx) - first;
  if (turn > Math.PI) turn -= 2 * Math.PI;
  if (turn < -Math.PI) turn += 2 * Math.PI;
  return Array.from({ length: steps + 1 }, (_, i) => {
    const t = i / steps;
    const angle = first + turn * t;
    return [mx + radius * Math.cos(angle), a[1] + (b[1] - a[1]) * t, mz + radius * Math.sin(angle)];
  });
}

function bezier(a: Vec3, c: Vec3, b: Vec3, steps: number): Vec3[] {
  const out: Vec3[] = [];
  for (let i = 1; i <= steps; i++) {
    const t = i / steps;
    const u = 1 - t;
    out.push([
      u * u * a[0] + 2 * u * t * c[0] + t * t * b[0],
      u * u * a[1] + 2 * u * t * c[1] + t * t * b[1],
      u * u * a[2] + 2 * u * t * c[2] + t * t * b[2]
    ]);
  }
  return out;
}

/** Height of a trampoline's mat above the tile's underside, or null. */
export function trampolineMat(kind: string): number | null {
  const m = /^Trampolin(\d)$/.exec(kind);
  return m ? ([0.35, 0.88, 1.47][Number(m[1])] ?? 0.35) : null;
}

/** How much a marble still climbs once the arm of a catapult lets go of it. */
const THROW_RISE = 1.6;

/** Share of the drop onto a mat that a trampoline bounces back up. */
const TRAMPOLINE_KEEP = 0.7;

/** A flight from `a` to `b` that first climbs `rise` above `a`. */
function arc(a: Vec3, b: Vec3, rise: number): Vec3[] {
  if (rise <= 0) return bezier(a, [b[0], a[1], b[2]], b, 10);
  const apex = Math.max(a[1] + rise, b[1]);
  const c: Vec3 = [(a[0] + b[0]) / 2, 2 * apex - (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  return bezier(a, c, b, 14);
}

/** A point `out` from the tile's middle towards a side, or between two sides. */
function towards(centre: Vec3, side: number, out: number): Vec3 {
  const a = (side * Math.PI) / 3;
  return [centre[0] + Math.sin(a) * out, centre[1], centre[2] - Math.cos(a) * out];
}

/**
 * The way from the edge of a SkyTrax tile to its hole at side `hole`: straight
 * in, or round the middle on tiles whose hole is further on.
 */
function wayToHole(kind: string, centre: Vec3, entered: number, hole: number): Vec3[] {
  if (entered === hole) return [towards(centre, hole, HOLE_DISTANCE)];
  const turn = kind.endsWith('R') ? -1 : 1;
  const sides = (turn * (hole - entered) + 6) % 6;
  const steps = Math.max(2, Math.round((sides - 0.8) * 4));
  return [
    towards(centre, entered, 1.8),
    ...Array.from({ length: steps + 1 }, (_, i) =>
      towards(centre, entered + turn * (0.8 + ((sides - 0.8) * i) / steps), HOLE_DISTANCE)
    )
  ];
}

/** Points a marble's centre passes through, in world units. */
export function marblePath(scene: Scene, marble: Marble): Vec3[] {
  return marbleWay(scene, marble).points;
}

/** The part of a marble's way on which the arm of piece `tile` takes it along. */
export interface Carried {
  tile: number;
  /** First and last of the points. */
  from: number;
  to: number;
}

/** A place on a marble's way where it waits: the point and the step it is in. */
export interface WaitingPoint {
  point: number;
  step: number;
}

/** The points of {@link marblePath} and those the marble waits at. */
export function marbleWay(
  scene: Scene,
  marble: Marble
): { points: Vec3[]; waiting: WaitingPoint[]; carried: Carried[] } {
  const points: Vec3[] = [];
  const carried: Carried[] = [];
  const waiting: WaitingPoint[] = [];
  const lift = MARBLE_RADIUS;
  // Exit point a marble flew off from, to draw its arc to the next piece,
  // and how high it first climbs when a trampoline threw it.
  let launch: Vec3 | null = null;
  let rise = 0;
  // Side of the hole a marble falls through onto the next piece.
  let above: number | null = null;
  marble.run.steps.forEach((step, i) => {
    const tile = scene.tiles[step.tile];
    if (!tile) return;
    const [cx, cz] = cellCentre(tile.cell);
    const mat = trampolineMat(tile.kind);
    if (mat !== null && launch) {
      const pad: Vec3 = [cx, levelHeight(tile.level) + mat + lift, cz];
      points.push(...arc(launch, pad, rise));
      rise = TRAMPOLINE_KEEP * Math.max(launch[1] + rise - pad[1], 0);
      launch = step.left === null ? null : pad;
      return;
    }
    const floor = grooveHeight(scene, tile) + lift;
    const centre: Vec3 = [cx, floor, cz];
    const at = (side: number) =>
      exitPoint(tile.cell, side, (exitHeight(scene, tile, side) ?? floor - lift) + lift);

    let from: Vec3;
    if (step.entered !== null) {
      from = at(step.entered);
    } else {
      from = above === null ? centre : towards(centre, above, HOLE_DISTANCE);
      const previous = points[points.length - 1];
      if (i > 0 && previous) points.push([from[0], previous[1], from[2]]);
    }
    const landed = above;
    above = step.hole ?? null;
    // Hole over hole: the marble falls on without touching the piece.
    if (above !== null && step.entered === null) return;
    if (launch) {
      // Leaves level and falls, like a thrown marble.
      points.push(...arc(launch, from, rise));
      launch = null;
      rise = 0;
    }
    points.push(from);
    if (above !== null && step.entered !== null) {
      points.push(...wayToHole(tile.kind, centre, step.entered, above));
      return;
    }
    const arm = armOf(tile.kind);
    const thrown = step.flight && arm?.end !== null;
    if (
      arm &&
      step.left !== null &&
      step.entered !== null &&
      localSide(step.entered, tile.rotation) === arm.side &&
      (thrown || arm.end === null)
    ) {
      carried.push({ tile: step.tile, from: points.length, to: points.length + 12 });
      points.push(...armWay(tile, arm));
      if (thrown) {
        launch = points[points.length - 1];
        rise = THROW_RISE;
      } else points.push(at(step.left));
      return;
    }
    if (step.waits) waiting.push({ point: points.length + 2, step: i });
    if (step.left === null) {
      points.push(...bezier(from, [(from[0] + cx) / 2, floor, (from[2] + cz) / 2], centre, 6));
      return;
    }
    const to = at(step.left);
    if (landed !== null && landed === step.left) {
      points.push(to);
      return;
    }
    const mid: Vec3 = [cx, (from[1] + to[1]) / 2, cz];
    const through = step.entered !== null && step.entered !== step.left;
    points.push(
      ...(through ? arcPoints(from, to, centre, 12).slice(1) : bezier(from, mid, to, 12))
    );
    if (step.flight) launch = to;
  });
  return { points, waiting, carried };
}
