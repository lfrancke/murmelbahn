import type { LayoutServerLoad } from './$types';
import { generatorEnabled } from '$lib/server/flags';

export const load: LayoutServerLoad = ({ url }) => {
  return { origin: url.origin, path: url.pathname, generatorEnabled: generatorEnabled() };
};
