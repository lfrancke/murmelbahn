import type { Lang } from '$lib/i18n/lang';
import DATA from '../../data/collections.json';

/** Courses that belong together, from `data/collections.json`. */
export interface Collection {
  id: string;
  name: Record<Lang, string>;
  text: Record<Lang, string>;
  /** Course codes in their order. */
  courses: string[];
}

const ENTRIES = DATA as unknown as Record<string, Omit<Collection, 'id'>>;
export const COLLECTIONS: Collection[] = Object.entries(ENTRIES).map(([id, c]) => ({ id, ...c }));

export const collectionById = (id: string) => COLLECTIONS.find((c) => c.id === id);

export interface Place {
  collection: Collection;
  /** Position in the collection, from 1. */
  at: number;
  previous: string | null;
  next: string | null;
}

/** Where a course stands in each collection it is in. */
export function placesOf(code: string): Place[] {
  return COLLECTIONS.flatMap((collection) => {
    const i = collection.courses.indexOf(code);
    if (i < 0) return [];
    const { courses } = collection;
    return {
      collection,
      at: i + 1,
      previous: courses[i - 1] ?? null,
      next: courses[i + 1] ?? null
    };
  });
}
