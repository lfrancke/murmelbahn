import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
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

describe('links in the pages', () => {
  // A link written without localPath drops a German visitor on the English
  // page. Data under /api and the lookup have one address for all languages.
  const BARE =
    /(?:href|action)=(?:"|\{\s*[`'"])\/(?!api\/|lookup)|(?:goto\(|redirect\(\s*\d+,)\s*[`'"]\//g;

  it('finds bare links', () => {
    for (const code of [
      '<a href="/courses">',
      '<a href={`/course/${code}`}>',
      "<a href={'/build'}>",
      '<form action="/courses">',
      'goto(`/courses${q}`)',
      "redirect(303, '/')"
    ])
      expect(code.match(BARE), code).not.toBeNull();
    for (const code of [
      "<a href={localPath('/courses', lang)}>",
      '<a href={`/api/course/${code}/bom`}>',
      '<form action="/lookup">',
      '<a href="#build">'
    ])
      expect(code.match(BARE), code).toBeNull();
  });

  it('go through localPath', () => {
    const src = join(import.meta.dirname, '..', '..');
    const found = readdirSync(src, { recursive: true, encoding: 'utf8' })
      .filter((f) => /\.(svelte|ts)$/.test(f) && !f.endsWith('.spec.ts'))
      .flatMap((f) =>
        [...readFileSync(join(src, f), 'utf8').matchAll(BARE)].map((m) => `${f}: ${m[0]}`)
      );
    expect(found).toEqual([]);
  });
});
