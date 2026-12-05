import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchPlaceable } from '$lib/api';
import { decodeParams, encodeParams, randomSeed } from '$lib/generator';
import { generatorEnabled } from '$lib/server/flags';
import { t } from '$lib/i18n/messages';

// The server only renders the form. Generating happens in the browser, so
// hover preloads, crawlers and link previews never start a generation.
export const load: PageServerLoad = async ({ url, fetch, locals }) => {
  if (!generatorEnabled()) throw error(404, 'Not found');
  const placeable = await fetchPlaceable(fetch).catch(() => [] as string[]);
  const raw = url.searchParams.get('p');
  const m = t(locals.lang).generate;
  const seo = { title: m.pageTitle, description: m.description };
  if (!raw) return { placeable, params: null, error: null, seo };

  const params = decodeParams(raw);
  if (!params) {
    return { placeable, params: null, error: m.badLink, seo };
  }
  // A link without a seed gets one, so the address always reproduces the result.
  if (params.seed === undefined) {
    throw redirect(303, `/generate?p=${encodeParams({ ...params, seed: randomSeed() })}`);
  }
  return { placeable, params, error: null, seo };
};
