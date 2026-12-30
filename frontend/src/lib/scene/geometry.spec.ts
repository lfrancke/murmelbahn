import { describe, expect, it } from 'vitest';
import {
  CELL_RADIUS,
  EXIT_DISTANCE,
  cellCentre,
  exitPoint,
  layerCells,
  HOLE_DISTANCE,
  marblePath,
  sideDirection,
  worldSide
} from './geometry';
import type { Scene } from './types';

describe('geometry', () => {
  it('puts neighbouring cells one cell width apart', () => {
    const [x, z] = cellCentre([1, 0]);
    expect(Math.hypot(x, z)).toBeCloseTo(CELL_RADIUS * Math.sqrt(3));
  });

  it('points side 0 at the neighbour (0, -1)', () => {
    const [dx, dz] = sideDirection(0);
    expect(dx).toBeCloseTo(0);
    expect(dz).toBeLessThan(0);
  });

  it('places exits on the cell edge', () => {
    const [x, , z] = exitPoint([0, 0], 2, 0);
    expect(Math.hypot(x, z)).toBeCloseTo(EXIT_DISTANCE);
  });

  it('turns local sides against the rotation', () => {
    expect(worldSide(0, 1)).toBe(5);
    expect(worldSide(4, 2)).toBe(2);
  });

  it('completes half slots only next to another plate', () => {
    expect(layerCells('BaseLayerPiece', [0, 0], new Set()).cells).toHaveLength(27);
    expect(layerCells('BaseLayerPiece', [0, 0], new Set(['0,5'])).cells).toHaveLength(30);
    expect(layerCells('LargeLayer', [0, 0], new Set()).cells).toHaveLength(19);
    expect(layerCells('SmallLayer', [0, 0], new Set()).cells).toHaveLength(7);
  });

  it('runs a marble from a start through the next tile', () => {
    const scene: Scene = {
      version: 3,
      layers: [],
      tiles: [
        {
          kind: 'Starter',
          cell: [0, 0],
          level: 10,
          stackers: 10,
          rotation: 0,
          retainer: null,
          holder: 1
        },
        {
          kind: 'Curve',
          cell: [0, -1],
          level: 9,
          stackers: 9,
          rotation: 0,
          retainer: null,
          holder: 1
        }
      ],
      pillars: [],
      walls: [],
      rails: [],
      connectors: [],
      exits: {
        Starter: [{ side: 0, height: 0.27, railable: true, skytrax_rails: false }],
        Curve: [
          { side: 3, height: 0.27, railable: true, skytrax_rails: false },
          { side: 5, height: 0.27, railable: true, skytrax_rails: false }
        ]
      },
      grooves: { Curve: [[3, 5]] }
    };
    const path = marblePath(scene, {
      start: 0,
      run: {
        outcome: 'Lost',
        steps: [
          { tile: 0, entered: null, left: 0 },
          { tile: 1, entered: 3, left: 5 }
        ]
      }
    });
    expect(path.length).toBeGreaterThan(4);
    expect(path[0][1]).toBeGreaterThan(path[path.length - 1][1]);
  });
});

describe('a marble in a SkyTrax spiral', () => {
  const tile = (kind: string, level: number) => ({ kind, cell: [0, 0], level, exits: [] });
  const scene = {
    tiles: [tile('KstSpiral240CatchL', 8), tile('KstCurveCatch', 0)],
    rails: [],
    exits: {}
  } as unknown as Scene;

  it('rolls round to the hole, falls straight down and leaves by the landing spot', () => {
    const path = marblePath(scene, {
      start: 0,
      run: {
        outcome: 'Lost',
        steps: [
          { tile: 0, entered: 3, left: null, hole: 1 },
          { tile: 1, entered: null, left: 1 }
        ]
      }
    } as Parameters<typeof marblePath>[1]);
    const [dx, dz] = sideDirection(1);
    const spot = path.filter(
      (p) => Math.hypot(p[0] - dx * HOLE_DISTANCE, p[2] - dz * HOLE_DISTANCE) < 1e-6
    );
    expect(new Set(spot.map((p) => p[1])).size).toBe(2);
    // The way goes over the left, past sides 4, 5 and 0.
    expect(Math.min(...path.map((p) => p[0]))).toBeLessThan(-1);
    const end = exitPoint([0, 0], 1, 0);
    expect(path[path.length - 1][0]).toBeCloseTo(end[0]);
    expect(path[path.length - 1][2]).toBeCloseTo(end[2]);
  });
});

