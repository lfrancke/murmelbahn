import type { RequestHandler } from './$types';
import { fetchCourseIndex } from '$lib/api';
import { generatorEnabled } from '$lib/server/flags';
import { sitemap } from '$lib/sitemap';

const PATHS = [
  '/',
  '/courses',
  '/build',
  '/generate',
  '/pieces',
  '/sets',
  '/sets/compare',
  '/stats',
  '/about'
];

export const GET: RequestHandler = async ({ url, fetch }) => {
  const paths = generatorEnabled() ? PATHS : PATHS.filter((p) => p !== '/generate');
  // The index lives in the backend's memory, so this costs no database query.
  const index = await fetchCourseIndex(fetch).catch(() => null);
  return new Response(sitemap(url.origin, paths, index), {
    headers: {
      'Content-Type': 'application/xml; charset=utf-8',
      // A list without the courses is only a stopgap.
      'Cache-Control': index ? 'public, max-age=21600' : 'no-store'
    }
  });
};
