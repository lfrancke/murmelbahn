import type { PageServerLoad } from './$types';
import { fetchSets, localName } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { pieceLabel } from '$lib/scene/names';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = await fetchSets(fetch);
  const sets = Object.values(raw)
    .map((s) => ({
      id: s.id,
      name: localName(s, locals.lang),
      pieces: [
        ...Object.entries(s.content)
          .filter(([, count]) => count > 0)
          .reduce(
            (m, [part, count]) => m.set(pieceLabel(part), (m.get(pieceLabel(part)) ?? 0) + count),
            new Map<string, number>()
          )
      ]
        .map(([label, count]) => ({ label, count }))
        .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label))
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    sets,
    seo: {
      title: t(locals.lang).sets.title,
      description: t(locals.lang).sets.description
    }
  };
};
