import { describe, expect, it } from 'vitest';
import { comparedIds, comparePieces, setPieces } from './sets';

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
