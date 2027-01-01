import type { PageServerLoad } from './$types';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = ({ locals }) => {
  const m = t(locals.lang).collections;
  return { seo: { title: m.pageTitle, description: m.lead } };
};
