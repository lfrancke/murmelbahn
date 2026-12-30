import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FAVOURITES_KEY, favourites, parseFavourites } from './favourites.svelte';

function storage(broken = false) {
  const data = new Map<string, string>();
  const fail = () => {
    throw new DOMException('denied', 'SecurityError');
  };
  return {
    data,
    getItem: broken ? fail : (k: string) => data.get(k) ?? null,
    setItem: broken ? fail : (k: string, v: string) => void data.set(k, v)
  };
}

const reset = () => {
  favourites.codes.clear();
  favourites.blocked = false;
};
beforeEach(reset);
afterEach(() => vi.unstubAllGlobals());

describe('favourites', () => {
  it('reads only codes from what is stored', () => {
    expect(parseFavourites(null)).toEqual([]);
    expect(parseFavourites('{oops')).toEqual([]);
    expect(parseFavourites('[1,2]')).toEqual([]);
    expect(parseFavourites('{"codes":"W9M3TKXB26"}')).toEqual([]);
    expect(parseFavourites('{"codes":["W9M3TKXB26",7,"<b>","W9M3TKXB26","PIY8D8HQN4"]}')).toEqual([
      'W9M3TKXB26',
      'PIY8D8HQN4'
    ]);
  });

  it('stores the newest first and forgets on the second press', () => {
    const s = storage();
    vi.stubGlobal('localStorage', s);
    favourites.toggle('W9M3TKXB26');
    favourites.toggle('PIY8D8HQN4');
    expect(parseFavourites(s.data.get(FAVOURITES_KEY)!)).toEqual(['PIY8D8HQN4', 'W9M3TKXB26']);
    favourites.toggle('W9M3TKXB26');
    expect([...favourites.codes]).toEqual(['PIY8D8HQN4']);
  });

  it('keeps what another tab stored meanwhile', () => {
    const s = storage();
    vi.stubGlobal('localStorage', s);
    favourites.toggle('W9M3TKXB26');
    s.data.set(FAVOURITES_KEY, '{"version":1,"codes":["PIY8D8HQN4","W9M3TKXB26"]}');
    favourites.toggle('R9DZ2G3CQ5');
    expect([...favourites.codes]).toEqual(['R9DZ2G3CQ5', 'PIY8D8HQN4', 'W9M3TKXB26']);
  });

  it('works for the visit when the browser blocks storage', () => {
    vi.stubGlobal('localStorage', storage(true));
    favourites.toggle('W9M3TKXB26');
    favourites.toggle('PIY8D8HQN4');
    expect(favourites.blocked).toBe(true);
    expect([...favourites.codes]).toEqual(['PIY8D8HQN4', 'W9M3TKXB26']);
  });
});
