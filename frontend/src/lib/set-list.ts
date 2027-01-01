import { fold } from '$lib/fold';
import { SET_TAGS, type SetTag } from '$lib/data-rules';
import type { SetFacts } from '$lib/set-info';

export interface ListedSet {
  id: string;
  name: string;
  /** Every name and number somebody may look for. */
  words: string;
  facts: SetFacts;
}

export function readTag(params: URLSearchParams): SetTag | null {
  const tag = params.get('tag');
  return SET_TAGS.find((known) => known === tag) ?? null;
}

/** Sets with a tag that somebody owns and whose names or numbers have the words. */
export function listedSets<T extends ListedSet>(
  sets: T[],
  { tag, mine, q }: { tag: SetTag | null; mine: boolean; q: string },
  owned: Record<string, number>
): T[] {
  const words = fold(q).split(' ').filter(Boolean);
  return sets.filter(
    (s) =>
      (!tag || s.facts.tags.includes(tag)) &&
      (!mine || owned[s.id] > 0) &&
      words.every((word) => fold(s.words).includes(word))
  );
}
