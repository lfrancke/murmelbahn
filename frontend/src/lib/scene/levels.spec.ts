import { describe, expect, it } from 'vitest';
import { SMALL_STACKER, levelHeight } from './geometry';
import {
  hiddenAround,
  hiddenBy,
  levelFor,
  levelsOf,
  railHeight,
  wayHeights,
  type Follow
} from './levels';
import type { Scene, SceneRail } from './types';

/** Pieces side by side at each of the given heights, all floors over each other. */
function floors(heights: Record<number, number>): Scene {
  return {
    version: 11,
    layers: [],
    tiles: Object.entries(heights).flatMap(([level, count]) =>
      Array.from({ length: count }, (_, i) => ({
        kind: 'Curve',
        cell: [i, 0] as [number, number],
        level: Number(level),
        stackers: 0,
        rotation: 0,
        retainer: null,
        holder: 1
      }))
    ),
    pillars: [],
    walls: [],
    rails: [],
    connectors: [],
    exits: {},
    grooves: {}
  };
}

describe('levels', () => {
  it('has one level per floor', () => {
    expect(levelsOf(floors({ 0: 10, 14: 10, 28: 10 }))).toEqual([0, 14, 28]);
  });

  it('puts close heights on one level, named after the highest', () => {
    expect(levelsOf(floors({ 0: 8, 1: 3, 2: 4, 14: 6, 15: 2, 17: 3 }))).toEqual([2, 17]);
  });

  it('keeps many heights to a few levels', () => {
    const heights = Object.fromEntries(Array.from({ length: 60 }, (_, i) => [i, 4]));
    const levels = levelsOf(floors(heights));
    expect(levels.length).toBeGreaterThan(3);
    expect(levels.length).toBeLessThanOrEqual(7);
    expect(levels[levels.length - 1]).toBe(59);
  });

  it('gives a lone high piece no level of its own', () => {
    expect(levelsOf(floors({ 0: 8, 14: 8, 24: 1 }))).toEqual([0, 24]);
  });

  it('leaves out courses in which nothing covers much', () => {
    expect(levelsOf(floors({}))).toEqual([]);
    expect(levelsOf(floors({ 0: 10, 2: 5, 4: 5 }))).toEqual([]);
    const slope = floors({ 0: 6 });
    slope.tiles.forEach((t, i) => Object.assign(t, { cell: [i * 3, 0], level: i * 7 }));
    expect(levelsOf(slope)).toEqual([]);
  });

  it('finds the level that shows a height', () => {
    expect([0, 2, 3, 17, 40].map((h) => levelFor([2, 17], h))).toEqual([1, 1, 2, 2, 2]);
  });
});

describe('what a cut hides', () => {
  it('shows or hides a piece whole when it rests', () => {
    const cut = { height: 14, band: 1 };
    expect([0, 14, 15, 28].map((h) => hiddenBy(cut, h))).toEqual([0, 0, 1, 1]);
  });

  it('counts a rail by the piece at its upper end', () => {
    const scene = floors({ 0: 1 });
    scene.tiles.push({ ...scene.tiles[0], cell: [3, 0], level: 14 });
    scene.tiles.push({ ...scene.tiles[0], cell: [3, 0], level: 28 });
    const rail: SceneRail = {
      kind: 'Straight',
      length: 'Medium',
      ends: [
        { cell: [0, 0], side: 1, point: [0, 0.27, 0] },
        { cell: [3, 0], side: 4, point: [9, levelHeight(14) + 0.27, 0] }
      ]
    };
    expect(railHeight(scene, rail)).toBe(14);
  });

  it('knows the height of the piece at every point of a way', () => {
    const scene = floors({ 0: 1, 7: 1 });
    expect(wayHeights(scene, [{ tile: 1 }, { tile: 0 }], [0, 3], 5)).toEqual([7, 7, 7, 0, 0]);
  });
});

describe('what following a marble hides', () => {
  // The camera looks along x from above.
  const follow: Follow = { amount: 1, marble: [0, 0.7, 0], height: 0, eye: [40, 40, 0] };

  it('clears what is over the marble', () => {
    expect(hiddenAround(follow, 0, 0, 14)).toBe(1);
  });

  it('clears what is between the marble and the camera', () => {
    expect(hiddenAround(follow, 20, 0, 20 / SMALL_STACKER)).toBe(1);
  });

  it('leaves the rest: beside the line, behind the marble and as low as it', () => {
    expect(hiddenAround(follow, 20, 12, 20 / SMALL_STACKER)).toBe(0);
    expect(hiddenAround(follow, -20, 0, 14)).toBe(0);
    expect(hiddenAround(follow, 0, 0, 2)).toBe(0);
  });

  it('hides nothing when no marble is followed', () => {
    expect(hiddenAround({ ...follow, amount: 0 }, 0, 0, 14)).toBe(0);
  });
});
