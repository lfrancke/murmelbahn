import { redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { LANG_COOKIE, isLang } from '$lib/i18n/lang';

/** Stores the chosen language and goes back to the page it was chosen on. */
export const GET: RequestHandler = ({ url, cookies }) => {
  const lang = url.searchParams.get('set');
  const to = url.searchParams.get('to') ?? '/';
  if (isLang(lang)) {
    cookies.set(LANG_COOKIE, lang, {
      path: '/',
      maxAge: 60 * 60 * 24 * 365,
      sameSite: 'lax',
      httpOnly: false
    });
  }
  // Only same-site paths, so the switch cannot be used to redirect elsewhere.
  const target = to.startsWith('/') && !to.startsWith('//') ? to : '/';
  throw redirect(303, target);
};
