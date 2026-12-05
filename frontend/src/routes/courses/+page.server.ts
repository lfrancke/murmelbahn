import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { PAGE_SIZE, filterCourses, parseFilter } from '$lib/courses';
import { piecesInIndex } from '$lib/pieces';

export const load: PageServerLoad = async ({ fetch, url }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  if (!index) throw error(503, 'The course list is not available right now.');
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
    pieces: piecesInIndex(index).map((p) => ({ slug: p.slug, label: p.label })),
    largest: Math.max(0, ...index.courses.map((c) => c.pieces)),
    seo: {
      title: 'Courses',
      description:
        'Browse every saved GraviTrax course: filter by size, plates, pieces and whether you can build it with your boxes.'
    }
  };
};
