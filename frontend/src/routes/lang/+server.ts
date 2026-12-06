import { redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { LANG_COOKIE, isLang } from '$lib/i18n/lang';
import { sameOriginPath } from '$lib/redirect';

/** Stores the chosen language and goes back to the page it was chosen on. */
export const GET: RequestHandler = ({ url, cookies }) => {
  const lang = url.searchParams.get('set');
  if (isLang(lang)) {
    cookies.set(LANG_COOKIE, lang, {
      path: '/',
      maxAge: 60 * 60 * 24 * 365,
      sameSite: 'lax',
      httpOnly: false
    });
  }
  // Only same-site paths, so the switch cannot be used to redirect elsewhere.
  throw redirect(303, sameOriginPath(url.searchParams.get('to'), url.origin));
};
