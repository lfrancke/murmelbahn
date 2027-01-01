import { COLLECTIONS } from './collections';
import { describe, expect, it } from 'vitest';
import {
  countOf,
  filterCourses,
  filterInBrowser,
  filterQuery,
  linesOf,
  needsBrowser,
  parseFilter,
  simulationLabel
} from './courses';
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
  it('knows the product lines a course needs', () => {
    const c = course({ code: 'W', parts: { Curve: 2, WallSmall: 1, Helix: 0 }, skytrax: true });
    expect(linesOf(c)).toEqual(['pro', 'skytrax']);
    const plain = course({ code: 'P', parts: { Curve: 2, Helix: 0 } });
    expect(linesOf(plain)).toEqual([]);
    const only = (q: string) =>
      filterCourses([c, plain], parseFilter(new URLSearchParams(q))).map((x) => x.code);
    expect(only('pro=yes')).toEqual(['W']);
    expect(only('pro=no')).toEqual(['P']);
  });

  it('round-trips through the address and leaves defaults out', () => {
    const f = parseFilter(new URLSearchParams('q=big&min=10&complete=1&power=yes&sort=title'));
    expect(filterQuery(f)).toBe('?q=big&min=10&complete=1&power=yes&sort=title');
    expect(filterQuery(parseFilter(new URLSearchParams('')))).toBe('');
  });

  it('ignores nonsense values', () => {
    const f = parseFilter(new URLSearchParams('min=-3&sort=evil&page=0&power=maybe'));
    expect(f.min).toBeNull();
    expect(f.sort).toBe('good');
    expect(f.page).toBe(1);
    expect(f.power).toBe('any');
  });

  it('filters and sorts', () => {
    const f = parseFilter(new URLSearchParams('sort=pieces'));
    expect(filterQuery(f)).toBe('?sort=pieces');
    expect(filterCourses(courses, f).map((c) => c.code)).toEqual(['A', 'C', 'B']);
    expect(filterCourses(courses, { ...f, plates: 2 }).map((c) => c.code)).toEqual(['C', 'B']);
    expect(filterCourses(courses, { ...f, complete: true }).map((c) => c.code)).toEqual(['A']);
    expect(filterCourses(courses, { ...f, skytrax: 'no' }).map((c) => c.code)).toEqual(['A', 'B']);
    expect(filterCourses(courses, { ...f, pieces: ['scoop'] }).map((c) => c.code)).toEqual(['B']);
    expect(filterCourses(courses, { ...f, sort: 'newest' })[0].code).toBe('C');
    expect(filterCourses(courses, { ...f, why: 'course' }).map((c) => c.code)).toEqual(['B']);
    expect(filterCourses(courses, { ...f, why: 'model' }).map((c) => c.code)).toEqual(['C']);
    expect(filterQuery({ ...f, why: 'course' })).toBe('?why=course&sort=pieces');
  });

  it('starts with named, medium-sized courses that run', () => {
    const runs = { title: 'x', complete: true, marbles: 2, finishing: 1 };
    const list = [
      course({ ...runs, code: 'HUGE', pieces: 900 }),
      course({ code: 'NONE', pieces: 950 }),
      course({ code: 'STUCK', title: 'y', pieces: 100 }),
      course({ ...runs, code: 'SOME', pieces: 170 }),
      course({ ...runs, code: 'PLAIN', pieces: 60, finishing: 2, parts: { Curve: 3 } }),
      course({ ...runs, code: 'RICH', pieces: 50, finishing: 2, parts: { Curve: 3, Cascade: 1 } })
    ];
    const order = filterCourses(list, parseFilter(new URLSearchParams(''))).map((c) => c.code);
    expect(order).toEqual(['RICH', 'PLAIN', 'SOME', 'HUGE', 'STUCK', 'NONE']);
  });
});

describe('collections', () => {
  it('filter the list and stay in the address', () => {
    const { id, courses: codes } = COLLECTIONS[0];
    const one = { code: codes[1], title: 'In', pieces: 5, parts: {} };
    const other = { code: 'NOTINANY00', title: 'Out', pieces: 5, parts: {} };
    const f = parseFilter(new URLSearchParams(`collection=${id}`));
    expect(filterCourses([other, one], f)).toEqual([one]);
    expect(filterQuery(f)).toBe(`?collection=${id}`);
    expect(parseFilter(new URLSearchParams('collection=nonsense')).collection).toBe('');
  });
});

describe('pieces, boxes and favourites', () => {
  const list = [
    course({ code: 'BOTH', pieces: 30, parts: { Cascade: 1, Catapult: 2 } }),
    course({ code: 'ONE', pieces: 40, parts: { Cascade: 1 } }),
    course({ code: 'FAR', pieces: 90, parts: { Curve: 9 } }),
    course({ code: 'NEAR', pieces: 20, parts: { Curve: 2 } })
  ];
  const at = (q: string) => parseFilter(new URLSearchParams(q));
  const none = new Set<string>();
  const codes = (q: string, have: Record<string, number> | null, fav = none) =>
    filterInBrowser(list, at(q), have, fav).map((c) => c.code);

  it('asks for all chosen pieces', () => {
    expect(filterCourses(list, at('piece=scoop&sort=pieces')).map((c) => c.code)).toEqual([
      'ONE',
      'BOTH'
    ]);
    expect(filterCourses(list, at('piece=scoop,catapult')).map((c) => c.code)).toEqual(['BOTH']);
    expect(filterCourses(list, at('piece=scoop,nonsense'))).toEqual([]);
    expect(filterQuery(at('piece=scoop,,catapult,scoop'))).toBe('?piece=scoop,catapult');
  });

  it('keeps boxes and favourites in the address', () => {
    expect(filterQuery(at('mine=almost&fav=1&sort=missing'))).toBe(
      '?sort=missing&mine=almost&fav=1'
    );
    expect(filterQuery(at('mine=evil&fav=yes'))).toBe('');
    expect(needsBrowser(at('q=x&sort=title'))).toBe(false);
    for (const q of ['mine=buildable', 'fav=1', 'sort=missing'])
      expect(needsBrowser(at(q))).toBe(true);
  });

  it('sorts by the fewest missing pieces, then by size', () => {
    const have = { Curve: 1, Cascade: 1 };
    expect(codes('sort=missing', have)).toEqual(['ONE', 'NEAR', 'BOTH', 'FAR']);
    expect(codes('sort=missing', null)).toEqual(['FAR', 'ONE', 'BOTH', 'NEAR']);
    expect(codes('mine=buildable', have)).toEqual(['ONE']);
    expect(codes('mine=almost', have)).toEqual(['ONE', 'BOTH', 'NEAR']);
  });

  it('shows only favourites', () => {
    expect(codes('fav=1', null, new Set(['NEAR', 'BOTH']))).toEqual(['BOTH', 'NEAR']);
    expect(codes('fav=1', null)).toEqual([]);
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
    const onCard = simulationLabel(course(counts));
    expect(onCard?.result).toBe(onPage?.result);
    expect(onCard?.result).toBe('some');
    expect(onCard?.text).toBe('Simulation: 1 of 3 finishes');
    expect(simulationLabel(course({ ...counts, finishing: 3, done: 3 }), 'de')?.text).toBe(
      'Simulation: 3 von 3 im Ziel'
    );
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
