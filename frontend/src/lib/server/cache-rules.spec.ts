import { describe, it, expect } from 'vitest';
import { filterQuery, parseFilter } from '$lib/courses';
import { dropTracking, dropUnread, freshFor, isPicture, shelfOf } from './cache-rules';

const fresh = (path: string) => {
  const url = new URL(path, 'http://x');
  return freshFor(url.pathname, url.searchParams);
};

describe('what is kept', () => {
  it('keeps pages, course data and lists', () => {
    for (const p of ['/', '/courses?max=40', '/course/ABC', '/api/course/ABC/bom', '/sitemap.xml'])
      expect(fresh(p), p).toBeGreaterThan(0);
  });

  it('never keeps actions, metrics or single generator links', () => {
    for (const p of [
      '/lang?set=de',
      '/lookup?code=A',
      '/metrics',
      '/build?p=x',
      '/generate',
      '/generate?p=x',
      '/api/generate',
      '/api/generate/fit'
    ])
      expect(fresh(p), p).toBeNull();
  });

  it('knows course pictures', () => {
    expect(isPicture('/course/ABC/preview.jpg')).toBe(true);
    expect(isPicture('/course/ABC')).toBe(false);
  });

  it('takes off what social sites append, and nothing else', () => {
    const url = new URL('http://x/courses?max=40&utm_source=reddit&fbclid=1&q=ref');
    dropTracking(url);
    expect(url.search).toBe('?max=40&q=ref');
  });

  const read = (address: string) => {
    const url = new URL(address, 'http://x');
    dropUnread(url, url.pathname);
    return url.pathname + url.search;
  };

  it('takes off parameters no answer depends on', () => {
    expect(read('/?junk=1')).toBe('/');
    expect(read('/courses/?max=40')).toBe('/courses/?max=40');
    expect(read('/course/ABC?build=1&step=3')).toBe('/course/ABC');
    expect(read('/sets/compare?s=a&s=b&x=1')).toBe('/sets/compare?s=a&s=b');
    // The table is filtered in the browser, so all its views share one page.
    expect(read('/sets/table?family=extensions&mine=1')).toBe('/sets/table');
    expect(read('/build?p=a&s=2&x=1')).toBe('/build?p=a&s=2');
    expect(read('/search?q=loop&x=1')).toBe('/search?q=loop');
    expect(read('/sets?s=a&tag=pro&mine=1')).toBe('/sets?tag=pro');
    expect(read('/api/courses/index?x=1')).toBe('/api/courses/index');
    expect(read('/api/course/ABC/bom?format=csv&x=1')).toBe('/api/course/ABC/bom?format=csv');
    expect(read('/course/ABC/preview.jpg?size=card&lang=de&x=1')).toBe(
      '/course/ABC/preview.jpg?size=card&lang=de'
    );
    expect(read('/courses/__data.json?max=40&junk=1&x-sveltekit-invalidated=01')).toBe(
      '/courses/__data.json?max=40&x-sveltekit-invalidated=01'
    );
  });

  it('keeps every filter of the course list', () => {
    const all =
      '?q=a&min=1&max=9&plates=2&collection=logic&piece=scoop&complete=1&why=model&pro=yes&power=no&skytrax=yes&sort=title&page=3';
    expect(filterQuery(parseFilter(new URLSearchParams(all)))).toBe(all);
    expect(read(`/courses${all}`)).toBe(`/courses${all}`);
  });

  it('keeps searches and courses apart from the other pages', () => {
    expect(shelfOf('/', '')).toBe('pages');
    expect(shelfOf('/courses', '')).toBe('pages');
    expect(shelfOf('/courses', '?q=a')).toBe('searches');
    expect(shelfOf('/search', '?q=a')).toBe('searches');
    expect(shelfOf('/course/ABC', '')).toBe('courses');
    expect(shelfOf('/api/course/ABC/scene', '')).toBe('courses');
    expect(shelfOf('/api/courses/index', '')).toBe('pages');
    expect(shelfOf('/course/ABC/preview.jpg', '?size=card')).toBe('pictures');
  });
});

describe('the course list', () => {
  it('gets every parameter its own links use', () => {
    const all =
      '?q=a&min=1&max=9&plates=2&piece=scoop&complete=1&why=model&power=yes&skytrax=no&sort=missing&mine=almost&fav=1&page=2';
    const links = filterQuery(parseFilter(new URLSearchParams(all)));
    expect(links).toBe(all);
    const url = new URL(`http://x/courses${links}`);
    dropUnread(url, url.pathname);
    expect(url.search).toBe(all);
  });
});
