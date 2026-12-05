import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { piecesInIndex } from '$lib/pieces';

export const load: PageServerLoad = async ({ fetch }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  if (!index) throw error(503, 'The piece list is not available right now.');
  return {
    pieces: piecesInIndex(index),
    total: index.courses.length,
    seo: {
      title: 'Pieces',
      description: 'Every GraviTrax piece the saved courses use, and which courses use it.'
    }
  };
};
