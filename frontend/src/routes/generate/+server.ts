import { redirect } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { localPath } from '$lib/i18n/links';

/** Links to generated courses that people have kept lead to the page that shows them. */
export const GET: RequestHandler = ({ url, locals }) => {
  throw redirect(301, localPath(`/build${url.search || '#new'}`, locals.lang));
};
