import { FILTER_PARAMS } from '$lib/courses';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** Parameters other sites and apps append to links; no page reads them. */
const TRACKING = /^(utm_.*|fbclid|gclid|dclid|msclkid|igshid|igsh|mc_[ce]id|ref|ref_src|si)$/i;

/** Takes tracking parameters off an address, so its visitors share a page. */
export function dropTracking(url: URL): void {
  for (const name of [...url.searchParams.keys()]) {
    if (TRACKING.test(name)) url.searchParams.delete(name);
  }
}

/** Parameters that change what the server answers, by path. */
const READ: [RegExp, string[]][] = [
  [/^\/courses(\/|\/__data\.json)?$/, [...FILTER_PARAMS, 'mine', 'fav']],
  [/^\/sets(\/|\/__data\.json)?$/, ['tag']],
  [/^\/sets\/compare(\/|\/__data\.json)?$/, ['s']],
  [/^\/(build|generate)(\/|\/__data\.json)?$/, ['p', 's']],
  [/^\/search(\/|\/__data\.json)?$/, ['q']],
  [/\/preview\.(jpg|png)$/, ['size', 'lang']],
  [/^\/api\/course\//, ['format', 'size', 'lang']]
];

/**
 * Takes off every parameter the answer for `path` does not depend on. Each
 * distinct address is worked out and kept on its own, so made-up parameters
 * would cost a page each. `x-sveltekit-` ones say what page data to leave out.
 */
export function dropUnread(url: URL, path: string): void {
  const read = READ.find(([where]) => where.test(path))?.[1] ?? [];
  for (const name of [...url.searchParams.keys()]) {
    if (!read.includes(name) && !name.startsWith('x-sveltekit-')) url.searchParams.delete(name);
  }
}

/**
 * How long an answer to a GET stays fresh, in milliseconds, or null when it
 * must not be kept. `path` is without a language prefix. Outdated answers are
 * still handed out while they are renewed, so these are not hard limits.
 */
export function freshFor(path: string, search: URLSearchParams): number | null {
  if (/^\/(lang|lookup|metrics)(\/|$)/.test(path)) return null;
  // A generated course has its own address each, and its page is cheap.
  if (path === '/generate' || (/^\/build(\/|$)/.test(path) && search.has('p'))) return null;
  if (path.startsWith('/api/')) {
    if (path === '/api/courses/index') return 5 * MINUTE;
    return /^\/api\/(set\/list|course\/|piece\/|generate\/placeable)/.test(path) ? HOUR : null;
  }
  // Stored courses never change; how they are shown changes with a deploy.
  if (path.startsWith('/course/')) return HOUR;
  if (/\.(txt|xml)$/.test(path)) return HOUR;
  return 5 * MINUTE;
}

export const isPicture = (path: string) => /^\/course\/[^/]+\/preview\.(jpg|png)$/.test(path);

export type Shelf = 'pages' | 'searches' | 'courses' | 'pictures';

/**
 * Which part of the memory an answer goes to. Each has its own size and its
 * own slots, so neither a crawler going through every search nor slow lookups
 * of unknown course codes get in the way of the other pages.
 */
export function shelfOf(path: string, search: string): Shelf {
  if (isPicture(path)) return 'pictures';
  if (/^\/(api\/)?course\//.test(path)) return 'courses';
  return /^\/(courses|search|sets\/compare)/.test(path) && search ? 'searches' : 'pages';
}
