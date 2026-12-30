import { describe, expect, it } from 'vitest';
import { goodCourses, tileChoices } from './pieces';

describe('tileChoices', () => {
  const kinds = ['ScrewSmall', 'ScrewLarge', 'Curve', 'MixerSameExits', 'MixerOffsetExits'];

  it('tells kinds of one name apart, in both languages', () => {
    for (const lang of ['en', 'de'] as const) {
      const labels = tileChoices(kinds, lang).map((p) => p.label);
      expect(new Set(labels).size).toBe(kinds.length);
    }
    const labels = tileChoices(kinds, 'en').map((p) => p.label);
    expect(labels).toContain('Curve');
    expect(labels).toContain('Spiral Base (Small)');
  });

  it('is found by the English name in German too', () => {
    const curve = tileChoices(['Curve'], 'de')[0];
    expect(curve.words).toContain('curve');
    expect(curve).toMatchObject({ slug: 'Curve', kind: 'Curve', group: 'track' });
  });
});

describe('goodCourses', () => {
  it('takes one course of a series and only courses that run', () => {
    const c = (code: string, title: string, complete = true) => ({
      code,
      title,
      pieces: 80,
      parts: {},
      complete
    });
    const list = [c('A', 'Track 1'), c('B', 'Track 2'), c('C', 'Spider'), c('D', 'Stuck', false)];
    expect(goodCourses(list, 4).map((x) => x.title)).toEqual(['Spider', 'Track 1']);
  });
});
