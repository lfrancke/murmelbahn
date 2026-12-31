import { describe, expect, it } from 'vitest';
import { columnName, outline, planGrid } from './grid';
import type { Scene, SceneLayer, SceneTile } from './types';

const plate = (id: number, cell: [number, number]): SceneLayer => ({
  id,
  kind: 'BaseLayerPiece',
  cell,
  lower: 0,
  upper: 0
});
const scene = (layers: SceneLayer[], cells: [number, number][] = []): Scene => ({
  version: 11,
  layers,
  tiles: cells.map((cell): SceneTile => ({
    kind: 'Curve',
    cell,
    level: 0,
    stackers: 0,
    rotation: 0,
    retainer: null,
    holder: 0
  })),
  pillars: [],
  walls: [],
  rails: [],
  connectors: [],
  exits: {},
  grooves: {}
});

describe('planGrid', () => {
  it('names columns like a spreadsheet', () => {
    expect([0, 25, 26, 52].map(columnName)).toEqual(['A', 'Z', 'AA', 'BA']);
  });

  it('gives every cell its own name', () => {
    const grid = planGrid(scene([plate(0, [0, 0]), plate(1, [0, 5]), plate(2, [6, -3])]));
    const names = grid.cells.map((c) => grid.name(c.cell));
    expect(new Set(names).size).toBe(names.length);
  });

  it('counts rows downwards from the top of the plan', () => {
    const grid = planGrid(
      scene(
        [],
        [
          [0, 0],
          [0, 1],
          [1, 0]
        ]
      )
    );
    expect(grid.name([0, 1])).toBe('A1');
    expect(grid.name([0, 0])).toBe('A2');
    expect(grid.name([1, 0])).toBe('B1');
  });

  it('labels a row beside the cell that carries its number', () => {
    const grid = planGrid(scene([plate(0, [0, 0])]));
    expect(grid.left.map((r) => r.name)).toEqual(['1', '2', '3', '4', '5']);
    expect(grid.left[0].y).toBeLessThan(grid.left[1].y);
  });

  it('leaves half cells only at the free edge of a plate', () => {
    const half = (s: Scene) => planGrid(s).cells.filter((c) => c.half).length;
    expect(half(scene([plate(0, [0, 0])]))).toBe(3);
    expect(half(scene([plate(0, [0, 0]), plate(1, [0, 5])]))).toBe(3);
  });

  it('works without any piece', () => {
    expect(planGrid(scene([])).name([0, 0])).toBe('A1');
  });

  it('draws one line per free side of a group of cells', () => {
    expect(outline([[0, 0]])).toHaveLength(6);
    expect(
      outline([
        [0, 0],
        [1, 0]
      ])
    ).toHaveLength(10);
  });
});
