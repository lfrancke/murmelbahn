import { INVENTORY_VERSION, type Inventory } from '$lib/inventory';

/**
 * Inventories travel in the part of an address after the #, which browsers
 * never send to a server. Format: `boxes=1;starter_xxl*2,ext_tunnel;Curve-3`,
 * with a version, the sets and the corrections.
 */
const KEY = 'boxes=';
const FORMAT = 1;
const NAME = /^[A-Za-z0-9_]{1,60}$/;
const MAX_COUNT = 999;

const sorted = (counts: Record<string, number>) =>
  Object.entries(counts).sort(([a], [b]) => (a < b ? -1 : 1));

export function inventoryHash(inv: Inventory): string {
  const sets = sorted(inv.sets).map(([id, n]) => (n === 1 ? id : `${id}*${n}`));
  const corrections = sorted(inv.corrections).map(([p, n]) => (n > 0 ? `${p}+${n}` : `${p}${n}`));
  return `#${KEY}${FORMAT};${sets.join(',')};${corrections.join(',')}`;
}

/** The inventory in an address, or null when there is none to read. */
export function inventoryFromHash(hash: string): Inventory | null {
  let text: string;
  try {
    text = decodeURIComponent(hash.replace(/^#/, ''));
  } catch {
    return null;
  }
  if (!text.startsWith(KEY)) return null;
  const [version, sets = '', corrections = ''] = text.slice(KEY.length).split(';');
  if (Number(version) !== FORMAT) return null;
  const inv: Inventory = { version: INVENTORY_VERSION, sets: {}, corrections: {} };
  for (const item of sets.split(',').filter(Boolean)) {
    const [, id, n] = item.match(/^([^*]+)(?:\*(\d+))?$/) ?? [];
    const count = Number(n ?? 1);
    if (!id || !NAME.test(id) || count < 1 || count > MAX_COUNT) return null;
    inv.sets[id] = count;
  }
  for (const item of corrections.split(',').filter(Boolean)) {
    const [, part, n] = item.match(/^([A-Za-z0-9_]+)([+-]\d+)$/) ?? [];
    const count = Number(n);
    if (!part || !NAME.test(part) || !count || Math.abs(count) > MAX_COUNT) return null;
    inv.corrections[part] = count;
  }
  return Object.keys(inv.sets).length + Object.keys(inv.corrections).length > 0 ? inv : null;
}

export function addInventories(a: Inventory, b: Inventory): Inventory {
  const add = (x: Record<string, number>, y: Record<string, number>) => {
    const out = { ...x };
    for (const [k, n] of Object.entries(y)) {
      out[k] = (out[k] ?? 0) + n;
      if (out[k] === 0) delete out[k];
    }
    return out;
  };
  return {
    version: INVENTORY_VERSION,
    sets: add(a.sets, b.sets),
    corrections: add(a.corrections, b.corrections)
  };
}

export function sameInventory(a: Inventory, b: Inventory): boolean {
  return inventoryHash(a) === inventoryHash(b);
}