describe('pieceLabel', () => {
  it('spells out kinds', async () => {
    const { pieceLabel } = await import('./names');
    expect(pieceLabel('CurveTunnel')).toBe('Curve Tunnel');
    expect(pieceLabel('KstMultiCatchDrop')).toBe('SkyTrax Multi Catch Drop');
    expect(pieceLabel('SomethingNew')).toBe('Something New');
  });
});

describe('marbleLines', () => {
  it('describes finished, released and stopped marbles', async () => {
    const { marbleLines } = await import('./route');
    const tile = (kind: string, cell: [number, number]) => ({
      kind,
      cell,
      level: 0,
      stackers: 0,
      rotation: 0,
      retainer: null,
      holder: 1
    });
    const lines = marbleLines({
      code: 'X',
      title: '',
      scene: {
        version: 5,
        layers: [],
        tiles: [tile('Starter', [0, 0]), tile('Splash', [0, -1]), tile('Turntable', [1, -1])],
        pillars: [],
        walls: [],
        rails: [],
        connectors: [],
        exits: {},
        grooves: {}
      },
      marbles: [
        {
          start: 0,
          run: {
            outcome: 'Released',
            steps: [
              { tile: 0, entered: null, left: 0 },
              { tile: 1, entered: 3, left: null }
            ],
            released_by: null
          }
        },
        {
          start: 1,
          run: {
            outcome: 'Blocked',
            steps: [
              { tile: 1, entered: null, left: 2 },
              { tile: 2, entered: 5, left: null }
            ],
            stop: { reason: 'NotModelled', kind: 'Turntable' },
            released_by: 0
          }
        }
      ]
    });
    expect(lines[0]).toMatchObject({ label: 'Marble 1', ok: true });
    expect(lines[0].outcome).toContain('Splash');
    expect(lines[1].label).toBe('Released by the Splash,');
    expect(lines[1].outcome).toBe(
      'our simulation loses this marble here: the marble reaches the Turntable, which is not modelled.'
    );
    expect(lines[1].ok).toBe(false);
  });
});

describe('statusText', () => {
  it('counts marbles and speaks of the simulation', async () => {
    const { statusText } = await import('./route');
    const base = {
      starts: 1,
      restsIn: null,
      endless: false,
      reason: null,
      rollable: true,
      courseReason: null,
      triggers: 0,
      resting: 0
    };
    expect(statusText({ ...base, finished: 2, total: 4 })).toEqual({
      text: '2 of 4 marbles reach the finish in our simulation, 2 get lost.',
      result: 'some'
    });
    expect(statusText({ ...base, finished: 1, total: 1 })?.text).toBe(
      'The marble reaches the finish in our simulation.'
    );
    const lost = statusText({ ...base, finished: 0, total: 1, reason: 'A rail ends here.' });
    expect(lost).toEqual({
      text: 'Our simulation loses the marble before the finish: a rail ends here.',
      result: 'none'
    });
    const own = 'This course has no finish.';
    expect(statusText({ ...base, starts: 0, finished: 0, total: 0, courseReason: own })?.text).toBe(
      own
    );
    expect(statusText({ ...base, finished: 0, total: 1, endless: true })).toEqual({
      text: 'In our simulation the marble runs in an endless loop: a battery lift takes it back up.',
      result: 'all'
    });
  });

  it('counts marbles that release others as not lost', async () => {
    const { statusText } = await import('./route');
    const base = {
      starts: 1,
      restsIn: null,
      endless: false,
      reason: null,
      rollable: true,
      courseReason: null,
      resting: 0
    };
    expect(statusText({ ...base, finished: 1, total: 5, triggers: 4 })).toEqual({
      text: 'In our simulation none of the 5 marbles gets lost, 1 reaches the finish.',
      result: 'all'
    });
    expect(statusText({ ...base, finished: 2, total: 5, triggers: 1 })?.text).toBe(
      '2 of 5 marbles reach the finish in our simulation, 2 get lost.'
    );
    expect(statusText({ ...base, finished: 1, total: 5, triggers: 4 }, 'de')?.text).toBe(
      'In unserer Simulation geht keine der 5 Kugeln verloren, 1 erreicht das Ziel.'
    );
  });
});

