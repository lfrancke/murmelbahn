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
});
