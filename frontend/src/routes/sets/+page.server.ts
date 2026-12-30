import type { PageServerLoad } from './$types';
import { fetchSets, localName, localNote } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { setPictures } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = Object.values(await fetchSets(fetch));
  const pictures = setPictures(raw);
  const sets = raw
    .map((s) => ({
      id: s.id,
      name: localName(s, locals.lang),
      pictures: pictures[s.id],
      note: localNote(s, locals.lang),
      pieces: Object.values(s.content).reduce((a, b) => a + b, 0)
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    sets,
    seo: {
      title: t(locals.lang).sets.pageTitle,
      description: t(locals.lang).sets.description
    }
  };
};