describe('stopReason', () => {
  it('reads every stop the backend sends, tagged by reason', async () => {
    const { stopReason } = await import('./route');
    const shapes = [
      JSON.parse('{"reason":"NotModelled","kind":"Catapult"}'),
      JSON.parse('{"reason":"RestBeforeFinish","kind":"Catch"}'),
      JSON.parse('{"reason":"NothingAttached","side":2}'),
      JSON.parse('{"reason":"HeightMismatch","side":3}'),
      JSON.parse('{"reason":"RailEnd"}'),
      JSON.parse('{"reason":"Fall"}'),
      JSON.parse('{"reason":"Loop"}'),
      JSON.parse('{"reason":"StuckOnTrampoline","kind":"Trampolin0"}'),
      JSON.parse('{"reason":"Waiting","kind":"TipTube"}')
    ];
    const texts = shapes.map((s) => stopReason(s));
    expect(texts[0]).toContain('Catapult');
    expect(texts[1]).toContain('Catch');
    expect(new Set(texts).size).toBe(shapes.length);
    expect(texts.every((t) => t !== 'The marble stops here.')).toBe(true);
  });
});

describe('marbleResults', () => {
  it('says each result once, with the marbles it is true for', async () => {
    const { marbleResults } = await import('./route');
    const tile = (kind: string) => ({
      kind,
      cell: [0, 0] as [number, number],
      level: 0,
      stackers: 0,
      rotation: 0,
      retainer: null,
      holder: 1
    });
    const run = (
      outcome: 'Finished' | 'Released' | 'Lost',
      sequence: number,
      released_by: number | null,
      last: number
    ) => ({
      outcome,
      sequence,
      released_by,
      steps: [{ tile: last, entered: null, left: null }]
    });
    const results = marbleResults({
      code: 'X',
      title: '',
      scene: {
        version: 6,
        layers: [],
        tiles: [tile('Starter'), tile('Splash'), tile('GoalBasin'), tile('Starter')],
        pillars: [],
        walls: [],
        rails: [],
        connectors: [],
        exits: {},
        grooves: {}
      },
      marbles: [
        { start: 0, run: run('Released', 0, null, 1) },
        { start: 1, run: run('Finished', 0, 0, 2) },
        { start: 0, run: run('Finished', 1, null, 2) },
        { start: 3, run: run('Lost', 0, null, 3) },
        { start: 3, run: run('Finished', 1, null, 2) }
      ]
    });
    expect(results.map((r) => [r.text, r.ok, r.marbles])).toEqual([
      ['Drops into the Splash and releases its marbles', true, [0]],
      ['Released by the Splash, reaches the finish', true, [1]],
      ['2 marbles reach the finish', true, [2, 4]],
      ['Our simulation loses this marble at the Starter', false, [3]]
    ]);
  });
});

