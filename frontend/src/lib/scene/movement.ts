/** The parts of pieces that move while marbles run through them. */
import { cellCentre, levelHeight, sideDirection, worldSide } from './geometry';
import type { Vec3 } from './geometry';
import type { SceneTile } from './types';

/** An arm that turns around a pivot and takes the marble along. */
export interface Arm {
  /** Name of the arm's model. */
  model: string;
  /** Local side the arm's scoop faces at rest. */
  side: number;
  /** Where it turns, seen from the middle of the piece's underside. */
  pivot: Vec3;
  /** From the pivot up to the marble at rest; negative when the arm hangs. */
  reach: number;
  /** How far it has turned when it lets go of the marble, in radians. */
  swing: number;
  /** Where it ends up after that, or null when it goes back to rest. */
  end: number | null;
}

const CATAPULT: Arm = {
  model: 'CatapultArm',
  side: 0,
  pivot: [0, 2.44, 0],
  reach: -1.75,
  swing: (125 * Math.PI) / 180,
  end: (165 * Math.PI) / 180
};
const DIPPER: Arm = {
  model: 'DipperScoop',
  side: 1,
  pivot: [1.1691, 1.21, -0.675],
  reach: 2,
  swing: (105 * Math.PI) / 180,
  end: null
};
const KNOB = { model: 'StarterKnob', height: 1.52, travel: 0.4 };

export function armOf(kind: string): Arm | null {
  if (kind === 'Catapult') return CATAPULT;
  return kind.startsWith('Dipper') ? DIPPER : null;
}

/** The model of the part of `kind` that moves, or null when nothing does. */
export function movingModel(kind: string): string | null {
  return kind === 'Starter' ? KNOB.model : (armOf(kind)?.model ?? null);
}

/** Where a marble in the scoop is when the arm has turned by `angle`. */
export function inScoop(tile: SceneTile, arm: Arm, angle: number): Vec3 {
  const [cx, cz] = cellCentre(tile.cell);
  const [fx, fz] = sideDirection(worldSide(arm.side, tile.rotation));
  const out = Math.hypot(arm.pivot[0], arm.pivot[2]) - arm.reach * Math.sin(angle);
  return [
    cx + fx * out,
    levelHeight(tile.level) + arm.pivot[1] + arm.reach * Math.cos(angle),
    cz + fz * out
  ];
}

/** The marble's way in the scoop, until the arm lets go of it. */
export function armWay(tile: SceneTile, arm: Arm): Vec3[] {
  const steps = 12;
  return Array.from({ length: steps + 1 }, (_, i) => inScoop(tile, arm, (arm.swing * i) / steps));
}

/** When a part moves: an arm carries a marble, or a marble leaves its start. */
export interface Move {
  from: number;
  to: number;
}

const smooth = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * (3 - 2 * x);
};
/** Times are distances, see timing.ts. */
const SETTLE = 6;
const PRESS = 2.5;

/** How far an arm has turned at `now`. */
export function armAngle(arm: Arm, moves: Move[], now: number): number {
  const move = moves.findLast((m) => m.from <= now);
  if (!move) return 0;
  if (now < move.to) return (arm.swing * (now - move.from)) / (move.to - move.from);
  return arm.swing + ((arm.end ?? 0) - arm.swing) * smooth((now - move.to) / SETTLE);
}

/** How high a starter's button stands at `now`. */
export function knobHeight(moves: Move[], now: number): number {
  const pressed = moves.map((m) => 1 - Math.min(1, Math.abs(now - m.from) / PRESS));
  return KNOB.height - KNOB.travel * smooth(Math.max(0, ...pressed));
}
