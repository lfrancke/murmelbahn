import type { PageServerLoad } from './$types';
import { fetchSets, localName, localNote } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { setPictures, setPieces } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = await fetchSets(fetch);
  const pictures = setPictures(Object.values(raw));
  const sets = Object.values(raw)
    .map((s) => ({
      id: s.id,
      name: localName(s, locals.lang),
      pictures: pictures[s.id],
      note: localNote(s, locals.lang),
      pieces: setPieces(s.content)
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
