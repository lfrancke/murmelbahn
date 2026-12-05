import type { PageServerLoad } from './$types';
import { env } from '$env/dynamic/private';
import { t } from '$lib/i18n/messages';
import { fetchCourseIndex, fetchScene } from '$lib/api';

/** Course shown on the home page; its marble rolls from start to finish. */
const DEFAULT_FEATURED = 'EGIUAEOZS6';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const featured = env.FEATURED_COURSE ?? DEFAULT_FEATURED;
  // The home page works without both: the hero falls back to the plain
  // lookup and the count is left out.
  const [scene, index] = await Promise.all([
    fetchScene(featured, fetch).catch(() => null),
    fetchCourseIndex(fetch).catch(() => null)
  ]);
  return {
    scene,
    courseCount: index?.courses.length ?? null,
    seo: { title: undefined, description: t(locals.lang).site.defaultDescription }
  };
};
