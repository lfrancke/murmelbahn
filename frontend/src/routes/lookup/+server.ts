import { error, redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { t } from '$lib/i18n/messages';
import { isGeneratedLabel } from '$lib/redirect';

export const GET: RequestHandler = ({ url, locals }) => {
  const raw = url.searchParams.get('code') ?? '';
  const code = raw.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
  if (!code) throw redirect(303, '/');
  if (isGeneratedLabel(code)) {
    throw error(404, t(locals.lang).course.generatedLabel(code));
  }
  throw redirect(303, `/course/${code}`);
};
