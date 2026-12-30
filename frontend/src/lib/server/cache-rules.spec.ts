import { describe, it, expect } from 'vitest';
import { dropTracking, freshFor, isPicture } from './cache-rules';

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
      '/generate?p=x',
      '/api/generate'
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
});
