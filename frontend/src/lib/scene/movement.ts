/** The parts of pieces that move while marbles run through them. */
import dimensions from './dimensions.json';
import { cellCentre, levelHeight, sideDirection, worldSide } from './geometry';
import type { Vec3 } from './geometry';
import type { SceneTile } from './types';

const SIDE = Math.PI / 3;
const degrees = (n: number) => (n * Math.PI) / 180;

/** An arm that turns around a pivot. */
export interface Arm {
  motion: 'arm';
  model: string;
  /** Local side the arm's scoop faces at rest. */
  side: number;
  /** Where it turns, seen from the middle of the piece's underside. */
  pivot: Vec3;
  /** From the pivot up to the marble it holds; negative when the arm hangs. */
  reach: number;
  /** How far the arm is turned at rest, in radians. */
  rest: number;
  /** How far it is turned when it lets go of the marble. */
  swing: number;
  /** Where it ends up after that. */
  end: number;
  /**
   * How a marble leaves the scoop: thrown, onto the piece it is lifted to, or
   * down onto the tile itself. Without it the arm takes no marble along.
   */
  release?: 'throw' | 'lift' | 'down';
}

/** A part that turns on an upright axle. */
interface Wheel {
  motion: 'wheel';
  model: string;
  pivot: Vec3;
  /** Sides it turns for every marble, clockwise in the data's axes. */
  sides: number;
  /** Turns at an even pace however many marbles are in it. */
  steady?: boolean;
  /** Stays still for a marble that rolls straight across. */
  passes?: boolean;
}

/** A chute that turns to the side the next marble leaves by. */
interface Chute {
  motion: 'chute';
  model: string;
  pivot: Vec3;
  /** Local side it points to before the first marble. */
  side: number;
}

/** A flipper that lies across the way the last marble took. */
interface Flipper {
  motion: 'flipper';
  model: string;
  pivot: Vec3;
  /** How far it leans before the first marble, in radians. */
  rest: number;
}

/** A button that goes down when a marble sets off. */
interface Button {
  motion: 'button';
  model: string;
  pivot: Vec3;
  travel: number;
}

/** A part the first marble makes jump up, or the legs that get longer below it. */
interface Jump {
  motion: 'jump' | 'legs';
  model: string;
  pivot: Vec3;
  rise: number;
}

/** A link of a chain that a marble unrolls ahead of itself. */
export interface Link {
  motion: 'link';
  model: string;
  /** Where the first link is hinged. */
  pivot: Vec3;
  /** Its place in the chain, from 0. */
  index: number;
  /** How far the unrolled chain leans down, in radians, and how much longer it is than when level. */
  lean: number;
  stretch: number;
}

export type Part = Arm | Wheel | Chute | Flipper | Button | Jump | Link;

const pivotOf = (model: keyof typeof dimensions.pivots) => dimensions.pivots[model] as Vec3;
const armReach = (model: keyof typeof dimensions.arms) => dimensions.arms[model];

const arm = (
  model: keyof typeof dimensions.arms,
  side: number,
  [rest, swing, end]: [number, number, number],
  release?: Arm['release']
): Arm => ({
  motion: 'arm',
  model,
  side,
  pivot: pivotOf(model),
  reach: armReach(model) * (/Dipper|Transfer/.test(model) ? 1 : -1),
  rest: degrees(rest),
  swing: degrees(swing),
  end: degrees(end),
  release
});

/** How far the jumper lifts its marble. */
const JUMP = 2.52;
const wheel = (model: string, sides: number, steady = false): Wheel => ({
  motion: 'wheel',
  model,
  pivot: [0, 0, 0],
  sides,
  steady
});
const DIPPER = arm('DipperScoop', 1, [0, 105, 0], 'down');
/** A shell that a marble tips as it runs through. */
const rocker = (
  model: keyof typeof dimensions.pivots,
  [rest, swing, end]: [number, number, number]
): Arm => ({
  motion: 'arm',
  model,
  side: 0,
  pivot: pivotOf(model),
  reach: 0,
  rest: degrees(rest),
  swing: degrees(swing),
  end: degrees(end)
});
const COLOR_SWAP = rocker('ColorSwapShell', [0, 5, 0]);
const CAROUSEL = wheel('CarouselWheel', -1);
const MIXER: Chute = { motion: 'chute', model: 'MixerWheel', pivot: [0, 0, 0], side: 1 };
const flipper = (rest: number): Flipper => ({
  motion: 'flipper',
  model: 'SwitchBlade',
  pivot: pivotOf('SwitchBlade'),
  rest: degrees(rest)
});

