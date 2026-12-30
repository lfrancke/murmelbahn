import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { comparedIds, comparePieces, setPictures, setPieces, startersFirst } from './sets';

describe('comparing sets', () => {
  it('lists every piece of any set with its count in each', () => {
    const rows = comparePieces([
      setPieces({ Curve: 3, Cannon: 1, Volcano: 0 }),
      setPieces({ Curve: 3, Jumper: 2 })
    ]);
    expect(rows.map((r) => r.counts)).toEqual([
      [3, 3],
      [0, 2],
      [1, 0]
    ]);
    expect(rows.map((r) => r.differs)).toEqual([false, true, true]);
  });

  it('takes known sets once each and at most four', () => {
    const known = new Set(['a', 'b', 'c', 'd', 'e']);
    const ids = (query: string) => comparedIds(new URLSearchParams(query), known);
    expect(ids('s=b&s=&s=nope&s=a&s=b')).toEqual(['b', 'a']);
    expect(ids('s=a&s=b&s=c&s=d&s=e')).toEqual(['a', 'b', 'c', 'd']);
  });
});

describe('set pictures', () => {
  const root = new URL('../../../', import.meta.url).pathname;
  const sets = readdirSync(`${root}data/sets`)
    .filter((f) => f.endsWith('.json'))
    .map((f) => JSON.parse(readFileSync(`${root}data/sets/${f}`, 'utf8')));
  const pictures = setPictures(sets);

  it('shows the piece the fewest other sets have', () => {
    expect(
      setPictures([
        { id: 'a', content: { Curve: 9, Cascade: 1, Stacker: 40, BaseLayer: 1 } },
        { id: 'b', content: { Curve: 9, Cascade: 0, BaseLayer: 4 } },
        { id: 'c', content: { Stacker: 7 } },
        { id: 'd', content: { BaseLayer: 7 } }
      ])
    ).toEqual({ a: ['Cascade', 'Curve', 'Stacker'], b: ['Curve'], c: ['Stacker'], d: [] });
  });

  it('has a picture file for every set but those with nothing to show', () => {
    for (const kind of Object.values(pictures).flat())
      expect(existsSync(`${root}frontend/static/pieces/small/${kind}.webp`), kind).toBe(true);
    expect(sets.map((s) => s.id).filter((id) => !pictures[id].length)).toEqual([
      'action_connect',
      'action_sound',
      'power_action_controller'
    ]);
  });
});

describe('starter sets', () => {
  it('begin with the two plain ones, then go by line', () => {
    const ids = [
      'pro_starter_giant',
      'starter_race',
      'power_starter_xxl',
      'starter_xxl',
      'starter'
    ];
    expect(startersFirst(ids.map((id) => ({ id }))).map((s) => s.id)).toEqual([
      'starter',
      'starter_xxl',
      'starter_race',
      'pro_starter_giant',
      'power_starter_xxl'
    ]);
  });
});
