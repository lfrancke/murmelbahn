import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchPlaceable } from '$lib/api';
import { decodeParams, encodeParams, randomSeed } from '$lib/generator';
import { generatorEnabled } from '$lib/server/flags';

// The server only renders the form. Generating happens in the browser, so
// hover preloads, crawlers and link previews never start a generation.
export const load: PageServerLoad = async ({ url, fetch }) => {
  if (!generatorEnabled()) throw error(404, 'Not found');
  const placeable = await fetchPlaceable(fetch).catch(() => [] as string[]);
  const raw = url.searchParams.get('p');
  const seo = {
    title: 'Generate a course',
    description:
      'Generate new GraviTrax courses from the boxes you own, with building instructions.'
  };
  if (!raw) return { placeable, params: null, error: null, seo };

  const params = decodeParams(raw);
  if (!params) {
    return { placeable, params: null, error: 'This link does not hold a course.', seo };
  }
  // A link without a seed gets one, so the address always reproduces the result.
  if (params.seed === undefined) {
    throw redirect(303, `/generate?p=${encodeParams({ ...params, seed: randomSeed() })}`);
  }
  return { placeable, params, error: null, seo };
};
