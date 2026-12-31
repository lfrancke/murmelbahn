import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildSteps, stepItems } from './steps';
import type { SceneResponse } from './types';

const { scene } = JSON.parse(
  readFileSync(new URL('../../../e2e/fixtures/finish.scene.json', import.meta.url), 'utf8')
) as SceneResponse;

describe('build steps', () => {
  const steps = buildSteps(scene);
  const each = (of: 'tiles' | 'rails' | 'pillars' | 'layers' | 'walls') =>
    steps.flatMap((s) => s[of]).sort((a, b) => a - b);

  it('place everything exactly once', () => {
    for (const of of ['tiles', 'rails', 'pillars', 'layers', 'walls'] as const) {
      expect(each(of)).toEqual(scene[of].map((_, i) => i));
    }
  });

  it('stay short', () => {
    for (const s of steps) expect(s.placements.length).toBeLessThanOrEqual(5);
  });

  it('never go down in height', () => {
    const levels = steps.flatMap((s) => s.tiles.map((i) => scene.tiles[i].level));
    expect(levels).toEqual([...levels].sort((a, b) => a - b));
  });

  it('list each thing once, whatever the language', () => {
    const keys = (lang: 'en' | 'de') =>
      buildSteps(scene, lang).flatMap((s) => stepItems(scene, s, lang).map((i) => i.key));
    expect(new Set(keys('en')).size).toBe(keys('en').length);
    expect(keys('de')).toEqual(keys('en'));
  });

  it('name both ends of a rail', () => {
    const rails = steps.flatMap((s) => stepItems(scene, s)).filter((i) => i.key.startsWith('r'));
    expect(rails).toHaveLength(scene.rails.length);
    for (const r of rails) expect(r.detail).toMatch(/^from .+ to .+$/);
  });
});

describe('pieces on a double balcony', () => {
  const tile = (kind: string, cell: [number, number], level: number, more: object) => ({
    kind,
    cell,
    level,
    stackers: 0,
    rotation: 0,
    retainer: null,
    holder: 1,
    ...more
  });
  const tower: typeof scene = {
    ...scene,
    walls: [],
    rails: [],
    pillars: [],
    tiles: [
      tile('Curve', [0, -1], 18, { holder: 3, stackers: 3 }),
      tile('Curve', [0, 0], 15, { holder: 3 }),
      tile('DoubleBalcony', [0, 0], 14, { holder: 2, retainer: 3 }),
      tile('StackerTowerClosed', [0, 0], 0, { retainer: 2 })
    ]
  };

  it('come after the tower and the balcony', () => {
    const order = buildSteps(tower).flatMap((s) => s.tiles);
    expect(order).toEqual([3, 2, 1, 0]);
  });

  it('say that they stand on it, with stackers and without', () => {
    const on = buildSteps(tower).flatMap((s) => s.placements);
    expect(on.find((p) => p.tile === 1)?.stack).toMatch(/Double Balcony$/);
    expect(on.find((p) => p.tile === 0)?.stack).toMatch(/^1 large.*1 small.*Double Balcony$/);
  });
});
