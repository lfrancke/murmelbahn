import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { piecesInIndex } from '$lib/pieces';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = async ({ fetch, locals }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  const m = t(locals.lang);
  if (!index) throw error(503, m.pieces.unavailable);
  return {
    pieces: piecesInIndex(index),
    total: index.courses.length,
    seo: {
      title: m.nav.pieces,
      description: m.pieces.description
    }
  };
};
