import { error } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { coursesWithPiece } from '$lib/pieces';
import { t } from '$lib/i18n/messages';
import { localPieceName } from '$lib/scene/names';

export const load: PageServerLoad = async ({ fetch, params, locals }) => {
  const index = await fetchCourseIndex(fetch).catch(() => null);
  const m = t(locals.lang);
  if (!index) throw error(503, m.courses.unavailable);
  const { label, courses } = coursesWithPiece(index, params.part);
  if (!label) throw error(404, m.pieces.noCourse);
  const name = localPieceName(label, locals.lang);
  return {
    label,
    courses,
    seo: {
      title: m.pieces.pageTitle(name),
      description: m.pieces.pieceDescription(name)
    }
  };
};
