import type { PageServerLoad } from './$types';
import { fetchSets, englishName } from '$lib/api';

export const load: PageServerLoad = async ({ fetch }) => {
  const raw = await fetchSets(fetch);
  const sets = Object.values(raw)
    .map((s) => {
      const content = Object.fromEntries(Object.entries(s.content).filter(([, n]) => n > 0));
      return {
        id: s.id,
        name: englishName(s),
        german: s.names.find((n) => n.language_code === 'de')?.name ?? null,
        pieces: Object.values(content).reduce((a, b) => a + b, 0),
        content
      };
    })
    .filter((s) => s.pieces > 0)
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    sets,
    seo: {
      title: 'My boxes',
      description:
        'Tell us which GraviTrax boxes you own and see every saved course you can build, and which ones are only a few pieces away.'
    }
  };
};
