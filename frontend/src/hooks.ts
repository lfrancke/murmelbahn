import type { Reroute } from '@sveltejs/kit';
import { barePath, localPath, pathLang } from '$lib/i18n/links';

/** German pages share their routes with the English ones. */
export const reroute: Reroute = ({ url }) => {
  if (!pathLang(url.pathname)) return;
  const bare = barePath(url.pathname);
  // Data and files exist only at their own address.
  if (localPath(bare, 'de') === bare) return;
  return bare;
};
