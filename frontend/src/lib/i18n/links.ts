import type { Lang } from './lang';

const PREFIX = '/de';

/** Paths that exist once, whatever the language: data, files and actions. */
const SHARED = /^\/(api|_app|lang|lookup|metrics)(\/|\?|$)|\.[a-z0-9]+(\?|#|$)/i;

/**
 * The address of a page in a language. English pages have no prefix. Links
 * to other sites and within the page come back unchanged.
 */
export function localPath(path: string, lang: Lang): string {
  if (!path.startsWith('/') || path.startsWith('//') || SHARED.test(path)) return path;
  const bare = barePath(path);
  if (lang !== 'de') return bare;
  return bare === '/' || /^\/[?#]/.test(bare) ? PREFIX + bare.slice(1) : PREFIX + bare;
}

/** A path without its language prefix. */
export function barePath(path: string): string {
  const rest = path.match(/^\/de(?=\/|\?|#|$)(.*)$/);
  if (!rest) return path;
  return rest[1].startsWith('/') ? rest[1] : `/${rest[1]}`;
}

/** The language a path names, or null when it has no prefix. */
export function pathLang(path: string): Lang | null {
  return /^\/de(\/|\?|#|$)/.test(path) ? 'de' : null;
}