/** How far each link of a rolled-up bridge is turned against the one before. */
const FOLDS = [72, 48, 60, 52].map(degrees);
export const LINK_LENGTH = dimensions.bridgeLink;
const BRIDGE = FOLDS.map((_, index): Link => ({
  motion: 'link',
  model: index === FOLDS.length - 1 ? 'BridgeEnd' : 'BridgeLink',
  pivot: pivotOf('BridgeLink'),
  index,
  lean: 0,
  stretch: 1
}));

/** The link of an unrolled bridge that comes down at `end`, seen from the middle of its underside. */
export function linkTo(link: Link, end: { distance: number; height: number }): Link {
  const along = end.distance + link.pivot[2];
  const up = end.height - link.pivot[1];
  return {
    ...link,
    lean: Math.atan2(up, along),
    stretch: Math.hypot(up, along) / (FOLDS.length * LINK_LENGTH)
  };
}

/**
 * Angles between the links of a bridge at `now`. The first marble turns each
 * link down before it gets there, and they stay down.
 */
export function linkAngles(link: Link, moves: Move[], now: number): number[] {
  const first = moves[0];
  // Which link the marble is on.
  const on = first
    ? (FOLDS.length * (now - first.from)) / Math.max(first.to - first.from, 0.01)
    : -Infinity;
  return FOLDS.map((fold, i) => {
    const open = i ? 0 : link.lean;
    return fold + (open - fold) * ease(on - i + 1);
  });
}

const PARTS: Record<string, Part[]> = {
  Bridge: BRIDGE,
  Starter: [{ motion: 'button', model: 'StarterKnob', pivot: pivotOf('StarterKnob'), travel: 0.4 }],
  Catapult: [arm('CatapultArm', 0, [0, 125, 165], 'throw')],
  DipperLeft: [DIPPER],
  DipperRight: [DIPPER],
  Hammer: [arm('HammerArm', 0, [0, -180, 0])],
  Flip: [arm('FlipArm', 0, [0, 121, 121], 'lift')],
  Cascade: [arm('CascadeArm', 0, [30, 210, 30], 'lift')],
  Lever: [arm('LeverArm', 3, [30, 210, 30], 'lift')],
  Transfer: [arm('TransferArm', 0, [-20, 25, 25], 'lift')],
  TipTube: [rocker('TipTubeShell', [-9, 20, -9])],
  ColorSwapEmpty: [COLOR_SWAP],
  ColorSwapPreloaded: [COLOR_SWAP],
  Jumper: [
    { motion: 'jump', model: 'JumperTop', pivot: [0, 0, 0], rise: JUMP },
    { motion: 'legs', model: 'JumperLegs', pivot: [0, 0.5, 0], rise: JUMP }
  ],
  Turntable: [{ ...wheel('TurntableDisc', 1), passes: true }],
  CarouselSameExits: [CAROUSEL],
  CarouselOffsetExits: [CAROUSEL],
  MixerSameExits: [MIXER],
  MixerOffsetExits: [MIXER],
  Elevator: [wheel('ElevatorDrum', dimensions.coils.Elevator, true)],
  SwitchLeft: [flipper(-24)],
  SwitchRight: [flipper(24)]
};

/** The parts of `kind` that move. */
export function movingParts(kind: string): Part[] {
  return PARTS[kind] ?? [];
}

/** The arm of `kind` that takes marbles along, or null. */
export function armOf(kind: string): Arm | null {
  const part = movingParts(kind)[0];
  return part?.motion === 'arm' && part.release ? part : null;
}

