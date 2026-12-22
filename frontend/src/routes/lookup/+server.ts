import { redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { isLang } from '$lib/i18n/lang';
import { localPath } from '$lib/i18n/links';

export const GET: RequestHandler = ({ url, locals }) => {
  const raw = url.searchParams.get('code') ?? '';
  const code = raw.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
  // The form names the language of the page it is on.
  const asked = url.searchParams.get('lang');
  const lang = isLang(asked) ? asked : locals.lang;
  throw redirect(303, localPath(code ? `/course/${code}` : '/', lang));
};
