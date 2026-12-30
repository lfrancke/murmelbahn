import type { RequestHandler } from './$types';
import { localPath } from '$lib/i18n/links';

const CACHE_HEADERS = {
  'Content-Type': 'text/plain; charset=utf-8',
  'Cache-Control': 'public, max-age=3600'
};

/** Paths that are expensive to render or not worth indexing for anyone. */
const EXPENSIVE = [
  '/api/',
  '/lookup',
  '/lang',
  ...['/course/*/print', '/build?', '/generate?'].flatMap((p) => [p, localPath(p, 'de')])
];

export const GET: RequestHandler = ({ url }) => {
  const everyone = EXPENSIVE.map((path) => `Disallow: ${path}`).join('\n');
  const body = `# Murmelbahn, an unofficial GraviTrax course index.
# Every crawler is welcome, including those of AI assistants.
# ${url.origin}/llms.txt has an overview.

User-agent: *
${everyone}
Crawl-delay: 5
Allow: /

Sitemap: ${url.origin}/sitemap.xml
`;
  return new Response(body, { headers: CACHE_HEADERS });
};
