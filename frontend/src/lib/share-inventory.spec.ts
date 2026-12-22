import { describe, it, expect } from 'vitest';
import { addInventories, inventoryFromHash, inventoryHash, sameInventory } from './share-inventory';

const inv = {
  version: 1,
  sets: { starter_xxl: 2, ext_tunnel: 1 },
  corrections: { Curve: -3, Cannon: 1 }
};

describe('shared inventory', () => {
  it('survives the trip through an address', () => {
    const hash = inventoryHash(inv);
    expect(hash).toBe('#boxes=1;ext_tunnel,starter_xxl*2;Cannon+1,Curve-3');
    expect(inventoryFromHash(hash)).toEqual(inv);
    // Messengers may escape the separators.
    expect(inventoryFromHash('#' + encodeURIComponent(hash.slice(1)))).toEqual(inv);
  });

  it('refuses anything it did not write', () => {
    for (const bad of [
      '',
      '#build',
      '#boxes=2;starter;',
      '#boxes=1;;',
      '#boxes=1;starter*0;',
      '#boxes=1;starter*99999;',
      '#boxes=1;<img>;',
      '#boxes=1;starter;Curve',
      '#boxes=1;%E0%A4%A'
    ])
      expect(inventoryFromHash(bad), bad).toBeNull();
  });

  it('adds one inventory to another', () => {
    const sum = addInventories(inv, {
      version: 1,
      sets: { starter_xxl: 1, starter: 1 },
      corrections: { Curve: 3 }
    });
    expect(sum.sets).toEqual({ starter_xxl: 3, ext_tunnel: 1, starter: 1 });
    expect(sum.corrections).toEqual({ Cannon: 1 });
    expect(sameInventory(inv, structuredClone(inv))).toBe(true);
    expect(sameInventory(inv, sum)).toBe(false);
  });
});
