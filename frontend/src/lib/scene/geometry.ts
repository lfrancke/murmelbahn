import dimensions from './dimensions.json';
import { ARM_STEPS, armOf, armWay, jumpOf } from './movement';
import type { Marble, Scene, SceneTile } from './types';

export const CELL_RADIUS = 2.5;
export const EXIT_DISTANCE = 2.1;
export const SMALL_STACKER = 0.36;
export const MARBLE_RADIUS = 0.42;
/** How far the holes and landing spots of SkyTrax tiles are from the middle. */
export const HOLE_DISTANCE = 1.15;
/** How far from the middle a spiral or an elevator winds. */
const COIL_RADIUS = dimensions.coilRadius;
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
  const mast = dimensions.zipMasts[tile.kind === 'ZiplineStart' ? 0 : 1];
  const out = dimensions.zipMastOut;
  return [cx + dx * out, grooveHeight(scene, tile) + mast, cz + dz * out];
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
  if (/^(Goal|KstFinish|Finish)/.test(kind)) return 'finish';
  if (/^(StackerTower|Stacker$|StackerSmall|LightStacker)/.test(kind)) return 'stacker';
  if (/^(KstHs|DoubleBalcony|LightBase|StackerAngled)/.test(kind)) return 'holder';
  if (/^(Kst|Connector)/.test(kind)) return 'skytrax';
  if (kind.includes('Tunnel')) return 'tunnel';
  if (/^(Switch|DropdownSwitch|TwoWay|Trigger|Splitter)/.test(kind)) return 'switch';
  if (
    /^(Curve|Cross|Threeway|Straight|DoubleSmallCurve|DoubleBigCurve|TripleSmallCurve|SmallCurve|BigCurve|Junction|Catch|Drop|Flexible|TwoInOne|Ribbon|MultiJunction|Basic|K[A-Z0-9]\w*Slope)/.test(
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

const COILS: Record<string, number> = dimensions.coils;

/** The way inside a piece whose track is more than an arc, without its ends, or null. */
function insideWay(tile: SceneTile, from: Vec3, to: Vec3, entered: number, left: number) {
  const { kind } = tile;
  const [cx, cz] = cellCentre(tile.cell);
  const local = localSide(entered, tile.rotation);
  // Winds from side 3 at the bottom, a slide down against the order of the sides.
  const wind = (sides: number, first: Vec3, last: Vec3, radius: number, side: number): Vec3[] => {
    const steps = Math.max(6, Math.round(Math.abs(sides) * 4));
    return Array.from({ length: steps - 1 }, (_, i) => {
      const t = (i + 1) / steps;
      const y = first[1] + (last[1] - first[1]) * t;
      return towards([cx, y, cz], worldSide(side + sides * t, tile.rotation), radius);
    });
  };
  if (COILS[kind]) {
    const sides = COILS[kind] * (kind === 'Elevator' ? 1 : -1);
    const up = wind(sides, local === 3 ? from : to, local === 3 ? to : from, COIL_RADIUS, 3);
    return local === 3 ? up : up.reverse();
  }
  const falls = from[1] - to[1] > 1.5;
  if (kind === 'Helix' && falls) return wind(3, from, to, 0.98, local);
  if (/^(Turntable|Mixer|Splitter|Releaser)/.test(kind) && falls) {
    const out = kind === 'Turntable' ? 1.12 : 0.15;
    return [
      towards([cx, from[1], cz], entered, out),
      towards([cx, to[1] + 0.3, cz], entered, out),
      towards([cx, to[1], cz], left, 0.9)
    ];
  }
  if (kind === 'Loop' && entered !== left) {
    const { loopRadius: size, marbleRadius } = dimensions;
    const run = size - marbleRadius;
    const [dx, dz] = sideDirection(entered);
    const turn = local === 0 ? 1 : -1;
    return Array.from({ length: 25 }, (_, i): Vec3 => {
      const a = (i / 24) * 2 * Math.PI;
      const aside = 0.6 * (i / 12 - 1) * turn * (local === 0 ? 1 : -1);
      const along = -run * Math.sin(a);
      return [
        cx + dx * along - dz * aside * turn,
        from[1] + run * (1 - Math.cos(a)),
        cz + dz * along + dx * aside * turn
      ];
    });
  }
  return null;
}

/** Height of a way in or out of a piece on world side `side`, the one nearest to `y`. */
function openingHeight(scene: Scene, tile: SceneTile, side: number, y: number): number | null {
  const local = localSide(side, tile.rotation);
  const heights = (scene.exits[tile.kind] ?? [])
    .filter((e) => e.side === local)
    .map((e) => levelHeight(tile.level) + e.height);
  if (heights.length === 0) return null;
  return heights.reduce((a, b) => (Math.abs(b - y) < Math.abs(a - y) ? b : a));
}

/** Whether what a marble gets to after leaving `tile` by `left` starts above height `y`. */
function leadsOnAt(
  scene: Scene,
  tile: SceneTile,
  left: number,
  next: Marble['run']['steps'][number] | undefined,
  y: number
): boolean {
  const rail = scene.rails
    .flatMap((r) => r.ends)
    .find((e) => e.side === left && e.cell[0] === tile.cell[0] && e.cell[1] === tile.cell[1]);
  if (rail?.point) return rail.point[1] > y;
  if (!next || next.entered === null) return false;
  return (openingHeight(scene, scene.tiles[next.tile], next.entered, y) ?? 0) > y;
}

/** On which floor a marble that came in at height `y` leaves a piece with several. */
function leavingHeight(
  scene: Scene,
  tile: SceneTile,
  entered: number | null,
  left: number,
  y: number
): number | null {
  const across = entered !== null && (left - entered + 6) % 6 === 3;
  const stays =
    tile.kind.startsWith('Carousel') || (tile.kind === 'Turntable' && across)
      ? openingHeight(scene, tile, left, y)
      : null;
  return stays ?? exitHeight(scene, tile, left);
}

/** Points a marble's centre passes through, in world units. */
export function marblePath(scene: Scene, marble: Marble): Vec3[] {
  return marbleWay(scene, marble).points;
}

/** The part of a marble's way on which it sets off what moves in piece `tile`. */
export interface Ride {
  tile: number;
  /** First and last of the points. */
  from: number;
  to: number;
  /** World sides it comes in and leaves by. */
  entered: number | null;
  left: number | null;
}

/** A place on a marble's way where it waits: the point and the step it is in. */
export interface WaitingPoint {
  point: number;
  step: number;
}

/**
 * The points of {@link marblePath}, those the marble waits at, and the first
 * point of each step.
 */
export function marbleWay(
  scene: Scene,
  marble: Marble
): { points: Vec3[]; waiting: WaitingPoint[]; rides: Ride[]; begins: number[] } {
  const points: Vec3[] = [];
  const begins: number[] = [];
  const rides: Ride[] = [];
  const waiting: WaitingPoint[] = [];
  const lift = MARBLE_RADIUS;
  // Exit point a marble flew off from, to draw its arc to the next piece,
  // and how high it first climbs when a trampoline threw it.
  let launch: Vec3 | null = null;
  let rise = 0;
  // Side of the hole a marble falls through onto the next piece.
  let above: number | null = null;
  marble.run.steps.forEach((step, i) => {
    begins.push(points.length);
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
    const opening = (side: number, height: number | null) =>
      exitPoint(tile.cell, side, (height ?? floor - lift) + lift);
    const ride = { tile: step.tile, entered: step.entered, left: step.left };

    let from: Vec3;
    if (step.entered !== null) {
      const before = points.length ? points[points.length - 1][1] - lift : 0;
      from = opening(step.entered, openingHeight(scene, tile, step.entered, before));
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
    if (
      arm &&
      step.left !== null &&
      step.entered !== null &&
      localSide(step.entered, tile.rotation) === arm.side
    ) {
      rides.push({ ...ride, from: points.length, to: points.length + ARM_STEPS });
      points.push(...armWay(tile, arm));
      if (arm.release === 'down')
        points.push(opening(step.left, exitHeight(scene, tile, step.left)));
      else {
        launch = points[points.length - 1];
        rise = arm.release === 'throw' ? THROW_RISE : 0;
      }
      return;
    }
    const jump = jumpOf(tile.kind);
    if (
      jump !== null &&
      step.left !== null &&
      (step.flight || leadsOnAt(scene, tile, step.left, marble.run.steps[i + 1], floor + jump / 2))
    ) {
      rides.push({ ...ride, from: points.length, to: points.length + 1 });
      launch = opening(step.left, floor - lift + jump);
      points.push(centre, [cx, floor + jump, cz], launch);
      return;
    }
    if (step.waits) waiting.push({ point: points.length + 2, step: i });
    if (step.left === null) {
      points.push(...bezier(from, [(from[0] + cx) / 2, floor, (from[2] + cz) / 2], centre, 6));
      return;
    }
    const to = opening(
      step.left,
      leavingHeight(scene, tile, step.entered, step.left, from[1] - lift)
    );
    if (landed !== null && landed === step.left) {
      points.push(to);
      return;
    }
    const first = points.length;
    const inside =
      step.entered === null ? null : insideWay(tile, from, to, step.entered, step.left);
    if (inside) {
      points.push(...inside, to);
      rides.push({ ...ride, from: first, to: points.length - 1 });
      if (step.flight) launch = to;
      return;
    }
    const mid: Vec3 = [cx, (from[1] + to[1]) / 2, cz];
    const through = step.entered !== null && step.entered !== step.left;
    points.push(
      ...(through ? arcPoints(from, to, centre, 12).slice(1) : bezier(from, mid, to, 12))
    );
    const next = marble.run.steps[i + 1];
    if (tile.kind === 'Bridge') {
      if (step.entered !== null && localSide(step.left, tile.rotation) === 0 && next)
        rides.push({ ...ride, from: points.length - 1, to: points.length });
      return;
    }
    // What this marble moves, it moves on the first half of its way out. One
    // that waits is moved by the marble that comes after it.
    if (!step.waits) rides.push({ ...ride, from: first + 3, to: first + 7 });
    if (step.flight) launch = to;
  });
  return { points, waiting, rides, begins };
}
