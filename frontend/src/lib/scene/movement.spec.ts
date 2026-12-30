import { describe, expect, it } from 'vitest';
import { exitPoint, levelHeight, MARBLE_RADIUS, marbleWay, worldSide } from './geometry';
import { armAngle, armOf, inScoop, knobHeight, movingModel } from './movement';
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

describe('moving parts', () => {
  it('turn where the models are built to turn', async () => {
    const { readFileSync } = await import('node:fs');
    const { pivots } = JSON.parse(readFileSync('../tools/tiles/dimensions.json', 'utf8'));
    for (const kind of ['Catapult', 'DipperLeft', 'DipperRight']) {
      const arm = armOf(kind)!;
      expect(pivots[arm.model]).toEqual(arm.pivot);
    }
    expect(pivots[movingModel('Starter')!][1]).toBe(knobHeight([], 0));
    expect(movingModel('Curve')).toBeNull();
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
    const scene = {
      tiles: [tile('DipperLeft')],
      exits: {
        DipperLeft: [
          { side: 0, height: 0.27 },
          { side: 1, height: 2.79 },
          { side: 2, height: 0.27 }
        ]
      },
      grooves: {},
      layers: [],
      pillars: [],
      walls: [],
      rails: []
    } as unknown as Scene;
    const run = (entered: number, left: number) =>
      marbleWay(scene, {
        start: 0,
        run: { steps: [{ tile: 0, entered, left }] }
      } as unknown as Marble);
    const { points, carried } = run(1, 2);
    expect(carried).toHaveLength(1);
    expect(points[carried[0].from][1]).toBeGreaterThan(points[carried[0].to][1] + 2);
    // Along the low curve the scoop has nothing to do.
    expect(run(0, 2).carried).toEqual([]);

    const arm = armOf('DipperLeft')!;
    const moves = [{ from: 10, to: 14 }];
    expect(armAngle(arm, moves, 9)).toBe(0);
    expect(armAngle(arm, moves, 12)).toBeCloseTo(arm.swing / 2);
    expect(armAngle(arm, moves, 14)).toBeCloseTo(arm.swing);
    expect(armAngle(arm, moves, 40)).toBeCloseTo(0);
  });

  it('leave a catapult thrown', () => {
    const arm = armOf('Catapult')!;
    expect(armAngle(arm, [{ from: 0, to: 4 }], 99)).toBeCloseTo(arm.end!);
  });

  it('know when a marble gets somewhere', () => {
    const t = { delay: 3, pauses: [{ at: 5, length: 7 }], end: 30 };
    for (const at of [2, 5, 9]) expect(progress(t, 20, reached(t, at))).toBeCloseTo(at);
  });
});