describe('flights', () => {
  it('draws an arc from the launch edge down to the landing piece', async () => {
    const { marblePath } = await import('./geometry');
    const exits = [
      { side: 0, height: 0.27, railable: true, skytrax_rails: false },
      { side: 3, height: 0.27, railable: true, skytrax_rails: false }
    ];
    const scene = {
      version: 7,
      layers: [],
      tiles: [
        {
          kind: 'Starter',
          cell: [0, 0],
          level: 10,
          stackers: 10,
          rotation: 0,
          retainer: null,
          holder: 1
        },
        {
          kind: 'GoalBasin',
          cell: [0, -1],
          level: 0,
          stackers: 0,
          rotation: 3,
          retainer: null,
          holder: 1
        }
      ],
      pillars: [],
      walls: [],
      rails: [],
      connectors: [],
      exits: { Starter: exits, GoalBasin: exits },
      grooves: {}
    } as unknown as import('./types').Scene;
    const path = marblePath(scene, {
      start: 0,
      run: {
        outcome: 'Finished',
        steps: [
          { tile: 0, entered: null, left: 0, flight: true },
          { tile: 1, entered: 3, left: null }
        ]
      }
    });
    const heights = path.map((p) => p[1]);
    // Starts high, ends low, and never climbs on the way down.
    expect(heights[0]).toBeGreaterThan(heights[heights.length - 1]);
    for (let k = 1; k < heights.length; k++)
      expect(heights[k]).toBeLessThanOrEqual(heights[k - 1] + 1e-6);
  });
});

describe('piece models', () => {
  it('are built to the measures the site draws with', async () => {
    const { readFileSync } = await import('node:fs');
    const geometry = await import('./geometry');
    const dimensions = JSON.parse(readFileSync('src/lib/scene/dimensions.json', 'utf8'));
    expect(dimensions).toMatchObject({
      cellRadius: geometry.CELL_RADIUS,
      exitDistance: geometry.EXIT_DISTANCE,
      smallStacker: geometry.SMALL_STACKER,
      marbleRadius: geometry.MARBLE_RADIUS,
      towerStackers: geometry.TOWER_STACKERS,
      holeDistance: geometry.HOLE_DISTANCE
    });
  });

  it('decode to closed, sensible shapes', async () => {
    const { readFileSync, readdirSync } = await import('node:fs');
    const { decodeModel } = await import('./models');
    const dir = 'src/lib/scene/models';
    const files = readdirSync(dir);
    expect(files.length).toBeGreaterThan(100);
    let bytes = 0;
    for (const file of files) {
      const data = readFileSync(`${dir}/${file}`);
      bytes += data.length;
      const model = decodeModel(new Uint8Array(data));
      expect(model.levels, file).toHaveLength(2);
      expect(model.height, file).toBeGreaterThan(0.1);
      for (const parts of model.levels)
        for (const p of parts) {
          expect(p.role, file).toBeDefined();
          expect(Math.max(...p.index), file).toBeLessThan(p.positions.length / 3);
          // Rails lie along x, balconies reach over their cell, every other
          // piece stays in it.
          if (!/^Rail|Balcony/.test(file))
            for (let i = 0; i < p.positions.length; i += 3)
              expect(Math.hypot(p.positions[i], p.positions[i + 2]), file).toBeLessThan(2.51);
        }
    }
    expect(bytes).toBeLessThan(4_500_000);
  });
});

describe('arcPoints', () => {
  it('leaves both sides of a tile at a right angle', async () => {
    const { arcPoints, exitPoint, sideDirection } = await import('./geometry');
    for (const [a, b] of [
      [0, 1],
      [0, 2],
      [5, 1]
    ]) {
      const from = exitPoint([2, -1], a, 0.3);
      const to = exitPoint([2, -1], b, 0.6);
      const [cx, , cz] = exitPoint([2, -1], 0, 0).map(
        (v, i) => v - [...sideDirection(0)][i ? 1 : 0] * (i === 1 ? 0 : 2.1)
      );
      const points = arcPoints(from, to, [cx, 0, cz], 24);
      points[0].forEach((v, i) => expect(v).toBeCloseTo(from[i]));
      points[24].forEach((v, i) => expect(v).toBeCloseTo(to[i]));
      const [dx, dz] = sideDirection(a);
      const step = [points[1][0] - points[0][0], points[1][2] - points[0][2]];
      const inwards = -(step[0] * dx + step[1] * dz) / Math.hypot(...step);
      expect(inwards).toBeGreaterThan(0.99);
    }
  });
});
