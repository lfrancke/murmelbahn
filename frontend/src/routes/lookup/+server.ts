import { error, redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';

/** Labels of generated courses: "MB", eight characters of a hash, a suggestion number. */
const GENERATED_LABEL = /^MB[2-9A-HJ-NP-Z]{9}$/;

export const GET: RequestHandler = ({ url }) => {
  const raw = url.searchParams.get('code') ?? '';
  const code = raw.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
  if (!code) throw redirect(303, '/');
  if (GENERATED_LABEL.test(code)) {
    throw error(
      404,
      `${code} is the label of a generated course, not a course code from the GraviTrax app. Generated courses come back through the link you copied on the generator page.`
    );
  }
  throw redirect(303, `/course/${code}`);
};
