// Shape of `GET /api/course/{code}/scene`. Cells are axial `[x, y]`, heights
// are counts of small stackers unless a field says world units.

export const SCENE_VERSION = 11;

export interface SceneExit {
  side: number;
  /** Above the tile's underside, in world units. */
  height: number;
  railable: boolean;
  skytrax_rails: boolean;
}

export interface SceneTile {
  kind: string;
  cell: [number, number];
  level: number;
  stackers: number;
  rotation: number;
  retainer: number | null;
  holder: number;
}

export interface SceneLayer {
  id: number;
  kind: string;
  cell: [number, number];
  lower: number;
  upper: number;
}

export interface ScenePillar {
  cell: [number, number];
  lower: number;
  upper: number;
}

export interface SceneBalcony {
  id: number;
  cell: [number, number];
  wall_cell: [number, number];
  column: number;
  row: number;
  east: boolean;
  level: number;
}

export interface SceneWall {
  from: [number, number];
  to: [number, number];
  base: number;
  balconies: SceneBalcony[];
}

export interface SceneRailEnd {
  cell: [number, number];
  side: number;
  /** World units: x, height, z. */
  point: [number, number, number] | null;
}

export interface SceneRail {
  kind: string;
  length: 'Short' | 'Medium' | 'Long' | null;
  ends: [SceneRailEnd, SceneRailEnd];
}

export interface SceneSpan {
  /** The bridge tile. */
  tile: number;
  /** The tile the bridge comes down on. */
  target: number;
  ends: [SceneRailEnd, SceneRailEnd];
}

export interface SceneRope {
  /** The zipline start. */
  start: number;
  /** The end piece its rope runs to. */
  end: number;
}

export interface Scene {
  version: number;
  layers: SceneLayer[];
  tiles: SceneTile[];
  pillars: ScenePillar[];
  walls: SceneWall[];
  rails: SceneRail[];
  connectors: { x: number; y: number; height: number }[];
  exits: Record<string, SceneExit[]>;
  grooves: Record<string, [number, number][]>;
  /** Bridges unfolded onto the piece at their far end, drawn like a rail. */
  spans?: SceneSpan[];
  /** Ziplines: each start with the end piece its rope runs to. */
  ropes?: SceneRope[];
}

export interface MarbleStep {
  tile: number;
  entered: number | null;
  left: number | null;
  /** The marble leaves through `left` into the air and lands on the next step's tile. */
  flight?: boolean;
  /** Side of the hole beside the middle that the marble falls through onto the next step's tile. */
  hole?: number;
  /** Rough seconds since the first starter was pressed, when the marble is on this tile. */
  time?: number;
  /**
   * The marble waits on this tile, behind `place` others, until marble `until`
   * arrives. Without `until` it waits for good.
   */
  waits?: { place: number; until?: number };
}

export type Outcome =
  'Finished' | 'Rest' | 'Released' | 'Lost' | 'Blocked' | 'Dropped' | 'Unmodelled' | 'Looped';

/** Serialised `Stop`, tagged by `reason`. */
export type Stop =
  | { reason: 'RailEnd' }
  | { reason: 'Fall' }
  | { reason: 'Loop' }
  | { reason: 'NotModelled'; kind: string }
  | { reason: 'NothingAttached'; side: number }
  | { reason: 'HeightMismatch'; side: number }
  | { reason: 'TooSlow'; side: number }
  | { reason: 'RestBeforeFinish'; kind: string }
  | { reason: 'Waiting'; kind: string }
  | { reason: 'Collision'; with: number }
  | { reason: 'StuckOnTrampoline'; kind: string };

export interface Marble {
  start: number;
  run: {
    outcome: Outcome;
    steps: MarbleStep[];
    /** Why the marble stops, unless it finishes or comes to rest on purpose. */
    stop?: Stop | null;
    /** Index in `marbles` of the run whose marble set this one free. */
    released_by?: number | null;
    /** Place among the marbles its start releases one after another, from 0. */
    sequence?: number;
  };
}

/** Why a course does not run to the end, and whether the course or the simulation is to blame. */
export interface Verdict {
  blame: 'course' | 'model';
  reason:
    | 'NoStart'
    | 'NothingAtStart'
    | 'NoFinish'
    | 'OpenEnd'
    | 'RailToNowhere'
    | 'NothingBelow'
    | 'Collision'
    | 'StuckOnTrampoline'
    | 'CannonFired'
    | 'Waiting'
    | 'ThrowMisses'
    | 'NotModelled'
    | 'HeightMismatch'
    | 'TooSlow'
    | 'NothingAttached'
    | 'RestBeforeFinish'
    | 'Loop'
    | 'Fall'
    | 'RailEnd'
    | 'Stops';
  /** Index in `scene.tiles` of the piece the reason is about. */
  piece?: number;
  /** Kind of the piece the reason names. */
  kind?: string;
}

export interface SceneResponse {
  code: string;
  title: string;
  scene: Scene;
  marbles: Marble[];
  /** Set when the course does not run to the end in the simulation. */
  verdict?: Verdict;
}
