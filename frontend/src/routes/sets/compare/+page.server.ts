import type { PageServerLoad } from './$types';
import { fetchSets, localName, localNote } from '$lib/api';
import { t } from '$lib/i18n/messages';
import { comparedIds, comparePieces, setPictures, setPieces } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, locals, url }) => {
  const raw = Object.values(await fetchSets(fetch));
  const byId = new Map(raw.map((s) => [s.id, s]));
  const pictures = setPictures(raw);
  const compared = comparedIds(url.searchParams, new Set(byId.keys())).map((id) => {
    const set = byId.get(id)!;
    return {
      id,
      name: localName(set, locals.lang),
      note: localNote(set, locals.lang),
      pieces: setPieces(set.content)
    };
  });
  return {
    choices: raw.map((s) => ({ id: s.id, name: localName(s, locals.lang) })),
    compared: compared.map(({ id, name, note, pieces }) => ({
      id,
      name,
      note,
      pictures: pictures[id],
      total: pieces.reduce((n, p) => n + p.count, 0)
    })),
    rows: comparePieces(compared.map((s) => s.pieces)),
    seo: {
      title: t(locals.lang).sets.comparePageTitle,
      description: t(locals.lang).sets.compareDescription
    }
  };
};
