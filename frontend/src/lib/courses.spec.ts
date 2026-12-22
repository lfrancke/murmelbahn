import { describe, expect, it } from 'vitest';
import { filterCourses, filterQuery, parseFilter, simulationLabel, countOf } from './courses';
import type { IndexedCourse } from './inventory';

const course = (o: Partial<IndexedCourse>): IndexedCourse => ({
  code: 'AAA',
  title: '',
  pieces: 10,
  parts: {},
  ...o
});

const courses = [
  course({ code: 'A', title: 'Big', pieces: 200, plates: 4, complete: true, power: true }),
  course({
    code: 'B',
    title: 'Small',
    pieces: 20,
    plates: 1,
    parts: { Cascade: 1 },
    verdict: { blame: 'course', reason: 'NoStart' }
  }),
  course({
    code: 'C',
    title: 'Mid',
    pieces: 80,
    plates: 2,
    skytrax: true,
    added: '2025-01-01',
    verdict: { blame: 'model', reason: 'NotModelled', piece: 4, kind: 'Splitter' }
  })
];

describe('course filter', () => {
  it('round-trips through the address and leaves defaults out', () => {
    const f = parseFilter(new URLSearchParams('q=big&min=10&complete=1&power=yes&sort=title'));
    expect(filterQuery(f)).toBe('?q=big&min=10&complete=1&power=yes&sort=title');
    expect(filterQuery(parseFilter(new URLSearchParams('')))).toBe('');
  });

  it('ignores nonsense values', () => {
    const f = parseFilter(new URLSearchParams('min=-3&sort=evil&page=0&power=maybe'));
    expect(f.min).toBeNull();
    expect(f.sort).toBe('pieces');
    expect(f.page).toBe(1);
    expect(f.power).toBe('any');
  });

  it('filters and sorts', () => {
    const f = parseFilter(new URLSearchParams(''));
    expect(filterCourses(courses, f).map((c) => c.code)).toEqual(['A', 'C', 'B']);
    expect(filterCourses(courses, { ...f, plates: 2 }).map((c) => c.code)).toEqual(['C', 'B']);
    expect(filterCourses(courses, { ...f, complete: true }).map((c) => c.code)).toEqual(['A']);
    expect(filterCourses(courses, { ...f, skytrax: 'no' }).map((c) => c.code)).toEqual(['A', 'B']);
    expect(filterCourses(courses, { ...f, piece: 'scoop' }).map((c) => c.code)).toEqual(['B']);
    expect(filterCourses(courses, { ...f, sort: 'newest' })[0].code).toBe('C');
    expect(filterCourses(courses, { ...f, why: 'course' }).map((c) => c.code)).toEqual(['B']);
    expect(filterCourses(courses, { ...f, why: 'model' }).map((c) => c.code)).toEqual(['C']);
    expect(filterQuery({ ...f, why: 'course' })).toBe('?why=course');
  });
});

describe('simulation label', () => {
  it('names the course problem or the piece the simulation stops at', () => {
    const facts = { marbles: 0, finishing: 0, complete: false };
    expect(simulationLabel({ ...courses[1], ...facts })?.text).toBe(
      'No start piece in this course.'
    );
    expect(simulationLabel({ ...courses[2], ...facts })?.text).toMatch(
      /^Our simulation stops at the /
    );
  });
});

describe('a course in the list and on its page', () => {
  it('gets the same verdict', async () => {
    const { statusText } = await import('./scene/route');
    const counts = { marbles: 3, finishing: 1, done: 2, complete: true };
    const onPage = statusText({
      starts: 1,
      finished: 1,
      total: 3,
      triggers: 1,
      resting: 0,
      restsIn: null,
      endless: false,
      reason: null,
      rollable: true,
      courseReason: null
    });
    expect(simulationLabel(course(counts))).toEqual(onPage);
    expect(onPage?.result).toBe('some');
  });
});

describe('countOf', () => {
  it('takes what a number input binds', () => {
    expect(countOf(100)).toBe(100);
    expect(countOf('40')).toBe(40);
    expect(countOf(12.7)).toBe(12);
    for (const empty of ['', ' ', null, undefined, NaN, -3]) expect(countOf(empty)).toBeNull();
  });
});
