import { describe, expect, it } from 'vitest';
import { boxesFor } from './boxes-for';
import { checkCourse, type IndexedCourse, type Parts } from './inventory';

const course = (parts: Parts) => ({ code: 'X', parts }) as unknown as IndexedCourse;
const sold = () => true;
const picked = (r: ReturnType<typeof boxesFor>) =>
  Object.fromEntries(r.boxes.map((b) => [b.id, b.count]));

describe('boxes for a course', () => {
  it('names the box with the missing pieces, not the biggest one', () => {
    const sets = { giant: { Curve: 50, Cross: 9 }, sky: { Slide: 4, Curve: 1 } };
    const r = boxesFor({ Curve: 9 }, course({ Curve: 5, Slide: 3 }), sets, sold);
    expect(picked(r)).toEqual({ sky: 1 });
    expect(r.fewest).toBe(true);
  });

  it('takes one box with everything over two that share it', () => {
    const sets = { a: { A: 3 }, b: { B: 3 }, both: { A: 1, B: 1, C: 30 } };
    expect(picked(boxesFor({}, course({ A: 1, B: 1 }), sets, sold))).toEqual({ both: 1 });
  });

  it('takes the same box more than once where needed', () => {
    const r = boxesFor({}, course({ A: 5 }), { a: { A: 2 } }, sold);
    expect(picked(r)).toEqual({ a: 3 });
  });

  it('prefers a box that is still sold among equally few', () => {
    const sets = { old: { A: 1 }, now: { A: 1, B: 40 } };
    const r = boxesFor({}, course({ A: 1 }), sets, (id) => id === 'now');
    expect(picked(r)).toEqual({ now: 1 });
  });

  it('counts small stackers as stand-ins for large ones', () => {
    const sets = { small: { StackerSmall: 4 }, large: { Stacker: 1, Z: 1 } };
    const r = boxesFor({ StackerSmall: 1 }, course({ Stacker: 2 }), sets, sold);
    expect(picked(r)).toEqual({ small: 1 });
  });

  it('says which pieces come in no box', () => {
    const r = boxesFor({}, course({ A: 1, Odd: 2 }), { a: { A: 1 } }, sold);
    expect(picked(r)).toEqual({ a: 1 });
    expect(r.nowhere).toEqual([['Odd', 2]]);
  });

  it('is as small as trying out every combination', () => {
    let seed = 5;
    const roll = (n: number) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
    const names = ['A', 'B', 'Stacker', 'LightStacker', 'StackerSmall', 'LightStackerSmall'];
    for (let round = 0; round < 150; round++) {
      const parts = () => Object.fromEntries(names.map((n) => [n, roll(3) ? 0 : 1 + roll(3)]));
      const sets = Object.fromEntries([1, 2, 3, 4, 5].map((i) => [`s${i}`, parts()]));
      const goal = course(parts());
      const r = boxesFor({}, goal, sets, sold);
      const n = r.boxes.reduce((sum, b) => sum + b.count, 0);
      const lost = r.nowhere.map(([p]) => p);
      const done = (ids: string[]) => {
        const have: Parts = {};
        for (const id of ids)
          for (const [p, k] of Object.entries(sets[id])) have[p] = (have[p] ?? 0) + k;
        return checkCourse(have, goal).missing.every(([p]) => lost.includes(p));
      };
      expect(done(r.boxes.flatMap((b) => Array(b.count).fill(b.id)))).toBe(true);
      expect(r.fewest).toBe(true);
      const all = (k: number, from = 0): string[][] =>
        k === 0
          ? [[]]
          : Object.keys(sets).flatMap((id, i) =>
              i < from ? [] : all(k - 1, i).map((rest) => [id, ...rest])
            );
      if (n > 0) expect(all(n - 1).some(done), `round ${round}`).toBe(false);
    }
  });
});
