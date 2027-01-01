import type { RequestHandler } from './$types';
import { fetchCourseIndex, fetchSets } from '$lib/api';
import { sitemap } from '$lib/sitemap';

const PATHS = [
  '/',
  '/build',
  '/courses',
  '/collections',
  '/pieces',
  '/sets',
  '/sets/table',
  '/sets/compare',
  '/stats',
  '/about'
];

export const GET: RequestHandler = async ({ url, fetch }) => {
  // Both live in the backend's memory, so this costs no database query.
  const [index, sets] = await Promise.all([
    fetchCourseIndex(fetch).catch(() => null),
    fetchSets(fetch)
      .then((all) => Object.keys(all).sort())
      .catch(() => [])
  ]);
  return new Response(sitemap(url.origin, PATHS, index, sets), {
    headers: {
      'Content-Type': 'application/xml; charset=utf-8',
      // A list without the courses or sets is only a stopgap.
      'Cache-Control': index && sets.length > 0 ? 'public, max-age=21600' : 'no-store'
    }
  });
};
