import { MOVED_KEYS } from '$lib/moved';

const CRAWLER = /bot|crawl|spider|slurp|preview|externalhit|curl|wget/i;

/**
 * The answer to a request at a former address, or null where that address
 * keeps working: the API has users with fixed links, and tabs opened there
 * still load their data.
 */
export function fromFormerHost(
  request: Request,
  url: URL,
  { formerHosts, origin }: { formerHosts: string; origin: string }
): Response | null {
  const host = (request.headers.get('host') ?? '').replace(/:\d+$/, '').toLowerCase();
  if (!origin || !host || !formerHosts.split(/\s+/).includes(host)) return null;
  if (request.method !== 'GET' && request.method !== 'HEAD') return null;
  if (/^\/(api|_app)\/|^\/metrics$|\/__data\.json$/.test(url.pathname)) return null;

  const target = origin + url.pathname + url.search;
  const browser =
    request.headers.get('accept')?.includes('text/html') &&
    !CRAWLER.test(request.headers.get('user-agent') ?? 'bot');
  if (!browser) {
    return new Response(null, {
      status: 301,
      headers: { location: target, vary: 'accept, user-agent' }
    });
  }
  return new Response(handover(target), {
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'cache-control': 'no-store',
      vary: 'accept, user-agent'
    }
  });
}

const escaped = (text: string) =>
  text.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** A page that takes along what this browser keeps for the former address. */
function handover(target: string): string {
  const link = escaped(target);
  const json = JSON.stringify(target).replace(/</g, '\\u003c');
  return `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Murmelbahn</title><link rel="canonical" href="${link}"><noscript><meta http-equiv="refresh" content="0;url=${link}"></noscript><script>
let hash = location.hash.slice(1);
try {
  const kept = {};
  for (const key of ${JSON.stringify(MOVED_KEYS)}) {
    const value = localStorage.getItem(key);
    if (value !== null) kept[key] = value;
  }
  if (Object.keys(kept).length) {
    hash = 'moved=' + encodeURIComponent(JSON.stringify(kept)) + (hash && '&' + hash);
  }
} catch {}
location.replace(${json} + (hash && '#' + hash));
</script><body style="font:1.1rem/1.5 system-ui;margin:3rem auto;max-width:32rem;padding:0 1rem"><p><a href="${link}">${link}</a>`;
}
