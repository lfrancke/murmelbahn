import { describe, expect, it } from 'vitest';
import { progress, timing, type Rolling } from './timing';

const marble = (over: Partial<Rolling>): Rolling => ({
  start: 0,
  releasedBy: null,
  follows: false,
  total: 20,
  stays: [],
  ...over
});
const stay = (at: number, time: number, until: number | null) => ({ at, tile: 1, time, until });

describe('timing', () => {
  it('sends marbles of one start after another, and released ones when they are freed', () => {
    const t = timing(
      [marble({}), marble({ follows: true }), marble({ start: 3, releasedBy: 0 })],
      5
    );
    expect(t.map((m) => m.delay)).toEqual([0, 25, 20]);
  });

  it('keeps marbles waiting until the one that sends them on arrives', () => {
    const t = timing(
      [
        marble({ stays: [stay(10, 1, 2)] }),
        marble({ follows: true, stays: [stay(8, 2, 2)] }),
        marble({ follows: true, stays: [stay(6, 3, 2)] })
      ],
      5
    );
    expect(t.map((m) => m.delay)).toEqual([0, 15, 28]);
    const arrives = 28 + 6;
    for (const i of [0, 1, 2]) {
      const [at] = t[i].pauses.map((p) => p.at);
      expect(progress(t[i], 20, arrives)).toBe(at);
      expect(progress(t[i], 20, arrives + 1)).toBe(at + 1);
    }
  });

  it('presses a start once the marble it pushes on is there', () => {
    const t = timing(
      [
        marble({ stays: [stay(10, 1, 1)] }),
        marble({ start: 2, stays: [stay(10, 2, null)], total: 10 })
      ],
      5
    );
    expect(t[1].delay).toBe(5);
    expect(t[0].pauses).toEqual([{ at: 10, length: 5 }]);
    expect(t[1].end).toBe(15);
  });
});
