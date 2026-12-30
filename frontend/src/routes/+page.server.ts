import type { PageServerLoad } from './$types';
import { env } from '$env/dynamic/private';
import { t } from '$lib/i18n/messages';
import { fetchCourseIndex, fetchScene, fetchSets } from '$lib/api';
import { goodCourses } from '$lib/pieces';
import { setCategory, setLine, setPictures } from '$lib/sets';

/** Course shown on the home page; its marble rolls from start to finish. */
const DEFAULT_FEATURED = 'EGIUAEOZS6';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const featured = env.FEATURED_COURSE ?? DEFAULT_FEATURED;
  // The home page works without any of them and leaves out what is missing.
  const [scene, index, sets] = await Promise.all([
    fetchScene(featured, fetch).catch(() => null),
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch).catch(() => ({}))
  ]);
  const pictures = setPictures(Object.values(sets));
  // One starter set of each product line.
  const ids = Object.keys(pictures).sort();
  const starters = (['classic', 'pro', 'power'] as const)
    .map((line) => ids.find((id) => setCategory(id) === 'Starter sets' && setLine(id) === line))
    .filter((id) => id !== undefined)
    .map((id) => ({ id, kinds: pictures[id] }));
  return {
    scene,
    courseCount: index?.courses.length ?? null,
    good: goodCourses(index?.courses ?? [], 4).map(({ code, title, pieces, plates }) => ({
      code,
      title,
      pieces,
      plates
    })),
    starters,
    seo: { title: undefined, description: t(locals.lang).site.defaultDescription }
  };
};
