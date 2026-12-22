import type { RequestHandler } from './$types';
import { localPath } from '$lib/i18n/links';

const CACHE_HEADERS = {
  'Content-Type': 'text/plain; charset=utf-8',
  'Cache-Control': 'public, max-age=3600'
};

/**
 * Crawlers that collect training data. Every course page costs the backend a
 * simulation, and these walk all of them, so they only get the overview pages.
 */
const TRAINING_CRAWLERS = [
  'GPTBot',
  'CCBot',
  'ClaudeBot',
  'anthropic-ai',
  'Google-Extended',
  'Applebot-Extended',
  'Bytespider',
  'Amazonbot',
  'meta-externalagent',
  'PerplexityBot',
  'cohere-ai'
];

/** Paths that are expensive to render or not worth indexing for anyone. */
const EXPENSIVE = [
  '/api/',
  '/lookup',
  '/lang',
  ...['/course/*/print', '/generate?'].flatMap((p) => [p, localPath(p, 'de')])
];

export const GET: RequestHandler = ({ url }) => {
  const everyone = EXPENSIVE.map((path) => `Disallow: ${path}`).join('\n');
  const training = TRAINING_CRAWLERS.map(
    (ua) => `User-agent: ${ua}\nAllow: /$\nAllow: /llms.txt\nDisallow: /`
  ).join('\n\n');
  const body = `# Murmelbahn, an unofficial GraviTrax course index.
# Search engines and answer assistants are welcome. Crawlers that collect
# training data get the overview in ${url.origin}/llms.txt instead of every course.

User-agent: *
${everyone}
Crawl-delay: 5
Allow: /

${training}

Sitemap: ${url.origin}/sitemap.xml
`;
  return new Response(body, { headers: CACHE_HEADERS });
};
