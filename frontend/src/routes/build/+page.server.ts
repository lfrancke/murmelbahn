import { redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import {
  englishName,
  fetchPlaceable,
  fetchSets,
  localName,
  type PlaceablePiece,
  type SetList
} from '$lib/api';
import { decodeParams, encodeParams, randomSeed } from '$lib/generator';
import { localPath } from '$lib/i18n/links';
import { t } from '$lib/i18n/messages';
import { generatorEnabled } from '$lib/server/flags';
import { setPictures } from '$lib/sets';

// Generating happens in the browser, so hover preloads, crawlers and link
// previews never start it. The parameters are untracked: the page reads them
// itself, and a new course must not load the boxes again.
export const load: PageServerLoad = async ({ url, untrack, fetch, locals }) => {
  const raw = untrack(() => url.searchParams.get('p'));
  const params = raw ? decodeParams(raw) : null;
  // A link without a seed gets one, so the address always reproduces the result.
  if (params && params.seed === undefined) {
    const p = encodeParams({ ...params, seed: randomSeed() });
    throw redirect(303, localPath(`/build?p=${p}`, locals.lang));
  }
  const [list, placeable] = await Promise.all([
    // A shared course needs no boxes, so it opens without them as well.
    fetchSets(fetch).catch((e): SetList => {
      if (params) return {};
      throw e;
    }),
    generatorEnabled() ? fetchPlaceable(fetch).catch((): PlaceablePiece[] => []) : []
  ]);
  const pictures = setPictures(Object.values(list));
  const sets = Object.values(list)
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
  const m = t(locals.lang).build;
  return {
    sets,
    placeable,
    // Every generated course has an address, and none belongs in a search engine.
    seo: { title: m.pageTitle, description: m.description, noindex: raw !== null }
  };
};
