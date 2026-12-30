import type { PageServerLoad } from './$types';
import { t } from '$lib/i18n/messages';

export const load: PageServerLoad = ({ locals }) => {
  const m = t(locals.lang);
  return { seo: { title: m.about.pageTitle, description: m.about.description } };
};
