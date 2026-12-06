import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchPlaceable, fetchSets, type PlaceablePiece } from '$lib/api';
import { decodeParams, encodeParams, engineOf, randomSeed } from '$lib/generator';
import { defaultEngine, generatorEnabled } from '$lib/server/flags';
import { t } from '$lib/i18n/messages';

// The server only renders the form. Generating happens in the browser, so
// hover preloads, crawlers and link previews never start a generation.
export const load: PageServerLoad = async ({ url, fetch, locals }) => {
  if (!generatorEnabled()) throw error(404, 'Not found');
  const raw = url.searchParams.get('p');
  const params = raw ? decodeParams(raw) : null;
  const engine = defaultEngine();
  const [placeable, sets] = await Promise.all([
    fetchPlaceable(fetch, engineOf(params, engine)).catch(() => [] as PlaceablePiece[]),
    fetchSets(fetch).catch(() => ({}))
  ]);
  // What each box holds, so the page can tell which pieces the boxes have.
  const setContents = Object.fromEntries(
    Object.values(sets).map((s) => [s.id, s.content] as const)
  );
  const m = t(locals.lang).generate;
  const seo = { title: m.pageTitle, description: m.description };
  if (!raw) return { placeable, setContents, engine, params: null, error: null, seo };
  if (!params) {
    return { placeable, setContents, engine, params: null, error: m.badLink, seo };
  }
  // A link without a seed gets one, so the address always reproduces the result.
  if (params.seed === undefined) {
    throw redirect(303, `/generate?p=${encodeParams({ ...params, seed: randomSeed() })}`);
  }
  return { placeable, setContents, engine, params, error: null, seo };
};
