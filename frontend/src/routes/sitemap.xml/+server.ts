import type { RequestHandler } from './$types';
import { fetchCourseIndex, fetchSets } from '$lib/api';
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
  // Both live in the backend's memory, so this costs no database query.
  const [index, sets] = await Promise.all([
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch)
      .then((all) => Object.keys(all).sort())
      .catch(() => [])
  ]);
  return new Response(sitemap(url.origin, paths, index, sets), {
    headers: {
      'Content-Type': 'application/xml; charset=utf-8',
      // A list without the courses or sets is only a stopgap.
      'Cache-Control': index && sets.length > 0 ? 'public, max-age=21600' : 'no-store'
    }
  });
};
