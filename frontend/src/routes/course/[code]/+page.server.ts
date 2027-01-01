import { linkPicture } from '$lib/pictures';
import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import {
  fetchBom,
  fetchCourseIndex,
  fetchSavedCourse,
  fetchScene,
  fetchSets,
  RateLimitedError,
  BusyError
} from '$lib/api';
import { bomSections } from '$lib/bom';
import { localPath } from '$lib/i18n/links';
import { placesOf } from '$lib/collections';
import { courseText } from '$lib/course-text';
import { t } from '$lib/i18n/messages';
import { courseExtras } from '$lib/server/course-extras';
import { isGeneratedLabel } from '$lib/redirect';

export const load: PageServerLoad = async ({ params, fetch, locals }) => {
  const code = params.code.trim().toUpperCase();
  // One address per course, so links and search engines agree on it.
  if (code !== params.code) {
    throw redirect(301, localPath(`/course/${encodeURIComponent(code)}`, locals.lang));
  }
  const m = t(locals.lang).course;
  if (isGeneratedLabel(code)) throw error(404, m.generatedLabel(code));
  let saved, bom, scene, index, sets;
  try {
    [saved, bom, scene, index, sets] = await Promise.all([
      fetchSavedCourse(code, fetch),
      fetchBom(code, fetch),
      // The page still works without the 3D model if the scene fails.
      fetchScene(code, fetch).catch(() => null),
      fetchCourseIndex(fetch).catch(() => null),
      fetchSets(fetch).catch(() => null)
    ]);
  } catch (e) {
    if (e instanceof RateLimitedError) throw error(429, m.tooManyLookups(e.retryAfter));
    if (e instanceof BusyError) throw error(503, m.busy(e.retryAfter));
    throw e;
  }
  if (!saved || !bom) throw error(404, m.notFound(code));

  // SkyTrax and other new-app courses arrive with a zeroed metadata header: no
  // title and a zero creation timestamp. Fall back to the code as the name, and
  // omit the date rather than showing 1970-01-01.
  const ts = saved.course.meta_data.creation_timestamp;
  const rawTitle = saved.course.meta_data.title.trim();
  const sceneTitle = scene?.title.trim() ?? '';
  const title = rawTitle || sceneTitle || code;
  const created = ts > 0 ? new Date(ts).toISOString().slice(0, 10) : null;
  const sections = bomSections(bom, locals.lang);

  const listed = index?.courses.find((c) => c.code === code);
  const about =
    index && listed ? courseText(listed, index, sets?.starter?.content, locals.lang) : null;

  return {
    code,
    title,
    about: about?.text ?? null,
    extras: courseExtras(code),
    collections: placesOf(code).map((place) => ({
      id: place.collection.id,
      name: place.collection.name[locals.lang],
      at: place.at,
      all: place.collection.courses.length,
      previous: place.previous,
      next: place.next
    })),
    version: m.editions[saved.header.version] ?? saved.header.version,
    created,
    sections,
    scene,
    seo: {
      title: m.pageTitle(title, code),
      description: about?.description ?? m.description(title, code),
      image: linkPicture(code, locals.lang)
    }
  };
};
