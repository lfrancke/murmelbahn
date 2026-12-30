import type { Handle, HandleFetch, RequestEvent } from '@sveltejs/kit';
import { env } from '$env/dynamic/private';
import { LANG_COOKIE, pickLang, type Lang } from '$lib/i18n/lang';
import { t } from '$lib/i18n/messages';
import { localPath, pathLang } from '$lib/i18n/links';
import { withClientAddress } from '$lib/forward';
import { barePath } from '$lib/i18n/links';
import { dropTracking, dropUnread, freshFor, shelfOf, type Shelf } from '$lib/server/cache-rules';
import { fromFormerHost } from '$lib/server/former-host';
import { OverloadedError, ResponseCache } from '$lib/server/response-cache';

const BASE = env.INTERNAL_API ?? 'http://localhost:8080';

/**
 * Longest wait for the backend. Without it a stalled backend holds every Node
 * connection until the proxy's connection limit blocks static pages as well.
 */
const BACKEND_TIMEOUT_MS = 8000;

const SECURITY_HEADERS: Record<string, string> = {
  'strict-transport-security': 'max-age=31536000',
  'x-content-type-options': 'nosniff',
  'referrer-policy': 'strict-origin-when-cross-origin',
  'permissions-policy': 'camera=(), microphone=(), geolocation=()',
  'x-frame-options': 'DENY'
};

function secured(response: Response): Response {
  for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
    if (!response.headers.has(name)) response.headers.set(name, value);
  }
  return response;
}

/**
 * The visitor's address. With ADDRESS_HEADER set (Fly-Client-IP in the
 * image), adapter-node throws for requests that lack the header, such as
 * local runs of the image; those share one rate-limit bucket instead.
 */
function clientAddress(event: RequestEvent): string {
  try {
    return event.getClientAddress();
  } catch {
    return 'unknown';
  }
}

const MB = 1024 * 1024;
const cacheMb = Number(env.CACHE_MB) || 56;

/** Finished answers, see `shelfOf`. Shares of the memory add up to one. */
const shelf = (share: number, slots: number, queue: number) =>
  new ResponseCache({ maxBytes: cacheMb * share * MB, slots, queue });
const shelves: Record<Shelf, ResponseCache> = {
  pages: shelf(0.15, 6, 60),
  searches: shelf(0.05, 2, 30),
  // Unknown codes wait for Ravensburger, up to several seconds each.
  courses: shelf(0.35, 12, 80),
  // A list of courses asks for dozens at a time.
  pictures: shelf(0.45, 3, 300)
};

export const handle: Handle = async (input) => {
  const { event } = input;
  const started = performance.now();
  dropTracking(event.url);
  let state = '-';
  let response =
    fromFormerHost(event.request, event.url, {
      formerHosts: env.FORMER_HOSTS ?? '',
      origin: env.ORIGIN ?? ''
    }) ?? towardsGerman(event);
  if (!response) {
    try {
      ({ response, state } = await kept(input));
    } catch (e) {
      if (!(e instanceof OverloadedError)) throw e;
      response = overloaded();
      state = 'full';
    }
  }
  response = compressed(event.request, secured(response));
  logRequest(event, response.status, performance.now() - started, state);
  return response;
};

/** The answer from memory where that is allowed, otherwise a new one. */
async function kept(input: Parameters<Handle>[0]) {
  const { event } = input;
  const path = barePath(event.url.pathname);
  const ttl = event.request.method === 'GET' ? freshFor(path, event.url.searchParams) : null;
  if (ttl === null) return { response: await route(input), state: '-' };
  dropUnread(event.url, path);
  // Page data has its own address, and what it left out as unchanged.
  const own = event.isDataRequest ? new URL(event.request.url) : event.url;
  if (event.isDataRequest) dropUnread(own, barePath(own.pathname));
  // Files and data exist once, but may still go by the visitor's language.
  const key = `${visitorLang(event)} ${own.pathname}${own.search}`;
  const { response, state } = await shelves[shelfOf(path, event.url.search)].respond(
    key,
    ttl,
    event.request,
    async () => route(input)
  );
  // Browsers ask whether their copy is current, which costs next to nothing.
  if (!response.headers.has('cache-control')) response.headers.set('cache-control', 'no-cache');
  return { response, state };
}

function overloaded(): Response {
  const line = (lang: Lang) => `<p lang="${lang}">${t(lang).common.overloaded}</p>`;
  return new Response(
    `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta http-equiv="refresh" content="8"><title>Murmelbahn</title><body style="font:1.1rem/1.5 system-ui;margin:3rem auto;max-width:32rem;padding:0 1rem"><h1>Murmelbahn</h1>${line('de')}${line('en')}`,
    {
      status: 503,
      headers: {
        'content-type': 'text/html; charset=utf-8',
        'retry-after': '8',
        'cache-control': 'no-store'
      }
    }
  );
}

/** One line per request, so crawlers and slow pages show up in the logs. */
function logRequest(event: RequestEvent, status: number, ms: number, state: string) {
  const agent = (event.request.headers.get('user-agent') ?? '-').slice(0, 120);
  console.log(
    `${status} ${Math.round(ms)}ms ${state} ${event.request.method} ${event.url.pathname} ua="${agent}"`
  );
}

