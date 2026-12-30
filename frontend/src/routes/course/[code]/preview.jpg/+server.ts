import { env } from '$env/dynamic/private';
import type { RequestHandler } from './$types';

const BASE = env.INTERNAL_API ?? 'http://localhost:8080';

/**
 * The course's picture. It lives next to the course page because robots.txt
 * keeps crawlers out of /api/, and link previews are fetched by crawlers.
 */
export const GET: RequestHandler = async ({ params, url, request }) => {
  const query = new URLSearchParams();
  if (url.searchParams.get('size') === 'card') query.set('size', 'card');
  if (url.searchParams.get('lang') === 'de') query.set('lang', 'de');
  const etag = request.headers.get('if-none-match');
  const upstream = await fetch(
    `${BASE}/api/course/${encodeURIComponent(params.code)}/preview?${query}`,
    { headers: etag ? { 'if-none-match': etag } : {}, signal: AbortSignal.timeout(8000) }
  ).catch(() => null);
  if (!upstream) return new Response('No picture right now', { status: 503 });
  const headers = new Headers();
  for (const name of ['content-type', 'cache-control', 'etag', 'retry-after']) {
    const value = upstream.headers.get(name);
    if (value) headers.set(name, value);
  }
  return new Response(upstream.status === 304 ? null : upstream.body, {
    status: upstream.status,
    headers
  });
};
