import { error, redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { t } from '$lib/i18n/messages';

/** Labels of generated courses: "MB", eight characters of a hash, a suggestion number. */
const GENERATED_LABEL = /^MB[2-9A-HJ-NP-Z]{9}$/;

export const GET: RequestHandler = ({ url, locals }) => {
  const raw = url.searchParams.get('code') ?? '';
  const code = raw.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
  if (!code) throw redirect(303, '/');
  if (GENERATED_LABEL.test(code)) {
    throw error(404, t(locals.lang).course.generatedLabel(code));
  }
  throw redirect(303, `/course/${code}`);
};
