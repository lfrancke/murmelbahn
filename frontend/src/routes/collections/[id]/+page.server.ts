import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { collectionById } from '$lib/collections';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = async ({ params, fetch, locals }) => {
  const m = t(locals.lang);
  const collection = collectionById(params.id);
  if (!collection) throw error(404, m.collections.notFound);
  const index = await fetchCourseIndex(fetch).catch(() => null);
  const byCode = new Map(index?.courses.map((c) => [c.code, c]));
  return {
    id: collection.id,
    name: collection.name[locals.lang],
    text: collection.text[locals.lang],
    courses: collection.courses.map((code) => {
      const c = byCode.get(code);
      return { code, title: c?.title || code, pieces: c?.pieces ?? null };
    }),
    seo: {
      title: m.collections.setTitle(collection.name[locals.lang]),
      description: collection.text[locals.lang]
    }
  };
};
