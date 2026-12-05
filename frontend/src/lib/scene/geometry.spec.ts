import { describe, expect, it } from 'vitest';
import {
  CELL_RADIUS,
  EXIT_DISTANCE,
  cellCentre,
  exitPoint,
  layerCells,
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

describe('pieceLabel', () => {
  it('spells out kinds', async () => {
    const { pieceLabel } = await import('./names');
    expect(pieceLabel('CurveTunnel')).toBe('Curve Tunnel');
    expect(pieceLabel('KstMultiCatchDrop')).toBe('SkyTrax Multi Catch Drop');
    expect(pieceLabel('SomethingNew')).toBe('Something New');
  });
});
