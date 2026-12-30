import { describe, expect, it } from 'vitest';
import { splitMoved, storeMoved } from './moved';

function storage(start: Record<string, string> = {}) {
  const data = new Map(Object.entries(start));
  return {
    data,
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value)
  };
}
const passedOn = (values: unknown) => encodeURIComponent(JSON.stringify(values));

describe('splitMoved', () => {
  it('leaves other fragments alone', () => {
    expect(splitMoved('')).toEqual({ moved: null, rest: '' });
    expect(splitMoved('#boxes=abc')).toEqual({ moved: null, rest: '#boxes=abc' });
  });
  it('takes its part out', () => {
    expect(splitMoved('#moved=x&boxes=abc')).toEqual({ moved: 'x', rest: '#boxes=abc' });
    expect(splitMoved('#moved=x')).toEqual({ moved: 'x', rest: '' });
  });
});

describe('storeMoved', () => {
  it('fills what is empty', () => {
    const s = storage();
    storeMoved(passedOn({ 'murmelbahn.inventory': '{"a":1}' }), s);
    expect(s.getItem('murmelbahn.inventory')).toBe('{"a":1}');
  });
  it('replaces nothing and ignores foreign keys and values', () => {
    const s = storage({ 'murmelbahn.inventory': 'mine' });
    storeMoved(passedOn({ 'murmelbahn.inventory': 'x', other: 'x', 'murmelbahn.build': 5 }), s);
    expect([...s.data]).toEqual([['murmelbahn.inventory', 'mine']]);
  });
  it('survives damaged links', () => {
    const s = storage();
    for (const bad of ['%', 'null', '{', '']) storeMoved(bad, s);
    expect(s.data.size).toBe(0);
  });
});