/** How far `kind` lifts its first marble, or null. */
export function jumpOf(kind: string): number | null {
  const part = movingParts(kind)[0];
  return part?.motion === 'jump' ? part.rise : null;
}

/** Where a marble in the scoop is when the arm is turned by `angle`. */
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

export const ARM_STEPS = 12;

/** The marble's way in the scoop, until the arm lets go of it. */
export function armWay(tile: SceneTile, arm: Arm): Vec3[] {
  return Array.from({ length: ARM_STEPS + 1 }, (_, i) =>
    inScoop(tile, arm, arm.rest + ((arm.swing - arm.rest) * i) / ARM_STEPS)
  );
}

/** When a part has something to do. Times are distances, see timing.ts. */
export interface Move {
  from: number;
  to: number;
  /** Local sides the marble comes in and leaves by. */
  entered: number | null;
  left: number | null;
}

/** How a part stands: turned, moved up and stretched. */
export interface Pose {
  angle: number;
  lift: number;
  stretch: number;
}

const ease = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * (3 - 2 * x);
};
/** How long a part takes to go back or to turn on by itself. */
const SETTLE = 6;
const PRESS = 2.5;

const share = (m: Move, now: number) =>
  Math.min(1, Math.max(0, (now - m.from) / Math.max(m.to - m.from, 0.01)));

/** How far an arm is turned at `now`. */
export function armAngle(arm: Arm, moves: Move[], now: number): number {
  const move = moves.findLast((m) => m.from <= now);
  if (!move) return arm.rest;
  // A piece that works from both ends swings the way the marble rolls.
  const way = !arm.release && move.entered === 3 ? -1 : 1;
  const angle =
    now < move.to
      ? arm.rest + (arm.swing - arm.rest) * share(move, now)
      : arm.swing + (arm.end - arm.swing) * ease((now - move.to) / SETTLE);
  return way * angle;
}

/** How a part stands at `now`. */
export function poseOf(part: Part, moves: Move[], now: number): Pose {
  const pose = { angle: 0, lift: 0, stretch: 1 };
  switch (part.motion) {
    case 'arm':
      return { ...pose, angle: armAngle(part, moves, now) };
    case 'wheel': {
      let turned = 0;
      if (part.steady) {
        let until = -Infinity;
        for (const m of moves) {
          const from = Math.max(m.from, until);
          if (m.to > from && now > from)
            turned += (Math.min(now, m.to) - from) / Math.max(m.to - m.from, 0.01);
          until = Math.max(until, m.to);
        }
      } else
        for (const m of moves) {
          const across =
            m.entered !== null && m.left !== null && (m.left - m.entered + 6) % 6 === 3;
          if (!part.passes || !across) turned += ease(share(m, now));
        }
      return { ...pose, angle: -turned * part.sides * SIDE };
    }
    case 'chute': {
      let side = part.side;
      for (const m of moves) {
        if (m.from > now || m.left === null) break;
        // The short way round, done before the marble is down.
        const turn = ((m.left - side + 9) % 6) - 3;
        side += turn * ease(share(m, now) * 3);
      }
      return { ...pose, angle: (part.side - side) * SIDE };
    }
    case 'flipper': {
      const lean = (m: Move) => (m.left === 2 ? -1 : 1) * Math.abs(part.rest);
      let angle = part.rest;
      for (const m of moves) if (m.entered === 0) angle += (lean(m) - angle) * ease(share(m, now));
      return { ...pose, angle };
    }
    case 'button': {
      const pressed = moves.map((m) => 1 - Math.min(1, Math.abs(now - m.from) / PRESS));
      return { ...pose, lift: -part.travel * ease(Math.max(0, ...pressed)) };
    }
    case 'jump':
      return { ...pose, lift: moves.length ? part.rise * share(moves[0], now) : 0 };
    case 'link':
      return pose;
    case 'legs':
      return { ...pose, stretch: 0.01 + (moves.length ? part.rise * share(moves[0], now) : 0) };
  }
}
