import { error, redirect } from '@sveltejs/kit';
import type { PageServerLoad } from './$types';
import { fetchSavedCourse, fetchBom, fetchScene, RateLimitedError, BusyError } from '$lib/api';
import { bomSections } from '$lib/bom';
import { localPath } from '$lib/i18n/links';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = async ({ params, fetch, locals }) => {
  const code = params.code.trim().toUpperCase();
  // One address per course, so links and search engines agree on it.
  if (code !== params.code) {
    throw redirect(301, localPath(`/course/${encodeURIComponent(code)}/print`, locals.lang));
  }
  const m = t(locals.lang);
  let saved, bom, scene;
  try {
    [saved, bom, scene] = await Promise.all([
      fetchSavedCourse(code, fetch),
      fetchBom(code, fetch),
      fetchScene(code, fetch).catch(() => null)
    ]);
  } catch (e) {
    if (e instanceof RateLimitedError) throw error(429, m.course.tooManyLookups(e.retryAfter));
    if (e instanceof BusyError) throw error(503, m.course.busy(e.retryAfter));
    throw e;
  }
  if (!saved || !bom) throw error(404, m.course.notFound(code));

  const ts = saved.course.meta_data.creation_timestamp;
  const title = saved.course.meta_data.title.trim() || scene?.title.trim() || code;
  return {
    code,
    title,
    version: t(locals.lang).course.editions[saved.header.version] ?? saved.header.version,
    created: ts > 0 ? new Date(ts).toISOString().slice(0, 10) : null,
    sections: bomSections(bom, locals.lang),
    scene,
    seo: { title: m.print.pageTitle(title, code), description: m.print.description(title, code) }
  };
};
