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

/**
 * How long an answer to a GET stays fresh, in milliseconds, or null when it
 * must not be kept. `path` is without a language prefix. Outdated answers are
 * still handed out while they are renewed, so these are not hard limits.
 */
export function freshFor(path: string, search: URLSearchParams): number | null {
  if (/^\/(lang|lookup|metrics)(\/|$)/.test(path)) return null;
  // A generator link has its own address each, and its page is cheap.
  if (path === '/generate' && search.has('p')) return null;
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
