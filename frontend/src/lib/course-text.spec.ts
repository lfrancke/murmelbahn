import { describe, expect, it } from 'vitest';
import { courseText } from './course-text';
import type { CourseIndex, IndexedCourse } from './inventory';

const course = (code: string, parts: Record<string, number>, more = {}): IndexedCourse => ({
  code,
  title: '',
  pieces: Object.values(parts).reduce((a, b) => a + b, 0),
  parts,
  ...more
});
const plain = Array.from({ length: 199 }, (_, i) => course(`PLAIN${i}`, { Curve: 2 }));
const odd = course(
  'ODD',
  { Curve: 3, Helix: 1, Stacker: 6 },
  { title: 'Odd one', plates: 1, height: 13 }
);
const index: CourseIndex = { version: 1, courses: [...plain, odd] };

describe('courseText', () => {
  it('names size, special pieces and what is needed', () => {
    const { text } = courseText(odd, index, { Curve: 20 });
    expect(text).toMatch(
      /^Odd one is a GraviTrax course with 10 pieces on 1 base plate, up to 7 large stackers high\./
    );
    expect(text).toMatch(/Special pieces: 1× .*Helix\./);
    expect(text).toMatch(/only 1 of the 200 courses/);
    expect(text).toMatch(/You need PRO pieces/);
    expect(text).not.toMatch(/Curve|Stacker,/);
  });

  it('says when one Starter-Set is enough', () => {
    const { text } = courseText(plain[0], index, { Curve: 20 }, 'de');
    expect(text).toBe('PLAIN0 ist eine GraviTrax-Bahn mit 2 Teilen. Ein Starter-Set reicht dafür.');
  });
});
