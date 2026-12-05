import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { coursesWithPiece } from '$lib/pieces';

export const load: PageServerLoad = async ({ fetch, params }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  if (!index) throw error(503, 'The course list is not available right now.');
  const { label, courses } = coursesWithPiece(index, params.part);
  if (!label) throw error(404, 'No saved course uses this piece.');
  return {
    label,
    courses,
    seo: {
      title: `Courses with the ${label}`,
      description: `${courses.length} saved GraviTrax courses that use the ${label}.`
    }
  };
};
