import type { LayoutServerLoad } from './$types';
import { generatorEnabled } from '$lib/server/flags';

export const load: LayoutServerLoad = ({ url, locals }) => {
  return {
    origin: url.origin,
    path: url.pathname,
    lang: locals.lang,
    generatorEnabled: generatorEnabled()
  };
};
