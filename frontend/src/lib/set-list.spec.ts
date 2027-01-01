import { describe, expect, it } from 'vitest';
import { setFacts } from './set-info';
import { listedSets, readTag } from './set-list';
import { setCategory } from './sets';

describe('the list of sets', () => {
  const set = (id: string, words: string) => ({ id, name: id, words, facts: setFacts(id) });
  const sets = [
    set('action_m_spiderman', 'M Spider-Man Action Set 12020017'),
    set('pro_action_helix', 'PRO Accessory Helix 22434'),
    set('starter', 'Starter-Set 22410')
  ];
  const ids = (o: Partial<Parameters<typeof listedSets>[1]>, owned = {}) =>
    listedSets(sets, { tag: null, mine: false, q: '', ...o }, owned).map((s) => s.id);

  it('finds a set in each of its tags', () => {
    expect(ids({ tag: 'skytrax' })).toEqual(['action_m_spiderman']);
    expect(ids({ tag: 'movies' })).toEqual(['action_m_spiderman']);
  });

  it('finds a set by the number on its box', () => {
    expect(ids({ q: '22434' })).toEqual(['pro_action_helix']);
    expect(ids({ q: 'set action' })).toEqual(['action_m_spiderman']);
  });

  it('shows owned sets only when asked', () => {
    expect(ids({ mine: true }, { starter: 2 })).toEqual(['starter']);
  });

  it('ignores a tag it does not know', () => {
    expect(readTag(new URLSearchParams('tag=pro'))).toBe('pro');
    expect(readTag(new URLSearchParams('tag=toString'))).toBeNull();
  });

  it('puts sets with their own plates next to the starter sets', () => {
    expect(setCategory('action_xxl_spiderman')).toBe('Starter sets');
    expect(setCategory('action_cannon')).toBe('Action pieces');
  });
});
