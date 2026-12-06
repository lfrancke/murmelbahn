import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { PAGE_SIZE, filterCourses, parseFilter } from '$lib/courses';
import { piecesInIndex } from '$lib/pieces';
import { t } from '$lib/i18n/messages';
import { localPieceName } from '$lib/scene/names';

export const load: PageServerLoad = async ({ fetch, url, locals }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  const m = t(locals.lang);
  if (!index) throw error(503, m.courses.unavailable);
  const filter = parseFilter(url.searchParams);
  const matching = filterCourses(index.courses, filter);
  const pages = Math.max(1, Math.ceil(matching.length / PAGE_SIZE));
  const page = Math.min(filter.page, pages);
  return {
    filter: { ...filter, page },
    courses: matching.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE),
    matching: matching.length,
    total: index.courses.length,
    pages,
    pieces: piecesInIndex(index)
      .map((p) => ({ slug: p.slug, label: localPieceName(p.label, locals.lang) }))
      .sort((a, b) => a.label.localeCompare(b.label, locals.lang)),
    largest: index.courses.reduce((most, c) => Math.max(most, c.pieces), 0),
    seo: {
      title: m.nav.courses,
      description: m.courses.description
    }
  };
};
