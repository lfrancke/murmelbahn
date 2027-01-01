import type { PageServerLoad } from './$types';
import { fetchSets, localName, localNote } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { setFacts } from '$lib/set-info';
import { setPictures } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = Object.values(await fetchSets(fetch));
  const pictures = setPictures(raw);
  const sets = raw
    .map((s) => {
      const facts = setFacts(s.id);
      return {
        id: s.id,
        name: localName(s, locals.lang),
        words: [...s.names.map((n) => n.name), ...(facts.articles ?? [])].join(' '),
        pictures: pictures[s.id],
        note: localNote(s, locals.lang),
        facts,
        pieces: Object.values(s.content).reduce((a, b) => a + b, 0)
      };
    })
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    sets,
    seo: {
      title: t(locals.lang).sets.pageTitle,
      description: t(locals.lang).sets.description
    }
  };
};
