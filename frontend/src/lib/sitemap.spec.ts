import { describe, expect, it } from 'vitest';
import { sitemap } from './sitemap';
import { checkCourse, UNKNOWN_PART, type IndexedCourse } from './inventory';

const course = (o: Partial<IndexedCourse>): IndexedCourse => ({
  code: 'A',
  title: '',
  pieces: 1,
  parts: { Curve: 1 },
  ...o
});

describe('sitemap', () => {
  it('lists courses with a title or a run, and every piece', () => {
    const xml = sitemap('https://x.test', ['/'], {
      version: 4,
      courses: [
        course({ code: 'TITLED', title: 'A & B', added: '2026-12-13' }),
        course({ code: 'RUNS', complete: true }),
        course({ code: 'TEST' })
      ]
    });
    expect(xml).toContain('<loc>https://x.test/course/TITLED</loc><lastmod>2026-12-13</lastmod>');
    expect(xml).toContain(
      '<loc>https://x.test/de/course/TITLED</loc><lastmod>2026-12-13</lastmod>'
    );
    expect(xml).toContain('hreflang="de" href="https://x.test/de"/>');
    expect(xml).toContain('/course/RUNS<');
    expect(xml).not.toContain('/course/TEST<');
    expect(xml).toContain('<loc>https://x.test/pieces/curve</loc>');
  });
});

describe('a course with a piece from a newer app', () => {
  it('is never buildable', () => {
    const check = checkCourse({ Curve: 9 }, course({ unknown: 2 }));
    expect(check.missing).toEqual([[UNKNOWN_PART, 2]]);
    expect(check.missingTotal).toBe(2);
  });
});
