import type { Handle, HandleFetch, RequestEvent } from '@sveltejs/kit';
import { env } from '$env/dynamic/private';
import { LANG_COOKIE, pickLang } from '$lib/i18n/lang';
import { localPath, pathLang } from '$lib/i18n/links';
import { withClientAddress } from '$lib/forward';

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

export const handle: Handle = async (input) => {
  const started = performance.now();
  const response = compressed(input.event.request, secured(await route(input)));
  logRequest(input.event, response.status, performance.now() - started);
  return response;
};

/** One line per request, so crawlers and slow pages show up in the logs. */
function logRequest(event: RequestEvent, status: number, ms: number) {
  const agent = (event.request.headers.get('user-agent') ?? '-').slice(0, 120);
  console.log(
    `${status} ${Math.round(ms)}ms ${event.request.method} ${event.url.pathname} ua="${agent}"`
  );
}

/**
 * adapter-node serves prebuilt files compressed but not rendered pages, and a
 * big course page is about 1 MB of HTML, the sitemap about as much.
 */
function compressed(request: Request, response: Response): Response {
  const type = response.headers.get('content-type') ?? '';
  const text = type.startsWith('text/html') || type.startsWith('application/xml');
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
    // Node's fetch unpacks the backend's gzip, so JSON is packed again here
    // for clients that accept it; the parts index shrinks to about a sixth.
    const json = out.get('content-type')?.includes('json');
    const gzip = event.request.headers.get('accept-encoding')?.includes('gzip');
    if (json && gzip) {
      out.set('content-encoding', 'gzip');
      out.append('vary', 'accept-encoding');
      return new Response(upstream.body.pipeThrough(new CompressionStream('gzip')), {
        status: upstream.status,
        headers: out
      });
    }
    return new Response(upstream.body, { status: upstream.status, headers: out });
  }
  const wanted = pickLang(
    event.cookies.get(LANG_COOKIE),
    event.request.headers.get('accept-language')
  );
  // A page's language is the one its address names. Files and actions that
  // have no address per language go by the visitor.
  const named = pathLang(path);
  const german = localPath(path, 'de');
  const shared = german === path && !named;
  event.locals.lang = named ?? (shared ? wanted : 'en');

  if (!named && !shared && wanted === 'de' && isNavigation(event)) {
    return new Response(null, {
      status: 302,
      headers: {
        location: german + event.url.search,
        vary: PAGE_VARY,
        'cache-control': 'private, no-store'
      }
    });
  }
  const response = await resolve(event, {
    transformPageChunk: ({ html }) => html.replace('%lang%', event.locals.lang)
  });
  if (!named && !shared) response.headers.append('vary', PAGE_VARY);
  return response;
};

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
