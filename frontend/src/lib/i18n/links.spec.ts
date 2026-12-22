import { describe, it, expect } from 'vitest';
import { barePath, localPath, pathLang } from './links';

describe('localPath', () => {
  it('puts German pages under /de and leaves English ones bare', () => {
    expect(localPath('/courses?max=40', 'de')).toBe('/de/courses?max=40');
    expect(localPath('/', 'de')).toBe('/de');
    expect(localPath('/?x=1#a', 'de')).toBe('/de?x=1#a');
    expect(localPath('/courses', 'en')).toBe('/courses');
  });

  it('switches a path that already has a prefix', () => {
    expect(localPath('/de/sets', 'en')).toBe('/sets');
    expect(localPath('/de/sets', 'de')).toBe('/de/sets');
    expect(localPath('/de', 'en')).toBe('/');
  });

  it('leaves data, files, anchors and other sites alone', () => {
    for (const p of [
      '/api/course/X/bom',
      '/course/X/preview.png?size=card',
      '/sitemap.xml',
      '/lang?set=de',
      '#build',
      'https://example.org/de',
      '//example.org'
    ])
      expect(localPath(p, 'de')).toBe(p);
  });

  it('does not mistake other words for a prefix', () => {
    expect(barePath('/demo')).toBe('/demo');
    expect(pathLang('/demo')).toBeNull();
    expect(pathLang('/de/courses')).toBe('de');
  });
});
