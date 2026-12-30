import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { exitPoint, levelHeight, MARBLE_RADIUS, marbleWay, worldSide } from './geometry';
import {
  LINK_LENGTH,
  armAngle,
  armOf,
  inScoop,
  linkAngles,
  linkTo,
  movingParts,
  poseOf,
  type Link,
  type Move
} from './movement';
import { reached, progress } from './timing';
import type { Marble, Scene, SceneTile } from './types';

const tile = (kind: string, rotation = 0): SceneTile => ({
  kind,
  cell: [0, 0],
  level: 2,
  stackers: 0,
  rotation,
  retainer: null,
  holder: 0
});

const move = (from: number, to: number, entered = 0, left = 3): Move => ({
  from,
  to,
  entered,
  left
});

/** The way of a marble through one piece with the given openings. */
function through(kind: string, exits: [number, number][], entered: number, left: number) {
  const scene = {
    tiles: [tile(kind)],
    exits: { [kind]: exits.map(([side, height]) => ({ side, height })) },
    grooves: {},
    layers: [],
    pillars: [],
    walls: [],
    rails: []
  } as unknown as Scene;
  return marbleWay(scene, {
    start: 0,
    run: { steps: [{ tile: 0, entered, left }] }
  } as unknown as Marble);
}

describe('moving parts', () => {
  it('have a model, and nothing else moves', () => {
    for (const kind of ['Starter', 'Catapult', 'Lever', 'Hammer', 'Turntable', 'SwitchLeft'])
      for (const part of movingParts(kind))
        expect(existsSync(`src/lib/scene/models/${part.model}.bin`), part.model).toBe(true);
    expect(movingParts('Curve')).toEqual([]);
    expect(armOf('Hammer')).toBeNull();
  });

  it('hold a marble where it comes in', () => {
    for (const rotation of [0, 1, 4]) {
      const dipper = tile('DipperLeft', rotation);
      const [x, y, z] = inScoop(dipper, armOf('DipperLeft')!, 0);
      const [ex, , ez] = exitPoint([0, 0], worldSide(1, rotation), 0);
      expect(y).toBeCloseTo(levelHeight(2) + 2.79 + MARBLE_RADIUS, 2);
      expect(x * ez - z * ex).toBeCloseTo(0, 3);
      expect(x * ex + z * ez).toBeGreaterThan(0);
    }
  });

  it('carry the marble of a dipper down and come back', () => {
    const openings: [number, number][] = [
      [0, 0.27],
      [1, 2.79],
      [2, 0.27]
    ];
    const { points, rides } = through('DipperLeft', openings, 1, 2);
    expect(rides).toHaveLength(1);
    expect(points[rides[0].from][1]).toBeGreaterThan(points[rides[0].to][1] + 2);

    const arm = armOf('DipperLeft')!;
    const moves = [move(10, 14)];
    expect(armAngle(arm, moves, 9)).toBe(0);
    expect(armAngle(arm, moves, 12)).toBeCloseTo(arm.swing / 2);
    expect(armAngle(arm, moves, 14)).toBeCloseTo(arm.swing);
    expect(armAngle(arm, moves, 40)).toBeCloseTo(0);
  });

  it('lift a marble to the piece it goes to', () => {
    for (const [kind, entered, left] of [
      ['Lever', 3, 0],
      ['Cascade', 0, 3]
    ] as const) {
      const { points } = through(
        kind,
        [
          [entered, 0.27],
          [left, 3.55]
        ],
        entered,
        left
      );
      expect(points.at(-1)![1] - points[0][1]).toBeGreaterThan(2.5);
    }
  });

  it('turn a disc for a marble that falls through it only', () => {
    const [disc] = movingParts('Turntable');
    expect(poseOf(disc, [move(0, 4, 0, 1)], 9).angle).toBeCloseTo(-Math.PI / 3);
    expect(poseOf(disc, [move(0, 4, 0, 3)], 9).angle).toBeCloseTo(0);
  });

  it('point a chute at the way out and a flipper across the last one', () => {
    const [chute] = movingParts('MixerSameExits');
    expect(poseOf(chute, [move(0, 6, 0, 3), move(20, 26, 0, 5)], 30).angle).toBeCloseTo(
      (-4 * Math.PI) / 3
    );
    const [flipper] = movingParts('SwitchLeft');
    const left = poseOf(flipper, [move(0, 4, 0, 2)], 9).angle;
    const right = poseOf(flipper, [move(0, 4, 0, 2), move(8, 12, 0, 4)], 20).angle;
    expect(left).toBeCloseTo(-right);
  });

  it('stand the same however the time is reached', () => {
    const moves = [move(2, 5, 0, 2), move(9, 12, 0, 4)];
    for (const kind of ['Hammer', 'Elevator', 'Jumper', 'SwitchLeft', 'TipTube'])
      for (const part of movingParts(kind)) {
        const rest = poseOf(part, moves, 0);
        poseOf(part, moves, 50);
        expect(poseOf(part, moves, 0)).toEqual(rest);
      }
  });

  it('unroll a bridge ahead of the marble and leave it open', () => {
    const [first] = movingParts('Bridge') as Link[];
    const link = linkTo(first, { distance: 10.82, height: -0.45 });
    const moves = [move(10, 18), move(40, 48)];
    const rest = linkAngles(link, moves, 0);
    expect(rest.every((a) => a > 0.5)).toBe(true);
    for (let on = 0; on < 4; on++) {
      const now = linkAngles(link, moves, 10 + 2 * on);
      expect(now[0]).toBeCloseTo(link.lean);
      for (let i = 1; i <= on; i++) expect(now[i]).toBeCloseTo(0);
      if (on < 2) expect(now[3]).toBeCloseTo(rest[3]);
    }
    expect(linkAngles(link, moves, 30)).toEqual(linkAngles(link, moves, 45));
    expect(linkAngles(link, moves, 0)).toEqual(rest);
    // Its end lies where the marble rolls on.
    expect(link.pivot[1] + Math.sin(link.lean) * 4 * LINK_LENGTH * link.stretch).toBeCloseTo(-0.45);
  });

  it('wind a marble down a spiral', () => {
    const { points } = through(
      'ScrewLarge',
      [
        [0, 5.31],
        [3, 0.27]
      ],
      0,
      3
    );
    for (let i = 1; i < points.length; i++)
      expect(points[i][1]).toBeLessThanOrEqual(points[i - 1][1] + 1e-6);
    expect(points.length).toBeGreaterThan(60);
  });

  it('leave a catapult thrown', () => {
    const arm = armOf('Catapult')!;
    expect(armAngle(arm, [move(0, 4)], 99)).toBeCloseTo(arm.end!);
  });

  it('know when a marble gets somewhere', () => {
    const t = { delay: 3, pauses: [{ at: 5, length: 7 }], end: 30 };
    for (const at of [2, 5, 9]) expect(progress(t, 20, reached(t, at))).toBeCloseTo(at);
  });
});
