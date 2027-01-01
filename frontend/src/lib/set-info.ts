import INFO from '../../data/sets.json';
import type { SetGroup, SetTag } from '$lib/data-rules';

/**
 * What is known about a set besides its pieces, from `data/sets.json`. A field
 * that is missing is not known. `pieces` is Ravensburger's count, which can
 * differ from ours, and `shop` is where the set was listed in December 2026.
 */
export interface SetFacts {
  group: SetGroup;
  tags: SetTag[];
  /** Not made any more. */
  discontinued?: boolean;
  articles?: string[];
  year?: number;
  shop?: 'germany' | 'abroad';
  pieces?: number;
  /** Number of the manual in Ravensburger's download area. */
  manual?: number;
}

const FACTS = INFO as unknown as Record<string, SetFacts>;
const UNLISTED: SetFacts = { group: 'extension', tags: ['classic'] };

export function setFacts(id: string): SetFacts {
  return Object.hasOwn(FACTS, id) ? FACTS[id] : UNLISTED;
}
