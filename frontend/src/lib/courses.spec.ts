import { describe, expect, it } from 'vitest';
import { filterCourses, filterQuery, parseFilter } from './courses';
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
  course({ code: 'B', title: 'Small', pieces: 20, plates: 1, parts: { Cascade: 1 } }),
  course({ code: 'C', title: 'Mid', pieces: 80, plates: 2, skytrax: true, added: '2025-01-01' })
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
  });
});
