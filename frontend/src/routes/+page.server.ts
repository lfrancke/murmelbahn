import type { PageServerLoad } from './$types';
import { env } from '$env/dynamic/private';
import { t } from '$lib/i18n/messages';
import { fetchCourseIndex, fetchScene, fetchSets, type SetList } from '$lib/api';
import { checkCourse } from '$lib/inventory';
import { goodCourses } from '$lib/pieces';
import { setPictures } from '$lib/sets';

/** Course shown on the home page; all its marbles reach the finish. */
const DEFAULT_FEATURED = 'KCQY6RDJV9';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const featured = env.FEATURED_COURSE ?? DEFAULT_FEATURED;
  // The home page works without any of them and leaves out what is missing.
  const [scene, index, sets] = await Promise.all([
    fetchScene(featured, fetch).catch(() => null),
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch).catch((): SetList => ({}))
  ]);
  const pictures = setPictures(Object.values(sets));
  // For whoever just unpacked their first box.
  const first = sets['starter']?.content;
  const beginner = (index?.courses ?? []).filter(
    (c) => first && checkCourse(first, c).missingTotal === 0
  );
  // One starter set of each product line.
  const ids = Object.keys(pictures).sort();
  const starters = ['starter', 'pro_starter_extreme', 'power_starter_launch']
    .filter((id) => ids.includes(id))
    .map((id) => ({ id, kinds: pictures[id] }));
  return {
    scene,
    courseCount: index?.courses.length ?? null,
    good: goodCourses(beginner, 4).map(({ code, title, pieces, plates }) => ({
      code,
      title,
      pieces,
      plates
    })),
    starters,
    seo: { title: undefined, description: t(locals.lang).site.defaultDescription }
  };
};
