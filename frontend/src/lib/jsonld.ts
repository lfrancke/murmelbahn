import { localPath } from '$lib/i18n/links';
import type { Lang } from '$lib/i18n/lang';

// Build a JSON-LD <script> tag string for injection into <svelte:head> via
// {@html}. The closing tag is split so the Svelte template parser doesn't
// see `</script>` literally, otherwise it treats the substring as a real
// closing tag and fails to parse the surrounding template.
//
// The payload is a typed object we build, but several fields are DB-derived
// (component names, release versions, CRD kinds/groups). `JSON.stringify` does
// not escape `<`, `>` or `&`, so a value containing `</script>` would break out
// of the script element into HTML, the canonical JSON-LD XSS. `escapeForScript`
// neutralises that: the escapes are valid inside JSON string literals, so the
// JSON-LD still parses to exactly the same object, it just can no longer
// terminate the surrounding `<script>` context.
function escapeForScript(json: string): string {
  return json.replace(/</g, '\\u003c').replace(/>/g, '\\u003e').replace(/&/g, '\\u0026');
}

export function jsonLdScript(value: unknown): string {
  const json = escapeForScript(JSON.stringify(value));
  return `<script type="application/ld+json">${json}</` + `script>`;
}

const absolute = (origin: string | undefined, lang: Lang, path: string) =>
  `${origin ?? ''}${localPath(path, lang)}`;

/** Where a page is on the site, from the list it belongs to down to itself. */
export function breadcrumbs(
  origin: string | undefined,
  lang: Lang,
  steps: [name: string, path: string][]
) {
  return {
    '@context': 'https://schema.org',
    '@type': 'BreadcrumbList',
    itemListElement: steps.map(([name, path], i) => ({
      '@type': 'ListItem',
      position: i + 1,
      name,
      item: absolute(origin, lang, path)
    }))
  };
}

/** A page that lists other pages of the site. */
export function itemList(
  origin: string | undefined,
  lang: Lang,
  name: string,
  items: [name: string, path: string][]
) {
  return {
    '@context': 'https://schema.org',
    '@type': 'ItemList',
    name,
    numberOfItems: items.length,
    itemListElement: items.map(([itemName, path], i) => ({
      '@type': 'ListItem',
      position: i + 1,
      name: itemName,
      url: absolute(origin, lang, path)
    }))
  };
}

/**
 * A page about one thing. Sets and pieces are a `Thing`: a `Product` needs an
 * offer or a rating, and the site has neither.
 */
export function webPage(
  origin: string | undefined,
  lang: Lang,
  path: string,
  name: string,
  about: Record<string, unknown>
) {
  return {
    '@context': 'https://schema.org',
    '@type': 'WebPage',
    name,
    url: absolute(origin, lang, path),
    inLanguage: lang,
    about
  };
}
