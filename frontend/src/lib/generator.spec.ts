import { describe, expect, it } from 'vitest';
import { decodeParams, encodeParams, paramsFromInventory } from './generator';

describe('generator params', () => {
  it('round-trips through the permalink encoding', () => {
    const p = paramsFromInventory(
      { version: 1, sets: { starter_xxl: 2 }, corrections: { Curve: -1 } },
      ['SwitchLeft', 'Cross'],
      'large',
      123456789
    );
    expect(decodeParams(encodeParams(p))).toEqual({ ...p, required: ['Cross', 'SwitchLeft'] });
  });

  it('rejects foreign links and fills defaults', () => {
    expect(decodeParams('not-base64!')).toBeNull();
    const minimal = encodeParams({ inventory: { sets: {}, corrections: {} }, required: [] });
    expect(decodeParams(minimal)?.size).toBe('medium');
    expect(decodeParams(minimal)?.seed).toBeUndefined();
  });

  it('keeps the generator version of a link', () => {
    const p = { v: 1, inventory: { sets: { starter: 1 }, corrections: {} }, required: [], seed: 5 };
    expect(decodeParams(encodeParams(p))?.v).toBe(1);
  });

  it('keeps the engine and the xl size of a link', () => {
    const base = { inventory: { sets: { starter: 1 }, corrections: {} }, required: [], seed: 5 };
    const back = decodeParams(encodeParams({ ...base, engine: 6, size: 'xl' }));
    expect(back?.engine).toBe(6);
    expect(back?.size).toBe('xl');
    expect(decodeParams(encodeParams(base))?.engine).toBeUndefined();
  });
});

describe('ownedCount', () => {
  it('counts the tiles the parts allow', async () => {
    const { ownedCount } = await import('./generator');
    expect(ownedCount({ Curve: 7 }, ['Curve'])).toBe(7);
    expect(ownedCount({ Curve: 7 }, ['Cross'])).toBe(0);
    expect(ownedCount({ A: 5, B: 1 }, ['A', 'A', 'B'])).toBe(1);
    expect(ownedCount({ Curve: 7 }, [])).toBe(0);
  });
});

describe('paramsFromInventory', () => {
  it('names the engine so links reproduce when the default changes', async () => {
    const { paramsFromInventory, decodeParams, encodeParams, DEFAULT_ENGINE } =
      await import('./generator');
    const p = paramsFromInventory({ version: 1, sets: { a: 1 }, corrections: {} }, [], 'xxl', 7);
    expect(p.engine).toBe(DEFAULT_ENGINE);
    expect(decodeParams(encodeParams(p))).toMatchObject({ engine: DEFAULT_ENGINE, size: 'xxl' });
  });
});

describe('engineOf', () => {
  it('follows the link, then old links to v5, then the server default', async () => {
    const { engineOf, paramsFromInventory } = await import('./generator');
    const inv = { sets: {}, corrections: {} };
    expect(engineOf({ inventory: inv, required: [], engine: 6 }, 5)).toBe(6);
    expect(engineOf({ inventory: inv, required: [], v: 5 }, 6)).toBe(5);
    expect(engineOf({ inventory: inv, required: [] }, 5)).toBe(5);
    expect(engineOf(null, 5)).toBe(5);
    const p = paramsFromInventory({ version: 1, sets: {}, corrections: {} }, [], 'small', 1, 5);
    expect(p.engine).toBe(5);
  });
});
