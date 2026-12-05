import { redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchPlaceable, generateCourses } from '$lib/api';
import { decodeParams, encodeParams, randomSeed } from '$lib/generator';

export const load: PageServerLoad = async ({ url, fetch, getClientAddress }) => {
  const placeable = await fetchPlaceable(fetch).catch(() => [] as string[]);
  const raw = url.searchParams.get('p');
  const seo = {
    title: 'Generate a course',
    description:
      'Generate new GraviTrax courses from the boxes you own, with building instructions.'
  };
  if (!raw) return { placeable, params: null, result: null, error: null, seo };

  const params = decodeParams(raw);
  if (!params) {
    return {
      placeable,
      params: null,
      result: null,
      error: 'This link does not hold a course.',
      seo
    };
  }
  // A link without a seed gets one, so the address always reproduces the result.
  if (params.seed === undefined) {
    throw redirect(303, `/generate?p=${encodeParams({ ...params, seed: randomSeed() })}`);
  }
  const outcome = await generateCourses(params, fetch, getClientAddress()).catch(() => ({
    error: 'The generator could not be reached. Try again in a moment.',
    status: 503
  }));
  if ('error' in outcome) {
    return { placeable, params, result: null, error: outcome.error, seo };
  }
  return { placeable, params, result: outcome.result, error: null, seo };
};
