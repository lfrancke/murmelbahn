export type Lang = 'en' | 'de';
export const LANGS: Lang[] = ['en', 'de'];
export const LANG_COOKIE = 'lang';

export function isLang(value: unknown): value is Lang {
  return value === 'en' || value === 'de';
}

/**
 * The language to render: an explicit choice in the cookie wins, otherwise
 * German when the browser prefers it over English, otherwise English.
 */
export function pickLang(cookie: string | undefined, acceptLanguage: string | null): Lang {
  if (isLang(cookie)) return cookie;
  for (const part of (acceptLanguage ?? '').split(',')) {
    const tag = part.split(';')[0].trim().toLowerCase();
    if (tag.startsWith('de')) return 'de';
    if (tag.startsWith('en')) return 'en';
  }
  return 'en';
}