/**
 * adapter-node serves prebuilt files compressed but not rendered pages or the
 * backend's JSON, which Node's fetch has unpacked. Kept answers are packed
 * already.
 */
function compressed(request: Request, response: Response): Response {
  const type = response.headers.get('content-type') ?? '';
  const text = /^(text\/html|application\/(xml|json))/.test(type);
  const gzip = request.headers.get('accept-encoding')?.includes('gzip');
  if (!text || !gzip || !response.body || response.headers.has('content-encoding')) {
    return response;
  }
  const headers = new Headers(response.headers);
  headers.delete('content-length');
  headers.set('content-encoding', 'gzip');
  headers.append('vary', 'accept-encoding');
  return new Response(response.body.pipeThrough(new CompressionStream('gzip')), {
    status: response.status,
    statusText: response.statusText,
    headers
  });
}

const route: Handle = async ({ event, resolve }) => {
  // Fly scrapes /metrics from inside its network. Requests through the public
  // proxy carry Fly-Client-IP and must not read it.
  if (event.url.pathname === '/metrics' && event.request.headers.has('fly-client-ip')) {
    return new Response('Not found', { status: 404 });
  }
  // Forward the JSON/CSV API and the Prometheus metrics to the Rust backend.
  // Everything else is served by SvelteKit.
  const path = event.url.pathname;
  if (path.startsWith('/api/') || path === '/metrics') {
    const target = `${BASE}${path}${event.url.search}`;
    const method = event.request.method;
    const body =
      method === 'GET' || method === 'HEAD' ? undefined : await event.request.arrayBuffer();
    const headers: Record<string, string> = {
      'content-type': event.request.headers.get('content-type') ?? 'application/json',
      // The backend rate-limits per client, so it needs the real address.
      'x-forwarded-for': clientAddress(event)
    };
    const ifNoneMatch = event.request.headers.get('if-none-match');
    if (ifNoneMatch) headers['if-none-match'] = ifNoneMatch;
    let upstream: Response;
    try {
      upstream = await fetch(target, {
        method,
        headers,
        body,
        // The generator may search for up to 6 s after waiting for its slot.
        signal: AbortSignal.timeout(path.startsWith('/api/generate') ? 20000 : BACKEND_TIMEOUT_MS)
      });
    } catch {
      return new Response('The server is busy, please try again in a moment', {
        status: 503,
        headers: { 'retry-after': '10', 'content-type': 'text/plain; charset=utf-8' }
      });
    }
    const out = new Headers({
      'content-type': upstream.headers.get('content-type') ?? 'application/octet-stream'
    });
    // Caching and rate-limit headers the backend sets must reach the client.
    for (const name of ['cache-control', 'etag', 'retry-after', 'content-disposition']) {
      const value = upstream.headers.get(name);
      if (value) out.set(name, value);
    }
    if (upstream.status === 304 || !upstream.body) {
      return new Response(null, { status: upstream.status, headers: out });
    }
    return new Response(upstream.body, { status: upstream.status, headers: out });
  }
  event.locals.lang = visitorLang(event);
  const response = await resolve(event, {
    transformPageChunk: ({ html }) => html.replace('%lang%', event.locals.lang)
  });
  if (hasGermanTwin(path)) response.headers.append('vary', PAGE_VARY);
  return response;
};

const preferred = (event: RequestEvent) =>
  pickLang(event.cookies.get(LANG_COOKIE), event.request.headers.get('accept-language'));

/** Whether a bare address has a German one next to it. */
const hasGermanTwin = (path: string) => !pathLang(path) && localPath(path, 'de') !== path;

/**
 * A page's language is the one its address names. Files and actions that
 * have no address per language go by the visitor.
 */
function visitorLang(event: RequestEvent): Lang {
  const path = event.url.pathname;
  return pathLang(path) ?? (hasGermanTwin(path) ? 'en' : preferred(event));
}

/** Sends a German visitor from a page's bare address to the German one. */
function towardsGerman(event: RequestEvent): Response | null {
  const path = event.url.pathname;
  if (!hasGermanTwin(path) || !isNavigation(event) || preferred(event) !== 'de') return null;
  return new Response(null, {
    status: 302,
    headers: {
      location: localPath(path, 'de') + event.url.search,
      vary: PAGE_VARY,
      'cache-control': 'private, no-store'
    }
  });
}

/** What decides whether a page's bare address leads to its German one. */
const PAGE_VARY = 'Accept-Language, Cookie';

/** A browser opening a page, as opposed to loading data for one. */
function isNavigation({ request, isDataRequest }: RequestEvent): boolean {
  return (
    (request.method === 'GET' || request.method === 'HEAD') &&
    !isDataRequest &&
    !!request.headers.get('accept')?.includes('text/html')
  );
}

// Page loads call the backend directly, past `handle`, so without this every
// visitor would share the backend's "unknown" rate-limit bucket.
export const handleFetch: HandleFetch = ({ event, request, fetch }) =>
  fetch(withClientAddress(request, BASE, clientAddress(event)), {
    signal: AbortSignal.timeout(BACKEND_TIMEOUT_MS)
  });
