import { describe, expect, it } from 'vitest';
import {
  bestNextSets,
  checkAll,
  parseInventory,
  totalParts,
  type CourseIndex,
  type Inventory
} from './inventory';

const sets = {
  starter: { Curve: 10, Starter: 1, StraightSmall: 4 },
  extra: { Curve: 6, Cannon: 1 }
};

const index: CourseIndex = {
  version: 1,
  courses: [
    { code: 'AAA', title: 'Small', pieces: 5, parts: { Curve: 4, Starter: 1 } },
    { code: 'BBB', title: 'Cannon', pieces: 14, parts: { Curve: 12, Starter: 1, Cannon: 1 } },
    { code: 'CCC', title: 'Long', pieces: 15, parts: { Curve: 10, StraightSmall: 5 } }
  ]
};

describe('inventory', () => {
  it('builds stacks from small stackers when large ones run out', async () => {
    const { checkCourse } = await import('./inventory');
    const course = { code: 'S', title: '', pieces: 4, parts: { Stacker: 3 } };
    const c = checkCourse({ Stacker: 1, StackerSmall: 5 }, course);
    expect(c.missingTotal).toBe(0);
    expect(c.swaps).toEqual([['Stacker', 'StackerSmall', 2]]);
    expect(checkCourse({ Stacker: 1, StackerSmall: 3 }, course).missing).toEqual([['Stacker', 1]]);
  });

  it('reads the earlier set-only format', () => {
    expect(parseInventory({ starter: 2, extra: 0 })).toEqual({
      version: 1,
      sets: { starter: 2 },
      corrections: {}
    });
  });

  it('adds corrections on top of the sets and never goes below zero', () => {
    const inv: Inventory = {
      version: 1,
      sets: { starter: 1 },
      corrections: { Curve: -2, Starter: -5 }
    };
    expect(totalParts(inv, sets)).toEqual({ Curve: 8, Starter: 0, StraightSmall: 4 });
  });

  it('lists buildable courses and what the others miss', () => {
    const have = totalParts({ version: 1, sets: { starter: 1 }, corrections: {} }, sets);
    const { buildable, almost } = checkAll(have, index, 3);
    expect(buildable.map((c) => c.course.code)).toEqual(['AAA']);
    expect(almost.map((c) => [c.course.code, c.missingTotal])).toEqual([
      ['CCC', 1],
      ['BBB', 3]
    ]);
    expect(almost[0].missing).toEqual([['StraightSmall', 1]]);
  });

  it('finds the set that unlocks the most courses', () => {
    const inv: Inventory = { version: 1, sets: { starter: 1 }, corrections: {} };
    expect(bestNextSets(inv, sets, index, 3)).toEqual({
      small: [
        { id: 'extra', gained: 1, pieces: 7 },
        { id: 'starter', gained: 1, pieces: 15 }
      ],
      large: []
    });
  });
});

describe('sets', () => {
  it('sorts sets into families', async () => {
    const { setCategory } = await import('./sets');
    expect(setCategory('starter_xxl')).toBe('Starter sets');
    expect(setCategory('pro_starter_giant')).toBe('Starter sets');
    expect(setCategory('power_action_lever')).toBe('Action pieces');
    expect(setCategory('pro_ext_vertical')).toBe('Extensions');
    expect(setCategory('advent_2022')).toBe('Advent calendars');
  });
});

describe('pieces', () => {
  it('leads every name of a piece to one page', async () => {
    const { pieceAt, piecePath } = await import('./pieces');
    expect(piecePath('Scoop')).toBe('/pieces/scoop');
    for (const name of ['Switch Insert', 'Switch (left)', 'Switch (right)'])
      expect(piecePath(name)).toBe('/pieces/switch');
    expect(piecePath('Lift Height Tube')).toBe('/pieces/lift');
    expect(piecePath('Mixer Base')).toBe(piecePath('Mixer'));
    expect(piecePath('Marble Red')).toBeNull();
    expect(pieceAt('nothing')).toBeNull();
  });

  it('puts courses that run and can be built in an evening first', async () => {
    const { coursesWithPart } = await import('./pieces');
    const course = (code: string, pieces: number, n: number, complete: boolean) => ({
      code,
      title: '',
      pieces,
      parts: { Cascade: n },
      complete
    });
    const list = [
      course('BIG', 900, 9, true),
      course('LOST', 60, 5, false),
      course('ONE', 60, 1, true),
      course('TWO', 90, 2, true),
      course('NONE', 50, 0, true)
    ];
    expect(coursesWithPart(list, 'Cascade').map((c) => c.code)).toEqual([
      'TWO',
      'ONE',
      'BIG',
      'LOST'
    ]);
  });
});
