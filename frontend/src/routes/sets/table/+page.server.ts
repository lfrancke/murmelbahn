import type { PageServerLoad } from './$types';
import { fetchSets, localName } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { tableRows, tableSets } from '$lib/set-table';
import { setPictures } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const raw = Object.values(await fetchSets(fetch));
  const pictures = setPictures(raw);
  const rows = tableRows(raw);
  const total = (id: string) => rows.reduce((n, row) => n + (row.counts[id] ?? 0), 0);
  const sets = raw
    .map((s) => ({
      id: s.id,
      name: localName(s, locals.lang),
      pictures: pictures[s.id],
      total: total(s.id)
    }))
    .filter((s) => s.total > 0);
  return {
    sets: tableSets(sets),
    rows,
    seo: {
      title: t(locals.lang).sets.tablePageTitle,
      description: t(locals.lang).sets.tableDescription
    }
  };
};
