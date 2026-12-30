import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { SetInfo } from './api';
import type { CourseIndex, IndexedCourse } from './inventory';
import FACTS from './set-facts.json';
import {
  bestCourses,
  generateWith,
  otherEditions,
  ownGains,
  setGains,
  rarestFirst,
  specialPieces,
  withCount
} from './set-page';

const set = (id: string, content: Record<string, number>): SetInfo => ({ id, names: [], content });
const course = (code: string, parts: Record<string, number>, o: Partial<IndexedCourse> = {}) =>
  ({ code, title: '', pieces: 1, parts, ...o }) as IndexedCourse;

const contents = { starter: { Curve: 2 }, a: { Volcano: 1 }, b: { Curve: 3, Volcano: 1 } };
const index: CourseIndex = {
  version: 4,
  courses: [
    course('PLAIN', { Curve: 2 }),
    course('BOTH', { Curve: 2, Volcano: 1 }),
    course('LARGE', { Curve: 4 })
  ]
};
const codes = (courses: IndexedCourse[]) => courses.map((c) => c.code);

describe('what a set can build', () => {
  it('counts it alone and next to a Starter-Set', () => {
    const a = setGains('a', contents, index);
    expect(codes(a.alone)).toEqual([]);
    expect(a.withStarter?.before).toBe(1);
    expect(codes(a.withStarter!.gained)).toEqual(['BOTH']);
    expect(setGains('starter', contents, index).withStarter).toBeNull();
  });

  it('tells what an owned set is needed for and what another one adds', () => {
    const inv = { version: 1, sets: { starter: 1 }, corrections: {} };
    expect(codes(ownGains('a', inv, contents, index).courses)).toEqual(['BOTH']);
    const owned = ownGains('a', withCount(inv, 'a', 1), contents, index);
    expect(codes(owned.courses)).toEqual(['BOTH']);
    expect(owned.others).toEqual({ Curve: 2 });
    const twice = withCount(withCount(inv, 'a', 1), 'b', 1);
    expect(codes(ownGains('a', twice, contents, index).courses)).toEqual([]);
  });

  it('shows courses where all marbles arrive first, then named ones', () => {
    const list = [
      course('A', {}, { pieces: 9 }),
      course('B', {}, { title: 'B' }),
      course('C', {}, { complete: true, marbles: 3, finishing: 1 }),
      course('D', {}, { complete: true, marbles: 2, finishing: 2 })
    ];
    expect(codes(bestCourses(list, 3))).toEqual(['D', 'C', 'B']);
  });

  it('removes a set that is counted down to nothing', () => {
    const inv = { version: 1, sets: { a: 1 }, corrections: { Curve: -1 } };
    expect(withCount(inv, 'a', 0)).toEqual({ version: 1, sets: {}, corrections: { Curve: -1 } });
  });
});

describe('pieces that few other sets have', () => {
  const sets = [
    set('action_looping', { Loop: 1, StraightSmall: 2, MarbleRed: 1 }),
    set('action_looping_22412', { Loop: 1 }),
    ...['w', 'x', 'y', 'z'].map((id) => set(id, { StraightSmall: 1 }))
  ];

  it('leaves out marbles, common pieces and editions of the same set', () => {
    const special = specialPieces(sets[0], sets);
    expect(special.map((p) => p.otherSets)).toEqual([0]);
  });

  it('finds the other editions', () => {
    const ids = sets.map((s) => s.id);
    expect(otherEditions('action_looping', ids)).toEqual(['action_looping_22412']);
    expect(otherEditions('action_looping_22412', ids)).toEqual(['action_looping']);
    expect(otherEditions('advent_2021', ['advent_2021', 'advent_2022'])).toEqual([]);
  });
});

describe('generating with a set', () => {
  const placeable = [
    { kind: 'Volcano', parts: ['Volcano'] },
    { kind: 'Cannon', parts: ['Cannon'] },
    { kind: 'SwitchLeft', parts: ['TwoWay', 'SwitchInsert'] }
  ];
  const starter = { TwoWay: 2 };
  const generate = (s: SetInfo, base: Record<string, number> = starter) =>
    generateWith(
      s,
      base,
      rarestFirst(s, [s]).map((p) => p.label),
      placeable
    );
  it('uses a full set alone, and a piece next to a Starter-Set', () => {
    const full = set('starter', { BaseLayer: 4, Starter: 1, GoalBasin: 1 });
    expect(generate(full)).toEqual({ sets: { starter: 1 }, required: [], size: 'medium' });
    expect(generate(set('c', { Cannon: 1, Volcano: 1 }))).toEqual({
      sets: { starter: 1, c: 1 },
      required: ['Cannon'],
      size: 'small'
    });
  });

  it('needs every part of a piece, and one the generator can place', () => {
    const insert = set('s', { SwitchInsert: 1 });
    expect(generate(insert)?.required).toEqual(['SwitchLeft']);
    expect(generate(insert, {})).toBeNull();
    expect(generate(set('v', { Volcano: 1 }))).toBeNull();
    expect(generate(set('m', { MarbleRed: 1 }))).toBeNull();
  });
});

describe('the facts about sets', () => {
  it('use known fields only and belong to a set or one of its editions', () => {
    const dir = new URL('../../../data/sets/', import.meta.url);
    const ids = readdirSync(dir)
      .filter((f) => f.endsWith('.json'))
      .map((f) => (JSON.parse(readFileSync(new URL(f, dir), 'utf8')) as SetInfo).id);
    expect(ids.filter((id) => id in FACTS).length).toBeGreaterThan(80);
    for (const [id, facts] of Object.entries(FACTS)) {
      expect(Object.keys(facts).length, id).toBeGreaterThan(0);
      for (const key of Object.keys(facts)) {
        expect(['articles', 'year', 'shop', 'pieces', 'manual']).toContain(key);
      }
    }
  });
});
