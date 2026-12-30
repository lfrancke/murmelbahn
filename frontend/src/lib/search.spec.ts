import { describe, expect, it } from 'vitest';
import type { SetInfo } from '$lib/api';
import type { CourseIndex, IndexedCourse } from '$lib/inventory';
import { fold, rank } from './fold';
import { asCode, courseAt, search } from './search';

const course = (code: string, title: string): IndexedCourse => ({
  code,
  title,
  pieces: 100,
  parts: { Curve: 3 }
});
const index: CourseIndex = {
  version: 1,
  courses: [
    course('W9M3TKXB26', 'Dragon Track 71'),
    course('PROBOOK03', 'TRACK 3 TAUCHE EIN!'),
    course('ABCDEFGHJK', 'Vulkan über Köln')
  ]
};
const set = (id: string, en: string, de: string): SetInfo => ({
  id,
  names: [
    { language_code: 'en', name: en },
    { language_code: 'de', name: de }
  ],
  content: {}
});
const sets = [
  set('action_volcano', 'Accessory Volcano', 'Action-Stein Vulkan'),
  set('action_cannon', 'Accessory Magnetic Cannon', 'Action-Stein Gauß-Kanone')
];

describe('codes', () => {
  it('lead straight to a course', () => {
    expect(courseAt('w9m3t-kxb26', index)).toBe('W9M3TKXB26');
    expect(courseAt(' W9M3T KXB26 ', index)).toBe('W9M3TKXB26');
    expect(courseAt('probook03', index)).toBe('PROBOOK03');
    expect(courseAt('Z1Z2Z3Z4Z5', index)).toBe('Z1Z2Z3Z4Z5');
  });

  it('are not mistaken for names', () => {
    for (const q of ['Spiralbahn', 'Gravity 101', 'Looping', 'Vulkan', ''])
      expect(courseAt(q, index), q).toBeNull();
    expect(asCode('Spiralbahn')).toBe('SPIRALBAHN');
    expect(asCode('a/../../b1234')).toBeNull();
  });
});

describe('search', () => {
  it('finds German and English names in both languages', () => {
    for (const lang of ['en', 'de'] as const)
      for (const q of ['volcano', 'Vulkan', 'VULKAN']) {
        const found = search(q, lang, index, sets);
        expect(found.pieces[0]?.slug, q).toBe('volcano');
        expect(found.sets, q).toEqual(['action_volcano']);
      }
  });

  it('ignores accents, capitals and the order of words', () => {
    expect(fold('Gauß-Kanone Über')).toBe('gauss kanone uber');
    expect(search('koln vulkan', 'de', index, sets).courses.map((c) => c.code)).toEqual([
      'ABCDEFGHJK'
    ]);
  });

  it('finds a set by its article number', () => {
    expect(search('22413', 'en', index, sets).sets).toEqual(['action_cannon']);
  });

  it('puts the kind with the best match first', () => {
    expect(search('Dragon Track 71', 'en', index, sets).order[0]).toBe('courses');
    expect(search('volcano', 'en', index, sets).order[0]).toBe('pieces');
  });

  it('ranks whole names before beginnings, words and parts of words', () => {
    expect(['loop', 'looping', 'big loop', 'xloop'].map((n) => rank([n], 'loop'))).toEqual([
      0, 1, 2, 3
    ]);
    expect(rank(['loop'], 'curve')).toBeNull();
  });

  it('finds nothing for an empty query and works without the courses', () => {
    expect(search(' !', 'en', index, sets).order).toEqual([]);
    expect(search('volcano', 'en', null, sets).matching).toBe(0);
  });
});
