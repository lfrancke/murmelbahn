import type { PageServerLoad } from './$types';
import { fetchSets, englishName, localName } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { setPictures } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = await fetchSets(fetch);
  const pictures = setPictures(Object.values(raw));
  const sets = Object.values(raw)
    .map((s) => {
      const content = Object.fromEntries(Object.entries(s.content).filter(([, n]) => n > 0));
      return {
        id: s.id,
        name: localName(s, locals.lang),
        english: englishName(s),
        german: s.names.find((n) => n.language_code === 'de')?.name ?? null,
        pieces: Object.values(content).reduce((a, b) => a + b, 0),
        pictures: pictures[s.id],
        content
      };
    })
    .filter((s) => s.pieces > 0)
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    sets,
    seo: {
      title: t(locals.lang).build.pageTitle,
      description: t(locals.lang).build.description
    }
  };
};
