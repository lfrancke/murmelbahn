import { redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex, fetchSets, localName, type SetList } from '$lib/api';
import { localPath } from '$lib/i18n/links';
import { t } from '$lib/i18n/messages';
import { MAX_QUERY, asCode, courseAt, search } from '$lib/search';
import { setPictures } from '$lib/sets';

export const load: PageServerLoad = async ({ fetch, url, locals }) => {
  const m = t(locals.lang).search;
  const seo = { title: m.pageTitle, description: m.description, noindex: true };
  const q = (url.searchParams.get('q') ?? '').trim().slice(0, MAX_QUERY);
  if (!q) return { q, found: null, code: null, unavailable: false, seo };
  const [index, raw] = await Promise.all([
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch).catch((): SetList => ({}))
  ]);
  const code = courseAt(q, index);
  if (code) throw redirect(303, localPath(`/course/${code}`, locals.lang));
  const { courses, sets, ...found } = search(q, locals.lang, index, Object.values(raw));
  const pictures = setPictures(Object.values(raw));
  return {
    q,
    found: {
      ...found,
      courses: courses.map(({ code, title, pieces }) => ({ code, title, pieces })),
      sets: sets.map((id) => ({
        id,
        name: localName(raw[id], locals.lang),
        pictures: pictures[id]
      }))
    },
    // Ten letters may be a code as well as a word.
    code: asCode(q),
    unavailable: index === null,
    seo
  };
};
