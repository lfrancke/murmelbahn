import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { requestFit, swapLines, type Fit } from './fit';
import type { SceneResponse } from './scene/types';
import { buildSteps } from './scene/steps';

const { scene, marbles } = JSON.parse(
  readFileSync(new URL('../../e2e/fixtures/finish.scene.json', import.meta.url), 'utf8')
) as SceneResponse;
const fit: Fit = {
  code: 'A',
  title: '',
  status: 'partly',
  parts: {},
  scene,
  marbles,
  swaps: [
    { from: 'Spiral', counts: [1, 0] },
    { from: 'Curve', to: 'Cross', counts: [1, 1], tile: 0 },
    { from: 'Curve', to: 'Cross', counts: [1, 1], tile: 1 },
    { from: 'Transfer', also: [['Cross', 1]], to: 'StraightLarge', counts: [2, 1], rail: 0 },
    { from: 'FlexTube', to: 'StraightSmall', counts: [1, 1], rail: 0 }
  ]
};

describe('swaps as lines', () => {
  it('counts the same swap once and names the steps', () => {
    const steps = buildSteps(scene);
    const stepOf = (tile: number) => steps.findIndex((s) => s.tiles.includes(tile)) + 1;
    const lines = swapLines(fit, 'en');
    expect(lines.map((l) => [l.from, l.to, l.count])).toEqual([
      [[['Curve', 2]], 'Cross', 2],
      [
        [
          ['Transfer', 2],
          ['Cross', 1]
        ],
        'StraightLarge',
        1
      ],
      [[['Spiral', 1]], undefined, 0],
      [[['FlexTube', 1]], 'StraightSmall', 1]
    ]);
    expect(lines[0].steps).toEqual([...new Set([stepOf(0), stepOf(1)])].sort((a, b) => a - b));
    expect(lines[2].steps).toEqual([]);
    expect(lines[3].steps).toEqual([steps.findIndex((s) => s.rails.includes(0)) + 1]);
  });
});

describe('asking for swaps', () => {
  const inv = { version: 1, sets: { starter: 1 }, corrections: {} };
  const answering = (status: number) => async () => new Response(JSON.stringify(fit), { status });

  it('tells a busy server from too many requests', async () => {
    expect(await requestFit('A', inv, answering(200))).toHaveProperty('fit.code', 'A');
    expect(await requestFit('A', inv, answering(503))).toEqual({ failure: 'busy' });
    expect(await requestFit('A', inv, answering(429))).toEqual({ failure: 'tooMany' });
    expect(await requestFit('A', inv, answering(500))).toEqual({ failure: 'failed' });
  });
});
