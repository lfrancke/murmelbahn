import { COLLECTIONS } from '$lib/collections';
import type { CourseIndex } from '$lib/inventory';
import { localPath } from '$lib/i18n/links';
import { PIECES } from '$lib/piece-info';
import { infoSlug } from '$lib/pieces';

const escape = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/**
 * All pages worth finding. A course without a title that no marble gets
 * through is most likely somebody's test, so it is left out. The format allows
 * 50,000 addresses per file, and every page has an English and a German one.
 */
export function sitemap(
  origin: string,
  paths: string[],
  index: CourseIndex | null,
  sets: string[] = []
): string {
  const entries = paths.map((p) => ({ path: p, day: null as string | null }));
  for (const p of PIECES) entries.push({ path: `/pieces/${infoSlug(p)}`, day: null });
  for (const { id } of COLLECTIONS) entries.push({ path: `/collections/${id}`, day: null });
  for (const id of sets) entries.push({ path: `/sets/${id}`, day: null });
  if (index) {
    for (const c of index.courses) {
      if (!c.title && !c.complete) continue;
      entries.push({ path: `/course/${encodeURIComponent(c.code)}`, day: c.added ?? null });
    }
  }
  const body = entries
    .slice(0, 25000)
    .map(({ path, day }) => {
      const mod = day ? `<lastmod>${escape(day)}</lastmod>` : '';
      const en = escape(origin + path);
      const de = escape(origin + localPath(path, 'de'));
      const links =
        `<xhtml:link rel="alternate" hreflang="en" href="${en}"/>` +
        `<xhtml:link rel="alternate" hreflang="de" href="${de}"/>` +
        `<xhtml:link rel="alternate" hreflang="x-default" href="${en}"/>`;
      return [en, de].map((loc) => `  <url><loc>${loc}</loc>${mod}${links}</url>`).join('\n');
    })
    .join('\n');
  return `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${body}
</urlset>
`;
}
