import { describe, expect, it } from 'vitest';
import { COLLECTIONS, placesOf } from './collections';
import { videoHost } from './data-rules';
import { courseExtras } from './server/course-extras';

describe('courses in collections', () => {
  it('know their neighbours', () => {
    const [{ courses: codes }] = COLLECTIONS;
    expect(placesOf(codes[0])[0]).toMatchObject({ at: 1, previous: null, next: codes[1] });
    expect(placesOf(codes.at(-1)!)[0]).toMatchObject({ at: codes.length, next: null });
    expect(placesOf('NOTINANY00')).toEqual([]);
  });
});

describe('extras of a course', () => {
  it('links to known video sites only', () => {
    expect(videoHost('https://www.youtube.com/watch?v=x')).toBe('youtube');
    expect(videoHost('https://fb.watch/x/')).toBe('facebook');
    expect(videoHost('http://youtu.be/x')).toBeNull();
    expect(videoHost('https://youtu.be.example.com/x')).toBeNull();
    expect(videoHost('javascript:alert(1)')).toBeNull();
  });

  it('joins a course with its person', () => {
    const list = { A: { note: 'Fast', by: 'eva', video: 'https://youtu.be/x' } };
    expect(courseExtras('A', list, { eva: { name: 'Eva' } })).toEqual({
      note: 'Fast',
      by: { name: 'Eva' },
      video: { url: 'https://youtu.be/x', host: 'youtube' }
    });
    expect(courseExtras('constructor', list, {})).toEqual({ note: null, by: null, video: null });
  });
});
