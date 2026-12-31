import { cellCentre, layerCells } from './geometry';
import type { Scene } from './types';

type Cell = [number, number];

/** Letters of a column, as in a spreadsheet: A to Z, then AA. */
export function columnName(index: number): string {
  return (
    (index >= 26 ? columnName(Math.floor(index / 26) - 1) : '') +
    String.fromCharCode(65 + (index % 26))
  );
}

/** A line on the plan, x to the right and y down, in world units. */
export type Line = [number, number, number, number];

export interface PlateCell {
  cell: Cell;
  /** Only the lower half of the cell is there: the notched edge of a plate. */
  half: boolean;
}

export interface Grid {
  cells: PlateCell[];
  /** Outlines of the base plates. */
  borders: Line[];
  /** Name of a cell on the plan, such as "D7". */
  name(cell: Cell): string;
  columns: { name: string; x: number }[];
  /** Row numbers beside the first and the last column, which sit half a cell apart or level. */
  left: { name: string; y: number }[];
  right: { name: string; y: number }[];
  box: { x: number; y: number; width: number; height: number };
}

const SIDES: Cell[] = [
  [0, 1],
  [1, 0],
  [1, -1],
  [0, -1],
  [-1, 0],
  [-1, 1]
];

/** The edge of a cell towards its neighbour at `side`. */
function edge(cell: Cell, side: Cell): Line {
  const [x, z] = cellCentre(cell);
  const [dx, dz] = cellCentre(side);
  // Half way to the neighbour, and from there half an edge length each way.
  const [mx, mz] = [x + dx / 2, z + dz / 2];
  const [px, pz] = [-dz / Math.sqrt(12), dx / Math.sqrt(12)];
  return [mx - px, -(mz - pz), mx + px, -(mz + pz)];
}

const key = (c: Cell) => `${c[0]},${c[1]}`;
const next = (c: Cell, side: Cell): Cell => [c[0] + side[0], c[1] + side[1]];

/** The outline around a group of cells. */
export function outline(cells: Cell[]): Line[] {
  const own = new Set(cells.map(key));
  return cells.flatMap((c) =>
    SIDES.filter((s) => !own.has(key(next(c, s)))).map((s) => edge(c, s))
  );
}

/** Everything a plan on paper needs to name and find a cell. */
export function planGrid(scene: Scene): Grid {
  const plates = scene.layers.filter((l) => l.kind === 'BaseLayerPiece' || l.kind === 'BaseLayer');
  // The plate each half of a cell belongs to; two plates can share a cell.
  const owners = new Map<string, { cell: Cell; low?: number; high?: number }>();
  const at = (cell: Cell) => {
    const found = owners.get(key(cell)) ?? { cell };
    owners.set(key(cell), found);
    return found;
  };
  const above = new Map(plates.map((p, i) => [key(p.cell), i]));
  plates.forEach((p, i) => {
    const { cells, half } = layerCells(p.kind, p.cell, new Set());
    for (const c of cells) {
      const owner = at(next(p.cell, c));
      owner.low = owner.high = i;
    }
    for (const c of half) {
      const owner = at(next(p.cell, c));
      owner.low = i;
      owner.high ??= above.get(key([p.cell[0], p.cell[1] + 5]));
    }
  });

  const borders: Line[] = [];
  const drawn = new Set<string>();
  for (const { cell, low, high } of owners.values()) {
    if (low !== high) {
      const [x, z] = cellCentre(cell);
      borders.push([x - 2.5, -z, x + 2.5, -z]);
    }
    for (const side of SIDES) {
      const other = next(cell, side);
      const up = cellCentre(side)[1] > 0;
      const mine = up ? high : low;
      const neighbour = owners.get(key(other));
      const theirs = up ? neighbour?.low : neighbour?.high;
      if (mine === theirs || drawn.has(`${key(other)}|${key(cell)}`)) continue;
      drawn.add(`${key(cell)}|${key(other)}`);
      borders.push(edge(cell, side));
    }
  }

  const all: Cell[] = [
    ...[...owners.values()].map((o) => o.cell),
    ...scene.tiles.map((t) => t.cell),
    ...scene.pillars.map((p) => p.cell)
  ];
  if (all.length === 0) all.push([0, 0]);
  const columns = all.map((c) => c[0]);
  const [first, last] = [Math.min(...columns), Math.max(...columns)];
  // Neighbouring columns sit half a cell apart, so heights count in halves.
  const halves = (c: Cell) => 2 * c[1] + c[0];
  const top = Math.max(...all.map(halves));
  const bottom = Math.min(...all.map(halves));
  const rowOf = (c: Cell) => Math.floor((top - halves(c)) / 2) + 1;
  const rowsBeside = (q: number) => {
    const rows = [];
    for (let h = top - (Math.abs(top - q) % 2); h >= bottom; h -= 2) {
      const cell: Cell = [q, (h - q) / 2];
      rows.push({ name: String(rowOf(cell)), y: -cellCentre(cell)[1] });
    }
    return rows;
  };
  const [x0] = cellCentre([first, 0]);
  const [x1] = cellCentre([last, 0]);
  const y0 = -cellCentre([0, top / 2])[1];
  const y1 = -cellCentre([0, bottom / 2])[1];
  return {
    cells: [...owners.values()].map((o) => ({ cell: o.cell, half: o.high === undefined })),
    borders,
    name: (c) => `${columnName(c[0] - first)}${rowOf(c)}`,
    columns: Array.from({ length: last - first + 1 }, (_, i) => ({
      name: columnName(i),
      x: cellCentre([first + i, 0])[0]
    })),
    left: rowsBeside(first),
    right: rowsBeside(last),
    box: { x: x0 - 2.5, y: y0 - 2.2, width: x1 - x0 + 5, height: y1 - y0 + 4.4 }
  };
}
